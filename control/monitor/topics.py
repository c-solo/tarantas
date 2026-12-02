"""Bounded, read-only snapshots of discovered ROS topics."""

from collections.abc import Mapping, Sequence
from itertools import islice
import math
from threading import Lock
import time


MAX_SELECTION = 8
MAX_ACTIVE = 24
LEASE_SECONDS = 8


def preview(message):
    remaining = 160

    def visit(value, depth):
        nonlocal remaining
        remaining -= 1
        if remaining < 0 or depth > 8:
            return "…"
        if isinstance(value, float):
            return value if math.isfinite(value) else str(value)
        if isinstance(value, str):
            return value[:300] + ("…" if len(value) > 300 else "")
        if value is None or isinstance(value, (int, bool)):
            return value
        if hasattr(value, "get_fields_and_field_types"):
            return {key: visit(getattr(value, key), depth + 1)
                    for key in islice(value.get_fields_and_field_types(), 24)
                    if remaining > 0}
        if isinstance(value, Mapping):
            return {str(key)[:100]: visit(item, depth + 1)
                    for key, item in islice(value.items(), 24) if remaining > 0}
        if isinstance(value, Sequence) or hasattr(value, "tolist"):
            items = [visit(item, depth + 1) for item in islice(value, 12) if remaining > 0]
            if len(value) > len(items):
                items.append(f"… {len(value) - len(items)} more")
            return items
        return str(value)[:100]

    return visit(message, 0)


class Topics:
    def __init__(self, clock=time.monotonic):
        self.clock = clock
        self.lock = Lock()
        self.catalog = {}
        self.wanted = {}
        self.samples = {}
        self.errors = {}

    def request(self, names):
        with self.lock:
            now = self.clock()
            self._prune(now)
            replies = {}
            for name in tuple(dict.fromkeys(names))[:MAX_SELECTION]:
                if name not in self.catalog:
                    replies[name] = {"status": "missing"}
                    continue
                if name not in self.wanted and len(self.wanted) >= MAX_ACTIVE:
                    replies[name] = {"status": "limit"}
                    continue
                self.wanted[name] = now
                sample = self.samples.get(name)
                if name in self.errors:
                    replies[name] = {"status": self.errors[name]}
                elif sample:
                    stamp, value = sample
                    replies[name] = {"status": "received", "age_s": round(now - stamp, 2),
                                     "value": value}
                else:
                    replies[name] = {"status": "waiting"}
            return {"topics": [{"name": name, "types": types}
                               for name, types in sorted(self.catalog.items())],
                    "selected": replies}

    def update_graph(self, found):
        with self.lock:
            for name in self.catalog.keys() | found.keys():
                if self.catalog.get(name) != found.get(name):
                    self.samples.pop(name, None)
                    self.errors.pop(name, None)
            self.catalog = found
            self._prune(self.clock())
            return {name: found[name] for name in self.wanted if name in found}

    def _prune(self, now):
        for name, then in tuple(self.wanted.items()):
            if now - then >= LEASE_SECONDS:
                del self.wanted[name]
                self.samples.pop(name, None)
                self.errors.pop(name, None)

    def record(self, name, msg):
        now = self.clock()
        with self.lock:
            if name not in self.wanted:
                return
            last = self.samples.get(name)
            if last and now - last[0] < 0.25:
                return
        value = preview(msg)
        with self.lock:
            if name in self.wanted:
                self.samples[name] = now, value

    def error(self, name, status):
        with self.lock:
            if name in self.wanted:
                self.errors[name] = status


def attach_topics(node, topics):
    from rclpy.qos import DurabilityPolicy, QoSProfile, ReliabilityPolicy
    from rosidl_runtime_py.utilities import get_message

    subscriptions = {}
    unsuccessful = set()

    def sync():
        desired = topics.update_graph({name: tuple(sorted(types))
                                       for name, types in node.get_topic_names_and_types()})
        for name, (identity, sub) in tuple(subscriptions.items()):
            if name not in desired or identity[0] != desired[name]:
                node.destroy_subscription(sub)
                del subscriptions[name]
        unsuccessful.intersection_update(desired.items())
        for name, types in desired.items():
            if (name, types) in unsuccessful:
                continue
            if len(types) != 1:
                topics.error(name, "multiple_types")
                unsuccessful.add((name, types))
                continue
            try:
                peers = node.get_publishers_info_by_topic(name)
                reliable = bool(peers) and all(
                    p.qos_profile.reliability == ReliabilityPolicy.RELIABLE for p in peers)
                durable = bool(peers) and all(
                    p.qos_profile.durability == DurabilityPolicy.TRANSIENT_LOCAL for p in peers)
                identity = types, reliable, durable
                previous = subscriptions.get(name)
                if previous and previous[0] == identity:
                    continue
                if previous:
                    node.destroy_subscription(previous[1])
                    del subscriptions[name]
                qos = QoSProfile(depth=5,
                    reliability=ReliabilityPolicy.RELIABLE if reliable else ReliabilityPolicy.BEST_EFFORT,
                    durability=DurabilityPolicy.TRANSIENT_LOCAL if durable else DurabilityPolicy.VOLATILE)
                sub = node.create_subscription(get_message(types[0]), name,
                    lambda msg, name=name: topics.record(name, msg), qos)
                subscriptions[name] = identity, sub
            except Exception as exc:
                unsuccessful.add((name, types))
                topics.error(name, "unsupported")
                node.get_logger().warning(f"Cannot inspect {name}: {exc}")

    node.create_timer(0.5, sync)
