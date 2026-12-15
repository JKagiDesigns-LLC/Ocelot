// Use a static registry file instead of an API endpoint
const REGISTRY_PATH = "extensions.json";

// Each category gets its own accent so a grid of listings reads at a glance:
// the stripe, the install badge and the category chip all take this colour.
const CATEGORY_COLORS = {
  Languages: "#569cd6",
  Formatters: "#4ec9b0",
  Linters: "#4ec9b0",
  Themes: "#c586c0",
  Keymaps: "#dcdcaa",
  "Programming Languages": "#569cd6",
  Debuggers: "#f14c4c",
  SCM: "#ce9178",
  "Other tools": "#858585",
};

function categoryColor(category) {
  return CATEGORY_COLORS[category] || "#007acc";
}

// Installs are the popularity signal; 47000000 should read as 47M, not as a
// wall of digits next to a title.
function formatInstalls(count) {
  if (!count) return "0 installs";
  if (count >= 1_000_000) {
    const millions = count / 1_000_000;
    return `${millions >= 10 ? Math.round(millions) : millions.toFixed(1)}M installs`;
  }
  if (count >= 1_000) return `${Math.round(count / 1_000)}K installs`;
  return `${count} installs`;
}

function escapeHtml(value) {
  return String(value ?? "")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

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
    card.className = "card mp-card revealed";
    card.style.setProperty("--mp-accent", categoryColor(ext.category));
    // VS Code's marketplace leads every listing with the extension's icon;
    // Open VSX serves it per extension, and the browser follows the redirect
    // from the `latest` path, so the static catalog needs no version pin.
    const parts = (ext.id || "").split(".");
    const iconUrl =
      parts.length > 1
        ? `https://open-vsx.org/api/${parts[0]}/${parts.slice(1).join(".")}/latest/file/icon.png`
        : "";
    card.innerHTML = `
        <span class="mp-installs">${escapeHtml(formatInstalls(ext.installs))}</span>
        <div class="mp-head">
          <img
            class="mp-icon"
            src="${iconUrl}"
            alt=""
            loading="lazy"
            onerror="this.remove()"
          />
          <div class="mp-head-text">
            <span class="mp-publisher">${escapeHtml(ext.publisher || "publisher")}</span>
            <div class="mp-title">${escapeHtml(ext.name || "Untitled")}</div>
          </div>
        </div>
        <span class="chip" style="color: ${categoryColor(ext.category)}; background: color-mix(in srgb, ${categoryColor(ext.category)} 14%, transparent); border-color: ${categoryColor(ext.category)}">${escapeHtml(ext.category || "Extension")}</span>
        <span class="chip chip-vscode">VS Code</span>
        <p class="mp-desc">${escapeHtml(ext.description || "")}</p>
        <div class="mp-actions">
          <span class="chip chip-install">v${escapeHtml(ext.version || "0.0.0")}</span>
          <a href="${escapeHtml(ext.homepageUrl)}" target="_blank" rel="noopener" class="btn btn-secondary">View source</a>
        </div>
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