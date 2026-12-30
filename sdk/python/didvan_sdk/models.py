from __future__ import annotations

from dataclasses import dataclass, field
from typing import Any


@dataclass(slots=True)
class UserRecord:
    id: str
    username: str
    status: str
    traffic_limit_bytes: int
    traffic_used_bytes: int
    sub_token: str
    expire_at: str | None = None
    reset_strategy: str = "none"
    ip_limit: int = 0
    owner_admin_id: str | None = None

    @classmethod
    def from_dict(cls, data: dict[str, Any]) -> UserRecord:
        return cls(
            id=str(data["id"]),
            username=str(data["username"]),
            status=str(data["status"]),
            traffic_limit_bytes=int(data.get("traffic_limit_bytes", 0)),
            traffic_used_bytes=int(data.get("traffic_used_bytes", 0)),
            sub_token=str(data.get("sub_token", "")),
            expire_at=data.get("expire_at"),
            reset_strategy=str(data.get("reset_strategy", "none")),
            ip_limit=int(data.get("ip_limit", 0)),
            owner_admin_id=data.get("owner_admin_id"),
        )


@dataclass(slots=True)
class SystemUsersStats:
    total: int
    active: int
    on_hold: int
    expired: int
    limited: int
    disabled: int
    online: int
    total_traffic_used_bytes: int

    @classmethod
    def from_dict(cls, data: dict[str, Any]) -> SystemUsersStats:
        return cls(
            total=int(data.get("total", 0)),
            active=int(data.get("active", 0)),
            on_hold=int(data.get("on_hold", 0)),
            expired=int(data.get("expired", 0)),
            limited=int(data.get("limited", 0)),
            disabled=int(data.get("disabled", 0)),
            online=int(data.get("online", 0)),
            total_traffic_used_bytes=int(data.get("total_traffic_used_bytes", 0)),
        )


@dataclass(slots=True)
class AdminUsageResponse:
    admin_id: str
    username: str
    used_traffic_bytes: int
    lifetime_used_traffic_bytes: int
    points: list[dict[str, Any]] = field(default_factory=list)

    @classmethod
    def from_dict(cls, data: dict[str, Any]) -> AdminUsageResponse:
        return cls(
            admin_id=str(data["admin_id"]),
            username=str(data["username"]),
            used_traffic_bytes=int(data.get("used_traffic_bytes", 0)),
            lifetime_used_traffic_bytes=int(data.get("lifetime_used_traffic_bytes", 0)),
            points=list(data.get("points", [])),
        )


@dataclass(slots=True)
class WebhookSettings:
    enable: bool
    webhooks: list[dict[str, str]]
    days_left: list[int]
    usage_percent: list[int]
    timeout_secs: int
    max_retries: int
    proxy_url: str

    @classmethod
    def from_dict(cls, data: dict[str, Any]) -> WebhookSettings:
        return cls(
            enable=bool(data.get("enable", False)),
            webhooks=list(data.get("webhooks", [])),
            days_left=[int(x) for x in data.get("days_left", [])],
            usage_percent=[int(x) for x in data.get("usage_percent", [])],
            timeout_secs=int(data.get("timeout_secs", 10)),
            max_retries=int(data.get("max_retries", 3)),
            proxy_url=str(data.get("proxy_url", "")),
        )


@dataclass(slots=True)
class WebhookOutboxItem:
    id: int
    event: str
    target_url: str
    status: str
    attempts: int
    max_attempts: int
    last_error: str | None
    created_at: str
    updated_at: str

    @classmethod
    def from_dict(cls, data: dict[str, Any]) -> WebhookOutboxItem:
        return cls(
            id=int(data["id"]),
            event=str(data["event"]),
            target_url=str(data["target_url"]),
            status=str(data["status"]),
            attempts=int(data.get("attempts", 0)),
            max_attempts=int(data.get("max_attempts", 3)),
            last_error=data.get("last_error"),
            created_at=str(data.get("created_at", "")),
            updated_at=str(data.get("updated_at", "")),
        )


@dataclass(slots=True)
class NodeCommandItem:
    id: str
    node_id: str
    action: str
    payload_json: str
    status: str
    output: str
    created_at: str
    updated_at: str

    @classmethod
    def from_dict(cls, data: dict[str, Any]) -> NodeCommandItem:
        return cls(
            id=str(data["id"]),
            node_id=str(data["node_id"]),
            action=str(data["action"]),
            payload_json=str(data.get("payload_json", "{}")),
            status=str(data.get("status", "pending")),
            output=str(data.get("output", "")),
            created_at=str(data.get("created_at", "")),
            updated_at=str(data.get("updated_at", "")),
        )
