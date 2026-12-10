"""Quick API tests for the support ticket backend."""

import os
import tempfile

from fastapi.testclient import TestClient

os.environ["OCELOT_SUPPORT_DB"] = os.path.join(tempfile.mkdtemp(), "test.db")
os.environ["OCELOT_ADMIN_TOKEN"] = "test-token"

from main import DATABASE, app

client = TestClient(app)


def setup_module() -> None:
    DATABASE.unlink(missing_ok=True)
    from main import DatabaseManager

    DatabaseManager.reset()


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


def test_admin_list_requires_token():
    r = client.get("/api/admin/tickets")
    assert r.status_code == 401


def test_admin_workflow():
    token = "test-token"
    create = client.post(
        "/api/tickets",
        json={
            "name": "Admin Test",
            "email": "admin-test@example.com",
            "subject": "Issue",
            "category": "question",
            "description": "Admin workflow test description.",
        },
    )
    assert create.status_code == 201
    ticket_id = create.json()["id"]

    list_resp = client.get("/api/admin/tickets", headers={"Authorization": f"Bearer {token}"})
    assert list_resp.status_code == 200
    assert any(t["id"] == ticket_id for t in list_resp.json())

    status_resp = client.post(
        f"/api/admin/tickets/{ticket_id}/status",
        json={"status": "investigating"},
        headers={"Authorization": f"Bearer {token}"},
    )
    assert status_resp.status_code == 200
    assert status_resp.json()["status"] == "investigating"

    reply_resp = client.post(
        f"/api/admin/tickets/{ticket_id}/reply",
        json={"author": "Support", "body": "Looking into it."},
        headers={"Authorization": f"Bearer {token}"},
    )
    assert reply_resp.status_code == 200
    assert any(r["body"] == "Looking into it." for r in reply_resp.json()["replies"])


def test_lookup_missing_ticket():
    r = client.get("/api/tickets/T-DOESNOTEXIST")
    assert r.status_code == 404
