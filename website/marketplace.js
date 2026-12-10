// Use a static registry file instead of an API endpoint
const REGISTRY_PATH = "extensions.json";

function renderExtensions(extensions) {
  const grid = document.getElementById("extension-grid");
  if (!grid) return;

  grid.innerHTML = "";
  if (extensions.length === 0) {
    grid.innerHTML = `
        <div class="card placeholder">
          <div class="card-meta">No results</div>
          <h3>No extensions found</h3>
          <p>Try a different search term, or publish the first one.</p>
        </div>`;
    return;
  }

  for (const ext of extensions) {
    const card = document.createElement("div");
    card.className = "card";
    card.innerHTML = `
        <div class="card-meta">${ext.category || "Extension"} · ${ext.version || "0.0.0"} · ${ext.installs || 0} installs</div>
        <h3>${ext.name || "Untitled"}</h3>
        <p>${ext.description || ""}</p>
        <a href="${ext.homepageUrl}" target="_blank" class="btn btn-secondary" style="margin-top: 10px; display: inline-block;">View Source</a>
      `;
    grid.appendChild(card);
  }
}

document.addEventListener("DOMContentLoaded", async () => {
  try {
    const res = await fetch(REGISTRY_PATH);
    if (!res.ok) throw new Error(`registry returned ${res.status}`);
    const extensions = await res.json();
    renderExtensions(extensions);

    const search = document.getElementById("search");
    const searchBox = document.getElementById("extension-search");
    if (searchBox) searchBox.hidden = false;
    if (search) {
      search.addEventListener("input", () => {
        const term = search.value.toLowerCase();
        const filtered = extensions.filter(
          (e) =>
            (e.name || "").toLowerCase().includes(term) ||
            (e.category || "").toLowerCase().includes(term) ||
            (e.description || "").toLowerCase().includes(term),
        );
        renderExtensions(filtered);
      });
    }
  } catch (err) {
    // Keep the placeholder visible; registry may not be live yet.
    console.warn("Could not load marketplace registry:", err.message);
  }
});
