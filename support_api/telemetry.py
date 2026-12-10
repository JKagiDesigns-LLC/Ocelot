"""Telemetry ingestion for Ocelot.

Events are written to the shared PostgreSQL `ocelot_telemetry.telemetry_events`
table. The service reads `OCELOT_TELEMETRY_DSN` from the environment. If the
DSN is missing, telemetry endpoints return 503 and events are dropped.
"""

from __future__ import annotations

import json
import os
import uuid
from datetime import UTC, datetime
from typing import Any

import psycopg
from fastapi import APIRouter, HTTPException, Request
from pydantic import BaseModel, Field

router = APIRouter(prefix="/api/telemetry", tags=["telemetry"])

DSN = os.environ.get("OCELOT_TELEMETRY_DSN")
INSERT_SQL = """
    INSERT INTO telemetry_events
        (app_version, event_type, payload, user_id, session_id, platform, created_at)
    VALUES (%s, %s, %s::jsonb, %s, %s, %s, %s)
"""


def _now() -> datetime:
    return datetime.now(UTC)


def _require_dsn() -> str:
    if not DSN:
        raise HTTPException(status_code=503, detail="telemetry not configured")
    return DSN


class TelemetryEvent(BaseModel):
    app_version: str = Field(..., min_length=1)
    event_type: str = Field(..., min_length=1)
    payload: dict[str, Any] | None = None
    user_id: str | None = None
    session_id: str | None = None
    platform: str | None = None


@router.post("/event", status_code=204)
async def record_event(event: TelemetryEvent, request: Request) -> None:
    """Record a single telemetry event from the Ocelot IDE."""
    dsn = _require_dsn()
    session_id = event.session_id or str(uuid.uuid4())
    payload = event.payload or {}
    payload["ip"] = request.client.host if request.client else None

    with psycopg.connect(dsn) as conn:
        with conn.cursor() as cur:
            cur.execute(
                INSERT_SQL,
                (
                    event.app_version,
                    event.event_type,
                    json.dumps(payload),
                    event.user_id,
                    session_id,
                    event.platform,
                    _now(),
                ),
            )
        conn.commit()


@router.post("/batch", status_code=204)
async def record_batch(events: list[TelemetryEvent], request: Request) -> None:
    """Record a batch of telemetry events."""
    dsn = _require_dsn()
    client_ip = request.client.host if request.client else None

    rows = []
    for event in events:
        payload = event.payload or {}
        payload["ip"] = client_ip
        rows.append(
            (
                event.app_version,
                event.event_type,
                json.dumps(payload),
                event.user_id,
                event.session_id or str(uuid.uuid4()),
                event.platform,
                _now(),
            )
        )

    with psycopg.connect(dsn) as conn:
        with conn.cursor() as cur:
            cur.executemany(INSERT_SQL, rows)
        conn.commit()


@router.get("/events")
async def list_events(
    event_type: str | None = None,
    limit: int = 100,
    offset: int = 0,
) -> list[dict[str, Any]]:
    """List recent telemetry events for the admin dashboard."""
    dsn = _require_dsn()
    where = "WHERE event_type = %s" if event_type else ""
    params = (event_type,) if event_type else ()
    sql = f"""
        SELECT id, app_version, event_type, payload, user_id, session_id, platform, created_at
        FROM telemetry_events
        {where}
        ORDER BY created_at DESC
        LIMIT %s OFFSET %s
    """

    with psycopg.connect(dsn) as conn, conn.cursor() as cur:
        cur.execute(sql, params + (limit, offset))
        rows = cur.fetchall()
        columns = [desc[0] for desc in cur.description]
        return [dict(zip(columns, row)) for row in rows]
