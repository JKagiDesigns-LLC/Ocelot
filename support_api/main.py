"""Ocelot support ticket API.

Run locally:
    uvicorn main:app --host 127.0.0.1 --port 8000

Endpoints:
    POST /api/tickets              - create a new ticket
    GET  /api/tickets/{id}          - look up ticket status and replies
    GET  /api/admin/tickets        - list all tickets (admin, bearer auth)
    POST /api/admin/tickets/{id}/status  - update status (admin)
    POST /api/admin/tickets/{id}/reply - add a reply and notify requester (admin)
    GET  /api/health               - health check
"""

from __future__ import annotations

import os
import uuid
from collections.abc import AsyncGenerator
from contextlib import asynccontextmanager
from datetime import UTC, datetime
from pathlib import Path
from typing import Annotated

import aiosmtplib
import aiosqlite
from fastapi import Depends, FastAPI, Header, HTTPException
from fastapi.responses import FileResponse
from pydantic import BaseModel, EmailStr, Field
from telemetry import router as telemetry_router

DATABASE: Path = Path(os.environ.get("OCELOT_SUPPORT_DB", "support.db")).resolve()
ADMIN_TOKEN = os.environ.get("OCELOT_ADMIN_TOKEN", "")
SMTP_HOST = os.environ.get("OCELOT_SMTP_HOST", "")
SMTP_PORT = int(os.environ.get("OCELOT_SMTP_PORT", "587"))
SMTP_USER = os.environ.get("OCELOT_SMTP_USER", "")
SMTP_PASS = os.environ.get("OCELOT_SMTP_PASS", "")
FROM_EMAIL = os.environ.get("OCELOT_FROM_EMAIL", "support@ocelot.example")


class TicketCreate(BaseModel):
    name: str = Field(..., min_length=1, max_length=120)
    email: EmailStr
    subject: str = Field(..., min_length=3, max_length=200)
    category: str = Field(default="bug", pattern=r"^(bug|feature|question|other)$")
    description: str = Field(..., min_length=10, max_length=5000)


class TicketStatusUpdate(BaseModel):
    status: str = Field(..., pattern=r"^(open|investigating|resolved|closed)$")


class TicketReplyCreate(BaseModel):
    author: str = Field(..., min_length=1, max_length=120)
    body: str = Field(..., min_length=1, max_length=5000)


class TicketPublic(BaseModel):
    id: str
    status: str
    subject: str
    category: str
    created_at: str
    updated_at: str


class TicketDetail(TicketPublic):
    name: str
    email: str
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
app.include_router(telemetry_router)


def now_iso() -> str:
    return datetime.now(UTC).isoformat()


async def require_admin(authorization: Annotated[str | None, Header()] = None) -> str:
    if not ADMIN_TOKEN:
        raise HTTPException(status_code=503, detail="admin not configured")
    scheme, _, token = (authorization or "").partition(" ")
    if scheme.lower() != "bearer" or token != ADMIN_TOKEN:
        raise HTTPException(status_code=401, detail="invalid admin token")
    return token


async def notify_email(to: str, subject: str, body: str) -> None:
    if not SMTP_HOST:
        return
    try:
        await aiosmtplib.send(
            body,
            sender=FROM_EMAIL,
            recipients=[to],
            subject=subject,
            hostname=SMTP_HOST,
            port=SMTP_PORT,
            username=SMTP_USER or None,
            password=SMTP_PASS or None,
            start_tls=True,
        )
    except aiosmtplib.errors.SMTPException:
        # Do not fail the request if SMTP is unavailable.
        return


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
    await notify_email(
        ticket.email,
        f"[Ocelot Support] Ticket {ticket_id} received",
        f"Hi {ticket.name},\n\nWe received your ticket:\n\n{ticket.subject}\n\nYou can check status at: http://localhost:8000/support.html\n\nTicket ID: {ticket_id}\n",
    )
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
        name=row[1],
        email=row[2],
        description=row[5],
        replies=[{"author": r[0], "body": r[1], "created_at": r[2]} for r in replies],
    )


@app.get("/api/admin/tickets", response_model=list[TicketDetail])
async def list_tickets(_admin: str = Depends(require_admin)) -> list[TicketDetail]:
    await DatabaseManager.ensure()
    async with aiosqlite.connect(DATABASE) as db:
        cursor = await db.execute("SELECT * FROM tickets ORDER BY created_at DESC")
        rows = await cursor.fetchall()
        out = []
        for row in rows:
            reply_cursor = await db.execute(
                "SELECT author, body, created_at FROM replies WHERE ticket_id = ? ORDER BY id",
                (row[0],),
            )
            replies = await reply_cursor.fetchall()
            out.append(
                TicketDetail(
                    id=row[0],
                    status=row[6],
                    subject=row[3],
                    category=row[4],
                    created_at=row[7],
                    updated_at=row[8],
                    name=row[1],
                    email=row[2],
                    description=row[5],
                    replies=[{"author": r[0], "body": r[1], "created_at": r[2]} for r in replies],
                )
            )
    return out


@app.post("/api/admin/tickets/{ticket_id}/status", response_model=TicketPublic)
async def update_status(
    ticket_id: str,
    update: TicketStatusUpdate,
    _admin: str = Depends(require_admin),
) -> TicketPublic:
    await DatabaseManager.ensure()
    ts = now_iso()
    async with aiosqlite.connect(DATABASE) as db:
        cursor = await db.execute("SELECT * FROM tickets WHERE id = ?", (ticket_id,))
        row = await cursor.fetchone()
        if row is None:
            raise HTTPException(status_code=404, detail="ticket not found")
        await db.execute(
            "UPDATE tickets SET status = ?, updated_at = ? WHERE id = ?",
            (update.status, ts, ticket_id),
        )
        await db.commit()
        subject = row[3]
        email = row[2]
    await notify_email(
        email,
        f"[Ocelot Support] Ticket {ticket_id} is now {update.status}",
        f"Your ticket '{subject}' ({ticket_id}) has been updated to status: {update.status}.\n",
    )
    return TicketPublic(
        id=ticket_id,
        status=update.status,
        subject=subject,
        category=row[4],
        created_at=row[7],
        updated_at=ts,
    )


@app.post("/api/admin/tickets/{ticket_id}/reply", response_model=TicketDetail)
async def add_reply(
    ticket_id: str,
    reply: TicketReplyCreate,
    _admin: str = Depends(require_admin),
) -> TicketDetail:
    await DatabaseManager.ensure()
    ts = now_iso()
    async with aiosqlite.connect(DATABASE) as db:
        cursor = await db.execute("SELECT * FROM tickets WHERE id = ?", (ticket_id,))
        row = await cursor.fetchone()
        if row is None:
            raise HTTPException(status_code=404, detail="ticket not found")
        await db.execute(
            "INSERT INTO replies (ticket_id, author, body, created_at) VALUES (?, ?, ?, ?)",
            (ticket_id, reply.author, reply.body, ts),
        )
        await db.execute(
            "UPDATE tickets SET updated_at = ? WHERE id = ?",
            (ts, ticket_id),
        )
        await db.commit()
    await notify_email(
        row[2],
        f"[Ocelot Support] New reply on ticket {ticket_id}",
        f"{reply.author} replied:\n\n{reply.body}\n\nTicket ID: {ticket_id}\n",
    )
    return await get_ticket(ticket_id)


@app.get("/admin")
async def admin_page() -> FileResponse:
    return FileResponse(Path(__file__).with_name("admin.html"))
