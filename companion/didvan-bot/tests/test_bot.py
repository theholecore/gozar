from __future__ import annotations

import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "sdk" / "python"))
sys.path.insert(0, str(ROOT / "companion" / "didvan-bot"))

from bot.handlers import BotConfig, handle_command
from didvan_sdk.models import SystemUsersStats, UserRecord


class _StubClient:
    async def system_users_stats(self) -> SystemUsersStats:
        return SystemUsersStats(
            total=5,
            active=4,
            on_hold=0,
            expired=1,
            limited=0,
            disabled=0,
            online=2,
            total_traffic_used_bytes=2 * 1024 * 1024,
        )

    async def list_users(self) -> list[UserRecord]:
        return [
            UserRecord(
                id="u1",
                username="reza",
                status="active",
                traffic_limit_bytes=10 * 1024 * 1024,
                traffic_used_bytes=1024 * 1024,
                sub_token="tok-reza",
            )
        ]

    async def delete_expired_users(self) -> int:
        return 1


class CompanionBotTest(unittest.IsolatedAsyncioTestCase):
    async def test_admin_commands_and_acl(self) -> None:
        cfg = BotConfig(
            telegram_bot_token="tok",
            didvan_url="https://panel.example",
            didvan_api_key="dv_live_x",
            admin_telegram_ids={1001},
            miniapp_url="https://panel.example/",
        )
        client = _StubClient()

        denied = await handle_command(cfg, client, 9999, "/stats")
        self.assertIn("Access denied", denied["text"])

        start = await handle_command(cfg, client, 1001, "/start")
        self.assertIn("reply_markup", start)

        stats = await handle_command(cfg, client, 1001, "/stats")
        self.assertIn("Online: 2", stats["text"])

        user = await handle_command(cfg, client, 1001, "/user reza")
        self.assertIn("https://panel.example/sub/tok-reza", user["text"])

        purged = await handle_command(cfg, client, 1001, "/purge_expired")
        self.assertIn("Purged 1", purged["text"])


if __name__ == "__main__":
    unittest.main()
