// Material You dynamic color: derive a tonal palette from the desktop accent.

import { invoke, listen } from "./api.js";

const FALLBACK_ACCENT = "#4f6d8f";

const THEME_KEY = "rumurule.theme";
const root = document.documentElement;
const darkQuery = window.matchMedia("(prefers-color-scheme: dark)");

let accent = FALLBACK_ACCENT;
let systemDark = null;
// "system", "light" or "dark": the user's choice, not the system's.
let preference = loadPreference();

function loadPreference() {
  try {
    const saved = localStorage.getItem(THEME_KEY);
    if (saved === "light" || saved === "dark") return saved;
  } catch {
    // Storage can be disabled; the system scheme still works.
  }
  return "system";
}

export function currentTheme() {
  return preference;
}

/** Switch the scheme and remember it; `system` follows the platform again. */
export function setTheme(next, { persist = true } = {}) {
  preference = next === "light" || next === "dark" ? next : "system";
  if (persist) {
    try {
      localStorage.setItem(THEME_KEY, preference);
    } catch {
      // The choice lasts for the session when storage is unavailable.
    }
  }
  apply();
  document.dispatchEvent(new CustomEvent("rumurule:theme", { detail: preference }));
  return preference;
}

function resolveDark() {
  if (preference === "dark") return true;
  if (preference === "light") return false;
  return systemDark ?? darkQuery.matches;
}

function parseHex(hex) {
  const value = hex.replace("#", "");
  return [
    parseInt(value.slice(0, 2), 16),
    parseInt(value.slice(2, 4), 16),
    parseInt(value.slice(4, 6), 16),
  ];
}

function toHsl([r, g, b]) {
  const rn = r / 255;
  const gn = g / 255;
  const bn = b / 255;
  const max = Math.max(rn, gn, bn);
  const min = Math.min(rn, gn, bn);
  const l = (max + min) / 2;

  if (max === min) return [0, 0, l];

  const d = max - min;
  const s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
  let h;
  if (max === rn) h = ((gn - bn) / d + (gn < bn ? 6 : 0)) / 6;
  else if (max === gn) h = ((bn - rn) / d + 2) / 6;
  else h = ((rn - gn) / d + 4) / 6;

  return [h * 360, s, l];
}

const hsl = (h, s, l) => `hsl(${h.toFixed(1)} ${(s * 100).toFixed(1)}% ${(l * 100).toFixed(1)}%)`;

function palette(hex, dark) {
  const [h, rawS] = toHsl(parseHex(hex));
  const s = Math.min(Math.max(rawS, 0.28), 0.72);

  if (dark) {
    return {
      "--md-primary": hsl(h, s * 0.85, 0.78),
      "--md-on-primary": hsl(h, s, 0.16),
      "--md-primary-container": hsl(h, s * 0.55, 0.3),
      "--md-on-primary-container": hsl(h, s * 0.8, 0.9),
      "--md-secondary-container": hsl(h, s * 0.35, 0.26),
      "--md-on-secondary-container": hsl(h, s * 0.6, 0.9),
      "--md-surface": hsl(h, 0.12, 0.075),
      "--md-surface-container": hsl(h, 0.1, 0.13),
      "--md-surface-container-high": hsl(h, 0.09, 0.17),
      "--md-surface-container-highest": hsl(h, 0.08, 0.22),
      "--md-active-indicator": hsl(h, Math.min(s, 0.5), 0.36),
      "--md-on-surface": hsl(h, 0.1, 0.9),
      "--md-on-surface-variant": hsl(h, 0.08, 0.78),
      "--md-outline": hsl(h, 0.08, 0.55),
      "--md-outline-variant": hsl(h, 0.1, 0.3),
      "--md-error": "#ffb4ab",
      "--md-error-container": "#93000a",
      "--md-on-error-container": "#ffdad6",
      "--md-success": "#8fd8a8",
      "--md-warning": "#ffd27d",
    };
  }

  return {
    "--md-primary": hsl(h, s, 0.38),
    "--md-on-primary": "#ffffff",
    "--md-primary-container": hsl(h, s * 0.55, 0.9),
    "--md-on-primary-container": hsl(h, s * 0.8, 0.15),
    "--md-secondary-container": hsl(h, s * 0.3, 0.9),
    "--md-on-secondary-container": hsl(h, s * 0.6, 0.18),
    "--md-surface": hsl(h, 0.35, 0.985),
    "--md-surface-container": hsl(h, 0.22, 0.93),
    "--md-surface-container-high": hsl(h, 0.18, 0.9),
    "--md-surface-container-highest": hsl(h, 0.16, 0.86),
    "--md-active-indicator": hsl(h, Math.min(s, 0.55), 0.86),
    "--md-on-surface": hsl(h, 0.15, 0.12),
    "--md-on-surface-variant": hsl(h, 0.08, 0.35),
    "--md-outline": hsl(h, 0.05, 0.48),
    "--md-outline-variant": hsl(h, 0.12, 0.78),
    "--md-error": "#ba1a1a",
    "--md-error-container": "#ffdad6",
    "--md-on-error-container": "#410002",
    "--md-success": "#2e6b40",
    "--md-warning": "#8a5a00",
  };
}

let barsDark = null;

function apply() {
  const dark = resolveDark();
  root.dataset.theme = dark ? "dark" : "light";
  // Native controls and scrollbars follow the chosen scheme too.
  root.style.colorScheme = dark ? "dark" : "light";
  for (const [name, value] of Object.entries(palette(accent, dark))) {
    root.style.setProperty(name, value);
  }
  // The phone draws the app under its bars; keep their icons readable.
  if (barsDark !== dark) {
    barsDark = dark;
    invoke("system_bars", { dark }).catch(() => {});
  }
}

// The accent and night mode the platform reports, if it reports any.
function syncSystemTheme() {
  invoke("system_theme")
    .then((theme) => {
      if (!theme) return;
      accent = theme.accent;
      systemDark = theme.dark;
      apply();
    })
    .catch(() => {
      // The platform palette is optional: fall back to the media query.
    });
}

/** Load the system palette and follow later changes. */
export function initTheme() {
  apply();
  syncSystemTheme();

  listen("system-theme", (event) => {
    if (!event.payload) return;
    accent = event.payload.accent;
    systemDark = event.payload.dark;
    apply();
  });

  darkQuery.addEventListener("change", () => {
    // The cached night flag belongs to the old mode: repaint from the media query and let the platform palette catch up.
    systemDark = null;
    apply();
    syncSystemTheme();
  });
}
