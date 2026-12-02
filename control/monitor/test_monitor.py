import io
import json
import threading
import unittest
from functools import partial
from http.client import HTTPConnection
from http.server import ThreadingHTTPServer

from monitor import Handler, Ranges
from topics import Topics, preview


class RangeTests(unittest.TestCase):
    def test_channel_states_and_gaps(self):
        time = 0
        ranges = Ranges(lambda: time)
        self.assertEqual(ranges.snapshot()["sensors"]["front"]["status"], "waiting")
        ranges.record("front", 0.2)
        time = 1
        ranges.record("rear", float("inf"))
        channels = ranges.snapshot()["sensors"]
        self.assertEqual(channels["front"]["range_m"], 0.2)
        self.assertEqual(channels["rear"]["status"], "invalid")
        self.assertEqual(channels["rear"]["history"], [[0, None]])
        time = 3
        self.assertEqual(ranges.snapshot()["sensors"]["front"]["status"], "stale")
        self.assertIsNone(ranges.snapshot()["sensors"]["front"]["range_m"])
        time = 61
        self.assertEqual(ranges.snapshot()["sensors"]["front"]["history"], [])

    def test_http_serves_only_page_and_read_only_ranges(self):
        ranges = Ranges()
        ranges.record("front", float("nan"))
        topics = Topics()
        topics.update_graph({"/rosout": ("rcl_interfaces/msg/Log",)})
        handler = partial(Handler, page=b"test page", ranges=ranges, topics=topics, motion=b"test js")
        with ThreadingHTTPServer(("127.0.0.1", 0), handler) as server:
            thread = threading.Thread(target=server.serve_forever, args=(0.02,), daemon=True)
            thread.start()
            conn = HTTPConnection(*server.server_address, timeout=2)
            try:
                conn.request("GET", "/")
                response = conn.getresponse()
                self.assertEqual(response.status, 200)
                self.assertEqual(response.read(), b"test page")
                conn.request("GET", "/track-motion.js")
                response = conn.getresponse()
                self.assertEqual(response.getheader("Content-Type"), "text/javascript; charset=utf-8")
                self.assertEqual(response.read(), b"test js")
                conn.request("HEAD", "/api/ranges")
                response = conn.getresponse()
                self.assertEqual(response.status, 200)
                self.assertEqual(response.read(), b"")
                conn.request("GET", "/api/ranges")
                response = conn.getresponse()
                self.assertEqual(response.getheader("Cache-Control"), "no-store")
                self.assertIsNone(json.load(io.BytesIO(response.read()))["sensors"]["front"]["range_m"])
                conn.request("GET", "/api/topics?topic=%2Frosout")
                response = conn.getresponse()
                self.assertEqual(response.status, 200)
                self.assertEqual(json.loads(response.read())["selected"]["/rosout"]["status"], "waiting")
                for method, path, expected in (
                    ("GET", "/monitor.py", 404), ("POST", "/api/ranges", 501)
                ):
                    conn.request(method, path)
                    response = conn.getresponse()
                    self.assertEqual(response.status, expected)
                    response.read()
            finally:
                conn.close()
                server.shutdown()
                thread.join(timeout=1)


class TopicTests(unittest.TestCase):
    def test_catalog_selection_samples_and_expiry(self):
        now = 0
        topics = Topics(lambda: now)
        graph = {"/rosout": ("rcl_interfaces/msg/Log",), "/clock": ("builtin_interfaces/msg/Time",)}
        self.assertEqual(topics.update_graph(graph), {})
        self.assertEqual(len(topics.request([])["topics"]), 2)
        selected = topics.request(["/rosout", "/clock", "/missing"])["selected"]
        self.assertEqual(selected["/missing"]["status"], "missing")
        self.assertEqual(topics.update_graph(graph), graph)
        topics.record("/rosout", {"msg": "hello", "data": float("nan")})
        value = topics.request(["/rosout"])["selected"]["/rosout"]["value"]
        self.assertEqual(value, {"msg": "hello", "data": "nan"})
        self.assertEqual(preview(bytes(range(20)))[-1], "… 8 more")
        now = 8
        self.assertEqual(topics.update_graph(graph), {})
        self.assertEqual(topics.request(["/rosout"])["selected"]["/rosout"]["status"], "waiting")


if __name__ == "__main__":
    unittest.main()
