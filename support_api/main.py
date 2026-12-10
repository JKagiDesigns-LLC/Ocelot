"""Ocelot support ticket API.

Run locally:
    uvicorn main:app --host 127.0.0.1 --port 8000

Endpoints:
    POST /api/tickets       - create a new ticket
    GET  /api/tickets/{id}  - look up ticket status and replies
    GET  /api/health        - health check
"""

from __future__ import annotations

import os
import uuid
from collections.abc import AsyncGenerator
from contextlib import asynccontextmanager
from datetime import UTC, datetime
from pathlib import Path

import aiosqlite
from fastapi import FastAPI, HTTPException
from pydantic import BaseModel, EmailStr, Field

DATABASE: Path = Path(os.environ.get("OCELOT_SUPPORT_DB", "support.db")).resolve()


class TicketCreate(BaseModel):
    name: str = Field(..., min_length=1, max_length=120)
    email: EmailStr
    subject: str = Field(..., min_length=3, max_length=200)
    category: str = Field(default="bug", pattern=r"^(bug|feature|question|other)$")
    description: str = Field(..., min_length=10, max_length=5000)


class TicketPublic(BaseModel):
    id: str
    status: str
    subject: str
    category: str
    created_at: str
    updated_at: str


class TicketDetail(TicketPublic):
    description: str
    replies: list[dict]


class DatabaseManager:
    """Initialize and cache the SQLite schema."""

    _ready: bool = False

    @classmethod
    async def ensure(cls) -> None:
        if cls._ready:
            return
        DATABASE.parent.mkdir(parents=True, exist_ok=True)
        async with aiosqlite.connect(DATABASE) as db:
            await db.executescript(
                """
                CREATE TABLE IF NOT EXISTS tickets (
                    id TEXT PRIMARY KEY,
                    name TEXT NOT NULL,
                    email TEXT NOT NULL,
                    subject TEXT NOT NULL,
                    category TEXT NOT NULL,
                    description TEXT NOT NULL,
                    status TEXT NOT NULL DEFAULT 'open',
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL
                );
                CREATE TABLE IF NOT EXISTS replies (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    ticket_id TEXT NOT NULL,
                    author TEXT NOT NULL,
                    body TEXT NOT NULL,
                    created_at TEXT NOT NULL,
                    FOREIGN KEY (ticket_id) REFERENCES tickets(id) ON DELETE CASCADE
                );
                CREATE INDEX IF NOT EXISTS idx_replies_ticket ON replies(ticket_id);
                """
            )
            await db.commit()
        cls._ready = True

    @classmethod
    def reset(cls) -> None:
        cls._ready = False


@asynccontextmanager
async def lifespan(app: FastAPI) -> AsyncGenerator[None, None]:
    DatabaseManager.reset()
    await DatabaseManager.ensure()
    yield


app = FastAPI(title="Ocelot Support", lifespan=lifespan)


def now_iso() -> str:
    return datetime.now(UTC).isoformat()


@app.get("/api/health")
async def health() -> dict:
    return {"status": "ok"}


@app.post("/api/tickets", response_model=TicketPublic, status_code=201)
async def create_ticket(ticket: TicketCreate) -> TicketPublic:
    ticket_id = "T-" + uuid.uuid4().hex[:12].upper()
    ts = now_iso()
    await DatabaseManager.ensure()
    async with aiosqlite.connect(DATABASE) as db:
        await db.execute(
            """
            INSERT INTO tickets (id, name, email, subject, category, description, status, created_at, updated_at)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
            """,
            (
                ticket_id,
                ticket.name,
                ticket.email,
                ticket.subject,
                ticket.category,
                ticket.description,
                "open",
                ts,
                ts,
            ),
        )
        await db.commit()
    return TicketPublic(
        id=ticket_id,
        status="open",
        subject=ticket.subject,
        category=ticket.category,
        created_at=ts,
        updated_at=ts,
    )


@app.get("/api/tickets/{ticket_id}", response_model=TicketDetail)
async def get_ticket(ticket_id: str) -> TicketDetail:
    await DatabaseManager.ensure()
    async with aiosqlite.connect(DATABASE) as db:
        cursor = await db.execute("SELECT * FROM tickets WHERE id = ?", (ticket_id,))
        row = await cursor.fetchone()
        if row is None:
            raise HTTPException(status_code=404, detail="ticket not found")
        reply_cursor = await db.execute(
            "SELECT author, body, created_at FROM replies WHERE ticket_id = ? ORDER BY id",
            (ticket_id,),
        )
        replies = await reply_cursor.fetchall()
    return TicketDetail(
        id=row[0],
        status=row[6],
        subject=row[3],
        category=row[4],
        created_at=row[7],
        updated_at=row[8],
        description=row[5],
        replies=[{"author": r[0], "body": r[1], "created_at": r[2]} for r in replies],
    )
