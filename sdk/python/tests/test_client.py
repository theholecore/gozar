from __future__ import annotations

import json
import threading
import unittest
from http.server import BaseHTTPRequestHandler, HTTPServer

from didvan_sdk import DidvanApiError, DidvanClient


class _MockDidvanHandler(BaseHTTPRequestHandler):
    def log_message(self, format: str, *args: object) -> None:
        return

    def do_GET(self) -> None:
        if self.headers.get("X-API-Key") != "dv_live_test":
            self.send_response(401)
            self.end_headers()
            self.wfile.write(b'{"message":"unauthorized"}')
            return
        if self.path == "/api/v1/system/users-stats":
            payload = {
                "total": 12,
                "active": 8,
                "on_hold": 1,
                "expired": 1,
                "limited": 1,
                "disabled": 1,
                "online": 4,
                "total_traffic_used_bytes": 1024,
            }
        elif self.path == "/api/v1/users":
            payload = [
                {
                    "id": "00000000-0000-0000-0000-000000000001",
                    "username": "alice",
                    "status": "active",
                    "traffic_limit_bytes": 1073741824,
                    "traffic_used_bytes": 1024,
                    "sub_token": "tok-alice",
                }
            ]
        else:
            self.send_response(404)
            self.end_headers()
            return
        raw = json.dumps(payload).encode("utf-8")
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(raw)))
        self.end_headers()
        self.wfile.write(raw)

    def do_POST(self) -> None:
        if self.path == "/api/v1/nodes/n1/commands":
            payload = {
                "id": "c1",
                "node_id": "n1",
                "action": "ping",
                "payload_json": "{}",
                "status": "pending",
                "output": "",
                "created_at": "2026-01-01T00:00:00Z",
                "updated_at": "2026-01-01T00:00:00Z",
            }
            raw = json.dumps(payload).encode("utf-8")
            self.send_response(201)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(raw)))
            self.end_headers()
            self.wfile.write(raw)
            return
        self.send_response(404)
        self.end_headers()


class DidvanSdkTest(unittest.IsolatedAsyncioTestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.server = HTTPServer(("127.0.0.1", 0), _MockDidvanHandler)
        cls.port = cls.server.server_address[1]
        cls.thread = threading.Thread(target=cls.server.serve_forever, daemon=True)
        cls.thread.start()

    @classmethod
    def tearDownClass(cls) -> None:
        cls.server.shutdown()
        cls.server.server_close()

    async def test_client_stats_users_and_commands(self) -> None:
        client = DidvanClient(f"http://127.0.0.1:{self.port}", "dv_live_test")
        stats = await client.system_users_stats()
        self.assertEqual(stats.total, 12)
        self.assertEqual(stats.online, 4)

        users = await client.list_users()
        self.assertEqual(len(users), 1)
        self.assertEqual(users[0].username, "alice")

        cmd = await client.queue_node_command("n1", "ping")
        self.assertEqual(cmd.action, "ping")
        self.assertEqual(cmd.status, "pending")

    async def test_unauthorized_raises_api_error(self) -> None:
        bad = DidvanClient(f"http://127.0.0.1:{self.port}", "wrong")
        with self.assertRaises(DidvanApiError) as ctx:
            await bad.system_users_stats()
        self.assertEqual(ctx.exception.status, 401)

    def test_webhook_hmac_verification(self) -> None:
        body = '{"event":"user.created"}'
        ts = "1750000000"
        secret = "top-secret"
        import hashlib
        import hmac

        sig = "sha256=" + hmac.new(
            secret.encode("utf-8"),
            f"{ts}.{body}".encode("utf-8"),
            hashlib.sha256,
        ).hexdigest()
        self.assertTrue(DidvanClient.verify_webhook_signature(secret, ts, body, sig))
        self.assertFalse(DidvanClient.verify_webhook_signature(secret, ts, body, "sha256=bad"))


if __name__ == "__main__":
    unittest.main()
