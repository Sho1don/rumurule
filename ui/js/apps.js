// Per-app filter: the app list comes from the native side, the rules live in settings and the VPN service applies them when the interface comes up.

import { invoke } from "./api.js";
import { t } from "./i18n.js";
import { appendLog } from "./log.js";
import { closeSubpage, isSubpageOpen, openSubpage } from "./subpage.js";

// Bypass with an empty list already means "everything through the tunnel", so there is no Off mode: both choices always have a visible effect.
const MODES = [
  ["only", "apps.modeOn"],
  ["bypass", "apps.modeBypass"],
];

const DESCRIPTIONS = {
  only: "apps.descOn",
  bypass: "apps.descBypass",
};

const PALETTE = [
  "#2aabee",
  "#ff0033",
  "#4285f4",
  "#25d366",
  "#1db954",
  "#8a5a00",
  "#7b61ff",
  "#e8710a",
];

const state = {
  mode: "bypass",
  selected: new Set(),
  apps: null,
  loading: false,
  error: false,
  query: "",
};

let loaded = false;
let refs = null;

function modeIndex(mode) {
  return Math.max(0, MODES.findIndex(([name]) => name === mode));
}

function colorFor(name) {
  let hash = 0;
  for (const char of name) hash = (hash * 31 + char.charCodeAt(0)) >>> 0;
  return PALETTE[hash % PALETTE.length];
}

function initialOf(name) {
  return (name.trim()[0] ?? "?").toUpperCase();
}

async function save() {
  try {
    await invoke("settings_set_apps", {
      mode: state.mode,
      apps: [...state.selected],
    });
  } catch (error) {
    appendLog(`apps settings error: ${error}`);
  }
}

function updateCount() {
  const count = refs?.slot.querySelector("#apps-count");
  if (count) {
    count.textContent = t("apps.selectedCount", { count: state.selected.size });
  }
}

function appRow(app) {
  const row = document.createElement("label");
  row.className = "app-choice";
  row.dataset.search = `${app.label} ${app.package}`.toLowerCase();

  const tile = document.createElement(app.icon ? "img" : "span");
  if (app.icon) {
    tile.className = "app-icon";
    tile.src = `data:image/png;base64,${app.icon}`;
    tile.alt = "";
  } else {
    tile.className = "app-tile";
    tile.style.background = colorFor(app.label);
    tile.textContent = initialOf(app.label);
  }

  const name = document.createElement("span");
  name.className = "app-name";
  const label = document.createElement("span");
  label.className = "app-label";
  label.textContent = app.label;
  const packageName = document.createElement("span");
  packageName.className = "app-package";
  packageName.textContent = app.package;
  name.append(label, packageName);
  row.title = `${app.label} · ${app.package}`;

  const input = document.createElement("input");
  input.type = "checkbox";
  input.className = "app-check";
  input.checked = state.selected.has(app.package);
  row.dataset.selected = String(input.checked);
  input.addEventListener("change", () => {
    if (input.checked) state.selected.add(app.package);
    else state.selected.delete(app.package);
    row.dataset.selected = String(input.checked);
    updateCount();
    save();
  });

  row.append(tile, name, input);
  return row;
}

function filterRows() {
  if (!refs) return;
  const query = state.query.trim().toLowerCase();
  let shown = 0;
  for (const row of refs.slot.querySelectorAll(".app-choice")) {
    const match = !query || row.dataset.search.includes(query);
    row.hidden = !match;
    if (match) shown += 1;
  }
  const none = refs.slot.querySelector(".apps-no-match");
  if (none) none.hidden = shown > 0;
}

function renderBody() {
  if (!refs) return;
  refs.slot.textContent = "";

  if (state.loading) {
    const loading = document.createElement("p");
    loading.className = "muted subpage-note";
    loading.textContent = t("apps.loading");
    refs.slot.append(loading);
    return;
  }
  if (state.error) {
    const error = document.createElement("p");
    error.className = "muted subpage-note";
    error.textContent = t("apps.loadError");
    refs.slot.append(error);
    return;
  }
  if (!state.apps?.length) {
    const empty = document.createElement("p");
    empty.className = "muted subpage-note";
    empty.textContent = t("apps.empty");
    refs.slot.append(empty);
    return;
  }

  const search = document.createElement("label");
  search.className = "apps-search";
  search.innerHTML = `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor"
    stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
    <circle cx="11" cy="11" r="7"></circle><path d="M20 20l-3.5-3.5"></path>
  </svg>`;
  const input = document.createElement("input");
  input.type = "search";
  input.value = state.query;
  input.placeholder = t("apps.searchPlaceholder");
  input.addEventListener("input", () => {
    state.query = input.value;
    filterRows();
  });
  search.append(input);

  const head = document.createElement("div");
  head.className = "app-list-head";
  const total = document.createElement("span");
  total.className = "muted";
  total.textContent = t("apps.installed", { count: state.apps.length });
  const count = document.createElement("span");
  count.id = "apps-count";
  count.className = "muted";
  count.textContent = t("apps.selectedCount", { count: state.selected.size });
  head.append(total, count);

  const noMatch = document.createElement("p");
  noMatch.className = "muted subpage-note apps-no-match";
  noMatch.textContent = t("apps.empty");
  noMatch.hidden = true;

  const list = document.createElement("div");
  list.className = "app-choices";
  for (const app of state.apps) list.append(appRow(app));

  const note = document.createElement("p");
  note.className = "muted subpage-note";
  note.textContent = t("apps.applyNext");

  refs.slot.append(search, head, list, noMatch, note);
  filterRows();
}

function animatePill(from, to) {
  if (!refs?.pill) return;
  refs.pill.style.transform = `translateX(${to * 100}%)`;
  if (from === to) return;
  refs.pill.animate(
    [
      { transform: `translateX(${from * 100}%) scaleX(1)` },
      {
        transform: `translateX(${((from + to) / 2) * 100}%) scaleX(1.06)`,
        offset: 0.45,
      },
      { transform: `translateX(${to * 100}%) scaleX(1)` },
    ],
    { duration: 460, easing: "cubic-bezier(0.2, 0.8, 0.2, 1)" },
  );
}

function syncMode() {
  if (!refs) return;
  refs.segmented.dataset.selected = state.mode;
  for (const button of refs.buttons) {
    button.setAttribute(
      "aria-checked",
      String(button.dataset.mode === state.mode),
    );
  }
  refs.desc.textContent = t(DESCRIPTIONS[state.mode]);
  refs.pill.style.transform = `translateX(${modeIndex(state.mode) * 100}%)`;
}

function setMode(mode) {
  if (!refs || state.mode === mode) return;
  const from = modeIndex(state.mode);
  state.mode = mode;
  animatePill(from, modeIndex(mode));
  syncMode();
  renderBody();
  save();
}

function buildShell() {
  const content = document.createElement("div");
  content.className = "subpage-content apps-page";

  const card = document.createElement("div");
  card.className = "apps-mode-card";

  const segmented = document.createElement("div");
  segmented.className = "segmented";
  segmented.setAttribute("role", "radiogroup");
  segmented.setAttribute("aria-label", t("settings.mode"));

  const pill = document.createElement("span");
  pill.className = "segment-pill";
  pill.setAttribute("aria-hidden", "true");
  segmented.append(pill);

  const buttons = [];
  for (const [mode, key] of MODES) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "segment";
    button.dataset.mode = mode;
    button.setAttribute("role", "radio");
    button.textContent = t(key);
    button.addEventListener("click", () => setMode(mode));
    segmented.append(button);
    buttons.push(button);
  }

  const desc = document.createElement("p");
  desc.className = "apps-mode-desc";

  card.append(segmented, desc);

  const slot = document.createElement("div");
  slot.className = "apps-list-slot";

  const done = document.createElement("button");
  done.className = "tonal subpage-done";
  done.type = "button";
  done.textContent = t("apps.done");
  done.addEventListener("click", closeSubpage);

  content.append(card, slot, done);

  refs = { content, segmented, pill, buttons, desc, slot };
  syncMode();
  refs.pill.style.transform = `translateX(${modeIndex(state.mode) * 100}%)`;
  renderBody();
  return content;
}

async function load() {
  if (loaded) return;
  loaded = true;
  state.loading = true;
  openAppsPage();
  try {
    const [settings, apps] = await Promise.all([
      invoke("settings_get"),
      invoke("apps_list"),
    ]);
    state.mode = settings.appMode === "only" ? "only" : "bypass";
    state.selected = new Set(settings.apps ?? []);
    state.apps = Array.isArray(apps) ? apps : [];
    state.error = false;
  } catch (error) {
    state.error = true;
    appendLog(`apps list error: ${error}`);
  } finally {
    state.loading = false;
    if (isSubpageOpen() && refs) {
      syncMode();
      renderBody();
    }
  }
}

/** Open the page and fetch the list on first use. */
export function openAppsPage() {
  // A fresh visit starts with an empty search; the query lives only while the page is open.
  if (!isSubpageOpen()) {
    state.query = "";
    refs = null;
  }
  if (!refs) {
    openSubpage({ heading: t("apps.title"), content: buildShell() });
  }
  if (!loaded && !state.loading) load();
}

document.addEventListener("rumurule:locale", () => {
  if (!isSubpageOpen()) return;
  refs = null;
  openAppsPage();
});
