const API_BASE = "http://127.0.0.1:8000";

document.addEventListener("DOMContentLoaded", () => {
  const form = document.getElementById("ticket-form");
  const status = document.getElementById("form-status");

  if (form) {
    form.addEventListener("submit", async (e) => {
      e.preventDefault();
      status.textContent = "Submitting...";
      status.className = "hint";

      const data = {
        name: form.elements["name"].value.trim(),
        email: form.elements["email"].value.trim(),
        category: form.elements["category"].value,
        subject: form.elements["subject"].value.trim(),
        description: form.elements["description"].value.trim(),
      };

      try {
        const res = await fetch(`${API_BASE}/api/tickets`, {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify(data),
        });

        if (!res.ok) {
          const err = await res.json().catch(() => ({}));
          throw new Error(err.detail || `Server returned ${res.status}`);
        }

        const ticket = await res.json();
        status.textContent = `Ticket created: ${ticket.id}. Save this ID to check status later.`;
        status.className = "hint success";
        form.reset();
      } catch (err) {
        status.textContent = `Failed to submit: ${err.message}`;
        status.className = "hint error";
      }
    });
  }

  const lookupForm = document.getElementById("lookup-form");
  const resultBox = document.getElementById("ticket-result");

  if (lookupForm) {
    lookupForm.addEventListener("submit", async (e) => {
      e.preventDefault();
      resultBox.hidden = true;
      const ticketId = lookupForm.elements["ticket-id"].value.trim();

      try {
        const res = await fetch(`${API_BASE}/api/tickets/${ticketId}`);
        if (!res.ok) {
          if (res.status === 404) {
            resultBox.textContent = "Ticket not found.";
          } else {
            resultBox.textContent = `Error: ${res.status}`;
          }
          resultBox.hidden = false;
          return;
        }

        const ticket = await res.json();
        resultBox.innerHTML = `
          <strong>${ticket.id}</strong> — ${ticket.status}<br/>
          Subject: ${ticket.subject}<br/>
          Category: ${ticket.category}<br/>
          Opened: ${ticket.created_at}<br/>
          Updated: ${ticket.updated_at}
        `;
        resultBox.hidden = false;
      } catch (err) {
        resultBox.textContent = `Network error: ${err.message}`;
        resultBox.hidden = false;
      }
    });
  }
});
