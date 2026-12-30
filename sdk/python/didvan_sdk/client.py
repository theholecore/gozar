from __future__ import annotations

import asyncio
import hashlib
import hmac
import json
import urllib.error
import urllib.parse
import urllib.request
from typing import Any

from .models import (
    AdminUsageResponse,
    NodeCommandItem,
    SystemUsersStats,
    UserRecord,
    WebhookOutboxItem,
    WebhookSettings,
)


class DidvanApiError(RuntimeError):
    def __init__(self, status: int, message: str) -> None:
        super().__init__(f"HTTP {status}: {message}")
        self.status = status
        self.message = message


class DidvanClient:
    def __init__(
        self,
        base_url: str,
        api_key: str,
        timeout: float = 15.0,
    ) -> None:
        self.base_url = base_url.rstrip("/")
        self.api_key = api_key.strip()
        self.timeout = timeout

    def _request_sync(
        self,
        method: str,
        path: str,
        payload: dict[str, Any] | None = None,
        params: dict[str, Any] | None = None,
    ) -> Any:
        url = f"{self.base_url}/api/v1/{path.lstrip('/')}"
        if params:
            filtered = {k: str(v) for k, v in params.items() if v is not None}
            if filtered:
                url = f"{url}?{urllib.parse.urlencode(filtered)}"
        body: bytes | None = None
        headers = {
            "Accept": "application/json",
            "X-API-Key": self.api_key,
        }
        if payload is not None:
            body = json.dumps(payload).encode("utf-8")
            headers["Content-Type"] = "application/json"
        req = urllib.request.Request(url, data=body, headers=headers, method=method)
        try:
            with urllib.request.urlopen(req, timeout=self.timeout) as resp:
                raw = resp.read()
                if not raw:
                    return None
                return json.loads(raw.decode("utf-8"))
        except urllib.error.HTTPError as err:
            detail = err.read().decode("utf-8", errors="replace")
            raise DidvanApiError(err.code, detail) from err

    async def request(
        self,
        method: str,
        path: str,
        payload: dict[str, Any] | None = None,
        params: dict[str, Any] | None = None,
    ) -> Any:
        return await asyncio.to_thread(self._request_sync, method, path, payload, params)

    async def system_users_stats(self) -> SystemUsersStats:
        data = await self.request("GET", "/system/users-stats")
        return SystemUsersStats.from_dict(data)

    async def list_users(self) -> list[UserRecord]:
        data = await self.request("GET", "/users")
        return [UserRecord.from_dict(item) for item in data]

    async def create_user(
        self,
        username: str,
        traffic_limit_bytes: int = 0,
        expire_at: str | None = None,
        ip_limit: int = 0,
        reset_strategy: str = "none",
        email: str | None = None,
        note: str | None = None,
    ) -> UserRecord:
        payload: dict[str, Any] = {
            "username": username,
            "traffic_limit_bytes": traffic_limit_bytes,
            "expire_at": expire_at,
            "ip_limit": ip_limit,
            "reset_strategy": reset_strategy,
            "email": email,
            "note": note,
        }
        data = await self.request("POST", "/users", payload=payload)
        return UserRecord.from_dict(data)

    async def bulk_users_from_template(
        self,
        preset_id: str,
        prefix: str,
        count: int,
        start_index: int = 1,
    ) -> list[UserRecord]:
        data = await self.request(
            "POST",
            "/users/bulk-from-template",
            payload={
                "preset_id": preset_id,
                "prefix": prefix,
                "count": count,
                "start_index": start_index,
            },
        )
        return [UserRecord.from_dict(item) for item in data]

    async def delete_expired_users(self) -> int:
        data = await self.request("DELETE", "/users/expired")
        return int(data.get("deleted", 0))

    async def admin_usage(self, admin_id: str, period: str = "hour") -> AdminUsageResponse:
        data = await self.request("GET", f"/admins/{admin_id}/usage", params={"period": period})
        return AdminUsageResponse.from_dict(data)

    async def get_webhook_settings(self) -> WebhookSettings:
        data = await self.request("GET", "/webhooks/settings")
        return WebhookSettings.from_dict(data)

    async def list_webhook_outbox(self, limit: int = 50) -> list[WebhookOutboxItem]:
        data = await self.request("GET", "/webhooks/outbox", params={"limit": limit})
        return [WebhookOutboxItem.from_dict(item) for item in data]

    async def queue_node_command(
        self,
        node_id: str,
        action: str,
        payload_json: str = "{}",
    ) -> NodeCommandItem:
        data = await self.request(
            "POST",
            f"/nodes/{node_id}/commands",
            payload={"action": action, "payload_json": payload_json},
        )
        return NodeCommandItem.from_dict(data)

    async def reset_user_devices(self, user_id: str) -> int:
        data = await self.request("POST", f"/subscriptions/{user_id}/devices/reset")
        return int(data.get("removed", 0))

    @staticmethod
    def verify_webhook_signature(
        secret: str,
        timestamp: str | int,
        raw_body: str | bytes,
        signature_header: str,
    ) -> bool:
        body_bytes = raw_body.encode("utf-8") if isinstance(raw_body, str) else raw_body
        msg = f"{timestamp}.".encode("utf-8") + body_bytes
        digest = hmac.new(secret.encode("utf-8"), msg, hashlib.sha256).hexdigest()
        expected = f"sha256={digest}"
        return hmac.compare_digest(expected, signature_header.strip())
