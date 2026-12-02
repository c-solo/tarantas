#!/usr/bin/env python3
"""Read-only ROS 2 range monitor for the Tarantas bench."""

import argparse
from collections import deque
from contextlib import ExitStack
from dataclasses import dataclass
from functools import partial
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import math
from pathlib import Path
from threading import Lock, Thread
import time
from urllib.parse import parse_qs

from topics import Topics, attach_topics


TOPICS = {side: f"/sensors/range/{side}" for side in ("front", "rear")}
HISTORY_SECONDS = 60
STALE_SECONDS = 3


@dataclass(frozen=True)
class Sample:
    received: float
    metres: float | None


class Ranges:
    def __init__(self, clock=time.monotonic):
        self._clock = clock
        self._lock = Lock()
        self._samples = {side: deque(maxlen=256) for side in TOPICS}

    def record(self, side, metres):
        with self._lock:
            self._samples[side].append(
                Sample(self._clock(), metres if math.isfinite(metres) else None)
            )

    def snapshot(self):
        with self._lock:
            now = self._clock()
            return {
                "history_seconds": HISTORY_SECONDS,
                "stale_seconds": STALE_SECONDS,
                "sensors": {
                    side: self._channel(samples, now)
                    for side, samples in self._samples.items()
                },
            }

    @staticmethod
    def _channel(samples, now):
        last = samples[-1] if samples else None
        age = now - last.received if last else None
        status = "waiting"
        if last:
            if age >= STALE_SECONDS:
                status = "stale"
            else:
                status = "invalid" if last.metres is None else "live"
        return {
            "status": status,
            "age_s": None if age is None else round(age, 3),
            "range_m": last.metres if status == "live" else None,
            "history": [
                [round(now - sample.received, 3), sample.metres]
                for sample in samples
                if now - sample.received <= HISTORY_SECONDS
            ],
        }


class Handler(BaseHTTPRequestHandler):
    timeout = 3

    def __init__(self, *args, page, ranges, topics, motion, **kwargs):
        self._page = page
        self._motion = motion
        self._ranges = ranges
        self._topics = topics
        super().__init__(*args, **kwargs)

    def do_GET(self):
        self._get(send_body=True)

    def do_HEAD(self):
        self._get(send_body=False)

    def _get(self, send_body):
        path, _, query = self.path.partition("?")
        if path == "/":
            content_type, body = "text/html; charset=utf-8", self._page
        elif path == "/track-motion.js":
            content_type, body = "text/javascript; charset=utf-8", self._motion
        elif path == "/api/ranges":
            content_type = "application/json"
            body = json.dumps(self._ranges.snapshot(), allow_nan=False).encode()
        elif path == "/api/topics":
            try:
                selected = parse_qs(query, max_num_fields=16).get("topic", []) if send_body else []
            except ValueError:
                self.send_error(400)
                return
            content_type = "application/json"
            body = json.dumps(self._topics.request(selected), allow_nan=False).encode()
        else:
            self.send_error(404)
            return
        self.send_response(200)
        self.send_header("Content-Type", content_type)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.send_header("X-Content-Type-Options", "nosniff")
        self.send_header("Referrer-Policy", "no-referrer")
        self.send_header("Content-Security-Policy", "default-src 'none'; connect-src 'self'; "
                         "script-src 'self' 'unsafe-inline'; style-src 'unsafe-inline'; frame-ancestors 'none'")
        self.end_headers()
        if send_body:
            try:
                self.wfile.write(body)
            except (BrokenPipeError, ConnectionResetError):
                pass

    def log_message(self, *_args):
        pass  # Polling is intentionally not logged.


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bind", default="127.0.0.1")
    parser.add_argument("--port", default=8080, type=int)
    args = parser.parse_args()

    import rclpy
    from rclpy.executors import ExternalShutdownException
    from rclpy.qos import qos_profile_sensor_data
    from sensor_msgs.msg import Range

    ranges, topics = Ranges(), Topics()
    page = Path(__file__).with_name("index.html").read_bytes().replace(
        b"<!-- CHASSIS_OVERVIEW -->", Path(__file__).with_name("overview.svg").read_bytes()
    )
    motion = Path(__file__).with_name("track-motion.js").read_bytes()
    with ExitStack() as cleanup:
        rclpy.init(args=[])
        cleanup.callback(rclpy.try_shutdown)
        server = cleanup.enter_context(ThreadingHTTPServer(
            (args.bind, args.port), partial(Handler, page=page, ranges=ranges, topics=topics, motion=motion)
        ))
        node = rclpy.create_node(
            "tarantas_monitor", enable_rosout=False, start_parameter_services=False
        )
        cleanup.callback(node.destroy_node)
        attach_topics(node, topics)
        for side, topic in TOPICS.items():
            node.create_subscription(
                Range, topic, lambda msg, side=side: ranges.record(side, msg.range),
                qos_profile_sensor_data,
            )
        thread = Thread(target=server.serve_forever, kwargs={"poll_interval": 0.2}, daemon=True)
        thread.start()
        cleanup.callback(server.shutdown)
        print(f"Tarantas monitor: http://{args.bind}:{args.port}", flush=True)
        try:
            rclpy.spin(node)
        except (KeyboardInterrupt, ExternalShutdownException):
            pass


if __name__ == "__main__":
    main()
