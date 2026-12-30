from __future__ import annotations

import asyncio
import json
import os
import sys
import urllib.request
from pathlib import Path
from typing import Any

SDK_ROOT = Path(__file__).resolve().parents[3] / "sdk" / "python"
if str(SDK_ROOT) not in sys.path:
    sys.path.insert(0, str(SDK_ROOT))

from didvan_sdk import DidvanClient

from .handlers import BotConfig, handle_command


def _telegram_api(token: str, method: str, payload: dict[str, Any]) -> dict[str, Any]:
    url = f"https://api.telegram.org/bot{token}/{method}"
    raw = json.dumps(payload).encode("utf-8")
    req = urllib.request.Request(
        url,
        data=raw,
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=35) as resp:
        return json.loads(resp.read().decode("utf-8"))


async def run_polling(config: BotConfig) -> None:
    client = DidvanClient(config.didvan_url, config.didvan_api_key)
    offset = 0
    while True:
        data = await asyncio.to_thread(
            _telegram_api,
            config.telegram_bot_token,
            "getUpdates",
            {"offset": offset, "timeout": 25},
        )
        for upd in data.get("result", []):
            offset = max(offset, int(upd["update_id"]) + 1)
            msg = upd.get("message") or {}
            text = str(msg.get("text") or "")
            chat_id = (msg.get("chat") or {}).get("id")
            sender_id = (msg.get("from") or {}).get("id")
            if not text or chat_id is None or sender_id is None:
                continue
            reply = await handle_command(config, client, int(sender_id), text)
            payload: dict[str, Any] = {"chat_id": chat_id, "text": reply["text"]}
            if "reply_markup" in reply:
                payload["reply_markup"] = reply["reply_markup"]
            await asyncio.to_thread(
                _telegram_api,
                config.telegram_bot_token,
                "sendMessage",
                payload,
            )


def load_config_from_env() -> BotConfig:
    ids_raw = os.environ.get("DIDVAN_BOT_ADMIN_IDS", "")
    admin_ids = {int(x.strip()) for x in ids_raw.split(",") if x.strip().isdigit()}
    return BotConfig(
        telegram_bot_token=os.environ["TELEGRAM_BOT_TOKEN"],
        didvan_url=os.environ.get("DIDVAN_URL", "http://127.0.0.1:8443"),
        didvan_api_key=os.environ["DIDVAN_API_KEY"],
        admin_telegram_ids=admin_ids,
        miniapp_url=os.environ.get("DIDVAN_MINIAPP_URL", ""),
        webhook_secret=os.environ.get("DIDVAN_WEBHOOK_SECRET", ""),
    )


if __name__ == "__main__":
    asyncio.run(run_polling(load_config_from_env()))
