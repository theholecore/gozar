from __future__ import annotations

from dataclasses import dataclass
from typing import Any

from didvan_sdk import DidvanClient


@dataclass(slots=True)
class BotConfig:
    telegram_bot_token: str
    didvan_url: str
    didvan_api_key: str
    admin_telegram_ids: set[int]
    miniapp_url: str = ""
    webhook_secret: str = ""


def format_bytes(num_bytes: int) -> str:
    value = float(max(0, num_bytes))
    for unit in ("B", "KiB", "MiB", "GiB", "TiB"):
        if value < 1024.0 or unit == "TiB":
            return f"{value:.1f} {unit}"
        value /= 1024.0
    return f"{value:.1f} TiB"


async def handle_command(
    config: BotConfig,
    client: DidvanClient,
    sender_id: int,
    text: str,
) -> dict[str, Any]:
    parts = text.strip().split()
    cmd = parts[0].lower() if parts else ""
    args = parts[1:]

    if cmd == "/start":
        reply: dict[str, Any] = {
            "text": "Didvan Companion Bot ready. Commands: /stats, /users, /user <name>, /purge_expired"
        }
        if config.miniapp_url and sender_id in config.admin_telegram_ids:
            reply["reply_markup"] = {
                "inline_keyboard": [
                    [
                        {
                            "text": "Open Didvan Mini App",
                            "web_app": {"url": config.miniapp_url},
                        }
                    ]
                ]
            }
        return reply

    if sender_id not in config.admin_telegram_ids:
        return {"text": "Access denied. Bind your Telegram ID in Didvan Security settings."}

    if cmd == "/stats":
        s = await client.system_users_stats()
        return {
            "text": (
                f"Didvan Fleet Summary\n"
                f"Total: {s.total} | Active: {s.active} | Online: {s.online}\n"
                f"On Hold: {s.on_hold} | Limited: {s.limited} | Expired: {s.expired}\n"
                f"Traffic Used: {format_bytes(s.total_traffic_used_bytes)}"
            )
        }

    if cmd == "/users":
        users = await client.list_users()
        lines = [
            f"- {u.username} [{u.status}] {format_bytes(u.traffic_used_bytes)}/{format_bytes(u.traffic_limit_bytes)}"
            for u in users[:15]
        ]
        return {"text": "\n".join(lines) if lines else "No users found."}

    if cmd == "/user" and args:
        target = args[0].lower()
        users = await client.list_users()
        match = next((u for u in users if u.username.lower() == target), None)
        if not match:
            return {"text": f"User '{args[0]}' not found."}
        sub_url = f"{config.didvan_url.rstrip('/')}/sub/{match.sub_token}"
        return {
            "text": (
                f"User: {match.username}\n"
                f"Status: {match.status}\n"
                f"Used: {format_bytes(match.traffic_used_bytes)} / {format_bytes(match.traffic_limit_bytes)}\n"
                f"Sub: {sub_url}"
            )
        }

    if cmd == "/purge_expired":
        deleted = await client.delete_expired_users()
        return {"text": f"Purged {deleted} expired users."}

    return {"text": "Unknown command. Try /stats, /users, /user <name>, or /purge_expired."}
