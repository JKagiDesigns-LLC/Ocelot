// Minimal geo/localization loader for Ocelot website.
// Loads /geo/{lang}.json and replaces [data-i18n] elements.
(function () {
  const DEFAULT_LANG = "en";

  function getStoredLang() {
    try {
      return localStorage.getItem("ocelot-lang");
    } catch (e) {
      return null;
    }
  }

  function detectLang() {
    return getStoredLang() || navigator.language?.split("-")[0] || DEFAULT_LANG;
  }

  async function loadLang(lang) {
    try {
      const res = await fetch(`/geo/${lang}.json`);
      if (!res.ok) throw new Error(res.statusText);
      return await res.json();
    } catch (e) {
      if (lang !== DEFAULT_LANG) return loadLang(DEFAULT_LANG);
      throw e;
    }
  }

  function applyStrings(strings) {
    document.querySelectorAll("[data-i18n]").forEach((el) => {
      const key = el.getAttribute("data-i18n");
      if (strings[key]) {
        el.textContent = strings[key];
      }
    });
    document.querySelectorAll("[data-i18n-placeholder]").forEach((el) => {
      const key = el.getAttribute("data-i18n-placeholder");
      if (strings[key]) {
        el.setAttribute("placeholder", strings[key]);
      }
    });
  }

  function addLangSwitcher(currentLang) {
    if (document.getElementById("ocelot-lang-switcher")) return;
    const nav = document.querySelector(".site-nav");
    if (!nav) return;
    const select = document.createElement("select");
    select.id = "ocelot-lang-switcher";
    select.setAttribute("aria-label", "Language");
    select.innerHTML = `<option value="en" ${currentLang === "en" ? "selected" : ""}>English</option>`;
    select.addEventListener("change", (e) => {
      try {
        localStorage.setItem("ocelot-lang", e.target.value);
      } catch (_) {}
      window.location.reload();
    });
    nav.appendChild(select);
  }

  async function init() {
    const lang = detectLang();
    const data = await loadLang(lang);
    document.documentElement.lang = data.lang || lang;
    document.documentElement.dir = data.dir || "ltr";
    applyStrings(data.strings || {});
    addLangSwitcher(lang);
  }

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", init);
  } else {
    init();
  }
})();
