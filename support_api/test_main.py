"""Quick API tests for the support ticket backend."""

import os
import tempfile

os.environ["OCELOT_SUPPORT_DB"] = os.path.join(tempfile.mkdtemp(), "test.db")

from fastapi.testclient import TestClient
from main import app

client = TestClient(app)


def test_health():
    r = client.get("/api/health")
    assert r.status_code == 200
    assert r.json()["status"] == "ok"


def test_create_and_lookup_ticket():
    payload = {
        "name": "Avery",
        "email": "avery@example.com",
        "subject": "Cursor lags",
        "category": "bug",
        "description": "When I type quickly the cursor falls behind by several characters.",
    }
    create = client.post("/api/tickets", json=payload)
    assert create.status_code == 201
    body = create.json()
    assert body["status"] == "open"
    assert body["subject"] == payload["subject"]
    ticket_id = body["id"]

    lookup = client.get(f"/api/tickets/{ticket_id}")
    assert lookup.status_code == 200
    detail = lookup.json()
    assert detail["description"] == payload["description"]
    assert detail["replies"] == []


def test_lookup_missing_ticket():
    r = client.get("/api/tickets/T-DOESNOTEXIST")
    assert r.status_code == 404
