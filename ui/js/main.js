// Application wiring: state, commands and event handlers.

import "./hints.js";
import "./modality.js";
import { invoke, listen } from "./api.js";
import { startCheckIndicator, stopCheckIndicator } from "./check-indicator.js";
import { appendLog } from "./log.js";
import { askName, openMenu } from "./menu.js";
import { initMotion } from "./motion.js";
import { pingLabel, pingTone, renderServers } from "./render.js";
import { initSettings } from "./settings.js";
import { initTabs, showTab } from "./tabs.js";
import { initTheme } from "./theme.js";
import { createWave } from "./wave.js";
import { initWelcome } from "./welcome.js";

const stateBadge = document.querySelector("#state");
const noticeRoot = document.querySelector("#notice");
const homeState = document.querySelector("#home-state");
const homeServer = document.querySelector("#home-server");
const homeMeta = document.querySelector("#home-meta");
const homeError = document.querySelector("#home-error");
const homeErrorReason = document.querySelector("#home-error-reason");
const homeErrorDismiss = document.querySelector("#home-error-dismiss");
const homeView = document.querySelector("#view-home");
const homeUptime = document.querySelector("#home-uptime");
const homeWave = document.querySelector("#home-wave");
const wave = createWave(homeWave);
const homeConnect = document.querySelector("#home-connect");
const serversRoot = document.querySelector("#servers");
const subInput = document.querySelector("#sub-url");
const addSubButton = document.querySelector("#add-sub");
const checkAllButton = document.querySelector("#check-all");
const checkOverlay = document.querySelector("#check-overlay");
const checkCount = document.querySelector("#check-count");

const COLLAPSED_KEY = "rumurule.collapsed";
const LAST_KEY = "rumurule.last";

let entries = [];
let subscriptions = [];
let running = false;
let connectedId = null;
let busy = false;
let pings = new Map();
let pingGeneration = 0;
/** Last health of every server; empty until a full check has run. */
let checks = new Map();
let checkRunning = false;
let pingKind = "tcp";
let collapsed = new Set(loadCollapsed());
let statusInfo = null;
let lastId = localStorage.getItem(LAST_KEY);
let showAddress = false;
/** Android-only rows and the Quick Settings tile are not part of the desktop. */
let mobile = false;
/** A row tap waits long enough for a second tap to mean "connect". */
const DOUBLE_TAP_MS = 280;
let pendingTap = null;
/** Latest connect stage reported by the backend, or null while none runs. */
let connectProgress = null;
/** Why the last connect attempt failed, shown until the next attempt. */
let connectError = null;

function loadCollapsed() {
  try {
    const raw = JSON.parse(localStorage.getItem(COLLAPSED_KEY) || "[]");
    return Array.isArray(raw) ? raw : [];
  } catch {
    return [];
  }
}

function saveCollapsed() {
  localStorage.setItem(COLLAPSED_KEY, JSON.stringify([...collapsed]));
}

let noticeTimer = null;

/** Shows a transient message above the dock. */
function showNotice(text, tone = "error") {
  if (!noticeRoot) return;
  noticeRoot.textContent = text;
  noticeRoot.dataset.tone = tone;
  noticeRoot.dataset.visible = "true";
  clearTimeout(noticeTimer);
  noticeTimer = setTimeout(() => {
    noticeRoot.dataset.visible = "false";
  }, 9000);
}

function setState(state, text) {
  stateBadge.dataset.state = state;
  stateBadge.textContent = text;
}

function render() {
  renderServers(
    entries,
    subscriptions,
    running,
    connectedId,
    targetEntry()?.id ?? null,
    pings,
    checks,
    collapsed,
    showAddress,
  );
  renderHome();
}

/** Name without leaking the endpoint; used when a server has no label. */
function serverLabel(entry) {
  return entry.profile.name || `Server ${entry.id.slice(0, 6)}`;
}

function serverMeta(entry) {
  const parts = [entry.profile.protocol.toUpperCase()];
  if (entry.profile.security && entry.profile.security !== "none") {
    parts.push(entry.profile.security.toUpperCase());
  }
  if (entry.profile.network && entry.profile.network !== "tcp") {
    parts.push(entry.profile.network);
  }
  // Privacy: the endpoint shows up only when the user asked for it.
  if (showAddress) parts.push(`${entry.profile.server}:${entry.profile.port}`);
  return parts.join(" · ");
}

/** The server the Connect button acts on: live, last used, then the first. */
function targetEntry() {
  return (
    entryById(connectedId) ??
    entryById(lastId) ??
    entries.find((entry) => entry.profile.port > 0) ??
    entries[0] ??
    null
  );
}

function formatUptime(ms) {
  const total = Math.max(0, Math.floor(ms / 1000));
  const hours = String(Math.floor(total / 3600)).padStart(2, "0");
  const minutes = String(Math.floor((total % 3600) / 60)).padStart(2, "0");
  const seconds = String(total % 60).padStart(2, "0");
  return `${hours}:${minutes}:${seconds}`;
}

function renderUptime() {
  const since = statusInfo?.since;
  const show = running && typeof since === "number";
  homeUptime.hidden = !show;
  if (show) homeUptime.textContent = formatUptime(Date.now() - since);
}

/** Connection tab: state, server, session timer and the main button. */
function renderHome() {
  const entry = targetEntry();
  const connecting = stateBadge.dataset.state === "connecting";
  const failed = Boolean(connectError) && !running && !connecting;
  homeServer.textContent = entry ? serverLabel(entry) : "No server selected";
  homeMeta.textContent = entry
    ? serverMeta(entry)
    : "Add a subscription in the Servers tab.";
  // A failure gets its own error container; the server meta stays factual.
  homeError.hidden = !failed;
  if (failed) homeErrorReason.textContent = connectError;
  // While connecting the wave reports the stage; after a successful connect it keeps flowing as a quiet sign that the tunnel is alive.
  homeState.dataset.state = running
    ? "online"
    : connecting
      ? "connecting"
      : failed
        ? "failed"
        : "offline";
  homeState.textContent = running
    ? "connected"
    : connecting
      ? "connecting"
      : failed
        ? "failed"
        : "offline";
  const known = typeof connectProgress?.value === "number";
  if (connecting) {
    homeWave.hidden = false;
    wave.set(known ? "determinate" : "connecting", known ? connectProgress.value : 0);
  } else if (running) {
    // The wave stays for the whole session, not just the connect animation.
    homeWave.hidden = false;
    wave.set("connected", 1);
  } else {
    homeWave.hidden = true;
    wave.set("idle");
  }
  const percent = known ? ` ${Math.round(connectProgress.value * 100)}%` : "";
  homeConnect.textContent = running
    ? "Disconnect"
    : connecting
      ? `Connecting…${percent}`
      : "Connect";
  homeConnect.disabled = connecting;
  renderUptime();
}

function entryById(id) {
  return entries.find((entry) => entry.id === id);
}

async function reload({ probe = true } = {}) {
  [entries, subscriptions] = await Promise.all([
    invoke("profiles_list"),
    invoke("subscriptions_list"),
  ]);

  const known = new Set(entries.map((entry) => entry.id));
  for (const id of pings.keys()) {
    if (!known.has(id)) pings.delete(id);
  }

  render();
  await syncTileProfile();
  if (probe) pingGroup(null);
}

/** Keep the tile's prepared profile in step with the selected server. */
async function syncTileProfile(id = targetEntry()?.id ?? null) {
  if (!mobile) return;
  try {
    await invoke("tile_prepare", { id });
  } catch (error) {
    appendLog(`tile: ${error}`);
  }
}

/** Watch the session so a tile click shows up even when the panel is closed. */
async function watchSession() {
  if (busy) return;
  try {
    const status = await invoke("tunnel_status");
    if (status.running) {
      if (!running) await refreshStatus();
      return;
    }
    if (running) {
      await refreshStatus();
      return;
    }
    // The window may have stayed visible while the tile started a headless session, so a status change would not produce a visibility event.
    if (mobile) {
      const tile = await invoke("tile_status").catch(() => null);
      if (tile?.running) await refreshStatus();
    }
  } catch {
    // The backend may still be shutting down; the next tick tries again.
  }
}

async function refreshStatus() {
  let status = await invoke("tunnel_status");
  let tile = null;
  // A session started from the tile has no window behind it, so its status is the only way the page learns that the tunnel is already up.
  if (!status.running && mobile) {
    tile = await invoke("tile_status").catch(() => null);
    if (tile?.running) status = tile;
  }
  statusInfo = status;
  running = status.running;
  if (running) {
    // A rebuilt window (closed to the tray, then reopened) starts empty: the session is still up in the backend, so the last server is taken as the live one instead of leaving every row idle.
    connectedId = tile?.id ?? connectedId ?? lastId;
  } else {
    connectedId = null;
    connectProgress = null;
  }
  setState(running ? "online" : "offline", running ? "connected" : "offline");
  render();
}

/** Run one command at a time and surface failures in the log. */
async function guard(task, { connect = false } = {}) {
  if (busy) return;
  busy = true;
  try {
    await task();
  } catch (error) {
    setState("error", "error");
    appendLog(`error: ${error}`);
    if (connect) {
      // A toggle that silently snaps back is worse than no toggle: say what went wrong and keep it on the card until the next attempt.
      connectError = connectFailure(error);
      // On the Connect tab the error container already explains the failure; a toast there would just repeat it over the Connect button.
      if (homeView?.dataset.active !== "true") showNotice(connectError, "error");
      renderHome();
    }
  } finally {
    busy = false;
    await refreshStatus().catch(() => {});
  }
}

/** Turns helper/Xray failure text into one readable line. */
function connectFailure(error) {
  const text = String(error ?? "").trim();
  if (/not pass traffic|does not pass/i.test(text)) {
    return "Server is not responding – try another one.";
  }
  if (/cancelled|canceled|dismissed/i.test(text)) return "Connection cancelled.";
  if (/timed out|timeout/i.test(text)) return "Connection timed out.";
  if (/unreachable|no route/i.test(text)) return "Network is unreachable.";
  if (/not installed|missing/i.test(text)) return "The tunnel helper is not installed.";
  return text.length > 160 ? `${text.slice(0, 160)}…` : text;
}

/** Dim the window while every server is probed. */
function showCheckOverlay(done, total) {
  checkOverlay.hidden = false;
  checkCount.textContent = total ? `${done}/${total}` : "";
  startCheckIndicator();
}

function hideCheckOverlay() {
  checkOverlay.hidden = true;
  stopCheckIndicator();
}

/** Test every server through the tunnel, with the split rules in place. */
async function checkAllServers() {
  if (checkRunning || !entries.length) return;
  checkRunning = true;
  // A full check replaces the stale latency numbers; a red "fail" beside a green mark would read as a contradiction.
  pings.clear();
  pingGeneration += 1;
  checks = new Map(
    entries.map((entry) => [entry.id, { id: entry.id, state: "checking" }]),
  );
  render();
  showCheckOverlay(0, entries.length);

  try {
    const results = await invoke("check_servers");
    // The per-server events painted the marks on the way; this reconciles the final set in case one event was missed.
    checks = new Map(results.map((check) => [check.id, check]));
  } catch (error) {
    appendLog(`server check error: ${error}`);
    showNotice("Server check failed");
  } finally {
    checkRunning = false;
    hideCheckOverlay();
    render();
  }
}

function paintPing(id) {
  const badge = serversRoot.querySelector(`[data-ping-id="${id}"]`);
  if (!badge) return;
  const state = pings.get(id);
  badge.textContent = pingLabel(state);
  badge.dataset.state = pingTone(state);
  badge.title = state?.error ?? `Measure ${pingKind.toUpperCase()} latency`;
}

/** Proxy probes boot a temporary Xray per server, so they run fewer at a time. */
function pingConcurrency() {
  return pingKind === "proxy" ? 3 : 6;
}

async function pingEntry(entry) {
  if (!entry || !entry.profile.server) return;
  if (pingKind !== "icmp" && !entry.profile.port) return;
  pings.set(entry.id, { pending: true });
  paintPing(entry.id);

  try {
    const ms = await invoke("ping_entry", { id: entry.id });
    pings.set(entry.id, { ms });
  } catch (error) {
    pings.set(entry.id, { error: String(error) });
  }
  paintPing(entry.id);
}

/** Probe a group (`subscription` id, `"__saved"` for loose servers) or every server when `null`, a few at a time, without blocking the list. */
async function pingGroup(subscription) {
  const generation = ++pingGeneration;
  const inGroup = (entry) => {
    if (subscription === null) return true;
    if (subscription === "__saved") return !entry.subscription;
    return entry.subscription === subscription;
  };

  const queue = entries.filter(
    (entry) =>
      inGroup(entry) &&
      entry.profile.server &&
      (pingKind === "icmp" || entry.profile.port > 0),
  );
  const worker = async () => {
    while (queue.length && generation === pingGeneration) {
      await pingEntry(queue.shift());
    }
  };
  const workers = Math.min(pingConcurrency(), queue.length);
  await Promise.all(Array.from({ length: workers }, worker));
}

function clearPendingTap() {
  if (!pendingTap) return;
  window.clearTimeout(pendingTap.timer);
  pendingTap = null;
}

/** Double tap: connect this server and show the live session. */
async function connectServer(entry) {
  showTab("home");
  if (entry.id === connectedId) return;
  await guard(() => connectEntry(entry.id), { connect: true });
}

/** One tap selects; a second tap on the same row connects at once. */
function handleRowTap(entry) {
  if (pendingTap?.id === entry.id) {
    clearPendingTap();
    connectServer(entry);
    return;
  }
  clearPendingTap();
  pendingTap = {
    id: entry.id,
    timer: window.setTimeout(() => {
      pendingTap = null;
      selectEntry(entry);
    }, DOUBLE_TAP_MS),
  };
}

/** A row click selects the server; a running session moves to it at once. */
async function selectEntry(entry) {
  if (entry.id === connectedId) return;
  connectError = null;
  lastId = entry.id;
  localStorage.setItem(LAST_KEY, entry.id);
  await syncTileProfile(entry.id);
  if (running) {
    await guard(() => connectEntry(entry.id), { connect: true });
    return;
  }
  render();
}

async function connectEntry(id) {
  await syncTileProfile(id);
  connectProgress = null;
  connectError = null;
  setState("connecting", "connecting");
  renderHome(); // The fast loading wave appears before the round trip ends.
  const status = await invoke("connect_entry", { id });
  connectedId = id;
  lastId = id;
  localStorage.setItem(LAST_KEY, id);
  statusInfo = status;
  running = true;
  appendLog(
    status.mode === "tun"
      ? `tun ${status.interface} · socks5 :${status.socksPort} · http :${status.httpPort} · pid ${status.pid}`
      : `socks5 127.0.0.1:${status.socksPort} · http 127.0.0.1:${status.httpPort} · pid ${status.pid}`,
  );
  setState("online", "connected");
  render();
}

async function disconnect() {
  await invoke("disconnect");
  connectedId = null;
  statusInfo = null;
  running = false;
  connectProgress = null;
  connectError = null;
  appendLog("disconnected");
  setState("offline", "offline");
  render();
}

async function importSource(value) {
  if (/^(vless|vmess|trojan|ss):\/\//i.test(value)) {
    await invoke("profile_add", { link: value });
  } else {
    await invoke("subscription_add", { url: value });
  }
}

function renameEntry(entry) {
  askName({
    title: "Rename server",
    label: "Server name",
    value: entry.profile.name || entry.profile.server,
  }).then((name) => {
    if (name === null) return;
    guard(async () => {
      entries = await invoke("profile_rename", { id: entry.id, name });
      render();
    });
  });
}

function renameSubscription(id) {
  const subscription = subscriptions.find((item) => item.id === id);
  if (!subscription) return;
  askName({
    title: "Rename subscription",
    label: "Subscription name",
    value: subscription.title || subscription.url,
  }).then((title) => {
    if (title === null) return;
    guard(async () => {
      subscriptions = await invoke("subscription_rename", { id, title });
      render();
    });
  });
}

function togglePin(entry) {
  guard(async () => {
    entries = await invoke("profile_pin", { id: entry.id, pinned: !entry.pinned });
    render();
  });
}

function removeEntry(entry) {
  guard(async () => {
    if (connectedId === entry.id) await disconnect();
    entries = await invoke("profile_remove", { id: entry.id });
    await reload({ probe: false });
  });
}

function removeSubscription(id) {
  guard(async () => {
    const connected = entryById(connectedId);
    if (connected?.subscription === id) await disconnect();
    entries = await invoke("subscription_remove", { id });
    collateralForget(id);
    await reload({ probe: false });
  });
}

function collateralForget(id) {
  collapsed.delete(id);
  saveCollapsed();
}

function refreshSubscription(button, id) {
  guard(async () => {
    button.disabled = true;
    entries = await invoke("subscription_refresh", { id });
    subscriptions = await invoke("subscriptions_list");
    render();
    appendLog("subscription refreshed");
    pingGroup(id);
  });
}

function toggleCollapsed(target) {
  if (collapsed.has(target)) collapsed.delete(target);
  else collapsed.add(target);
  saveCollapsed();
  render();
}

function openEntryMenu(anchor, entry) {
  openMenu(
    anchor,
    [
      { label: "Test ping", action: "ping" },
      { label: "Rename", action: "rename" },
      { label: entry.pinned ? "Unpin" : "Pin to top", action: "pin" },
      { label: "Remove", action: "remove", danger: true },
    ],
    (action) => {
      if (action === "ping") pingEntry(entry);
      else if (action === "rename") renameEntry(entry);
      else if (action === "pin") togglePin(entry);
      else if (action === "remove") removeEntry(entry);
    },
  );
}

function openSubscriptionMenu(anchor, id) {
  openMenu(
    anchor,
    [
      { label: "Test ping", action: "ping" },
      { label: "Refresh", action: "refresh" },
      { label: "Rename", action: "rename" },
      { label: "Remove", action: "remove", danger: true },
    ],
    (action) => {
      if (action === "ping") pingGroup(id);
      else if (action === "refresh") refreshSubscription(anchor, id);
      else if (action === "rename") renameSubscription(id);
      else if (action === "remove") removeSubscription(id);
    },
  );
}

addSubButton.addEventListener("click", () =>
  guard(async () => {
    const value = subInput.value.trim();
    if (!value) return;
    addSubButton.disabled = true;
    addSubButton.textContent = "…";
    try {
      await importSource(value);
      subInput.value = "";
      await reload();
      appendLog("source imported");
    } catch (error) {
      appendLog(`import failed: ${error}`);
      throw error;
    } finally {
      addSubButton.disabled = false;
      addSubButton.textContent = "Add";
    }
  }),
);

serversRoot.addEventListener("click", (event) => {
  const button = event.target.closest("button");

  if (button) {
    // A button is an immediate action; a pending row tap must not fire later.
    clearPendingTap();
    const action = button.dataset.action;
    if (action === "collapse") {
      toggleCollapsed(button.dataset.target);
      return;
    }
    if (action === "ping-all") {
      pingGroup(button.dataset.subscription);
      return;
    }
    const subscription = button.dataset.subscription;
    if (action === "refresh") {
      refreshSubscription(button, subscription);
      return;
    }
    if (action === "remove-sub") {
      removeSubscription(subscription);
      return;
    }
    if (action === "sub-menu") {
      openSubscriptionMenu(button, subscription);
      return;
    }
  }

  // One tap picks the server; a double tap connects and opens Connect.
  const item = event.target.closest(".item");
  if (!item) return;
  const entry = entryById(item.dataset.id);
  if (!entry) return;

  const action = button?.dataset.action;
  if (action === "remove") {
    removeEntry(entry);
  } else if (action === "ping") {
    pingEntry(entry);
  } else if (action === "entry-menu") {
    openEntryMenu(button, entry);
  } else {
    handleRowTap(entry);
  }
});

window.addEventListener("error", (event) => {
  appendLog(`js error: ${event.message}`);
});

listen("xray-log", (event) => appendLog(event.payload));

/** One server finished its health check; the overlay counts them down. */
listen("server-check", (event) => {
  const { check, done, total } = event.payload ?? {};
  if (!check) return;
  checks.set(check.id, check);
  showCheckOverlay(done, total);
  render();
});

/** The backend reports real connect stages; the wave is determinate meanwhile. */
listen("tunnel-progress", (event) => {
  const value = event.payload?.value;
  if (typeof value !== "number") return;
  connectProgress = { value, label: event.payload.label ?? "" };
  if (stateBadge.dataset.state === "connecting" || running) renderHome();
});

/** The backend fuse stopped a session the user did not stop. */
listen("tunnel-ended", (event) => {
  const mode = event.payload?.mode === "tun" ? "TUN" : "proxy";
  showNotice(`Connection lost (${mode}) – settings restored`);
  connectProgress = null;
  refreshStatus().catch(() => {});
});

window.addEventListener("rumurule:ping-settings", (event) => {
  pingKind = event.detail.pingKind;
  pings.clear();
  render();
  pingGroup(null);
});

/** New split rules make the last health check stale. */
window.addEventListener("rumurule:split-changed", () => {
  checks.clear();
  render();
});

/** The privacy switch changed; repaint without re-probing. */
window.addEventListener("rumurule:show-address", (event) => {
  showAddress = event.detail === true;
  render();
});

/** Fades the boot overlay away once the first status round trip is done, but
 *  keeps it up for a moment so the branded start does not flash. */
const bootStarted = performance.now();
function finishBoot() {
  const boot = document.querySelector("#boot");
  if (!boot) return;
  const wait = Math.max(0, 600 - (performance.now() - bootStarted));
  window.setTimeout(() => {
    boot.classList.add("done");
    window.setTimeout(() => boot.remove(), 320);
  }, wait);
}

async function start() {
  const platform = await invoke("platform").catch(() => "");
  mobile = platform === "android" || platform === "ios";
  document.body.classList.toggle("mobile", mobile);
  // The window is hidden until the page is parsed, so it opens straight onto the boot overlay.
  invoke("ui_boot").catch(() => {});
  // A page that never finishes booting must not keep the overlay up forever.
  window.setTimeout(finishBoot, 6000);

  try {
    const settings = await invoke("settings_get");
    pingKind = settings.pingKind;
    showAddress = settings.showAddress === true;
  } catch (error) {
    appendLog(`settings error: ${error}`);
  }
  try {
    const saved = await invoke("check_results");
    checks = new Map(saved.map((check) => [check.id, check]));
  } catch (error) {
    appendLog(`check results error: ${error}`);
  }
  await reload();
  await refreshStatus();
  finishBoot();
  // A tile can change the session while the page is in the background, so the state is re-read whenever the window comes back.
  document.addEventListener("visibilitychange", () => {
    if (!document.hidden && !busy) refreshStatus().catch(() => {});
  });
  // The timer was idle while its section was off screen, so it catches up the moment the section shows.
  document.addEventListener("viewchange", (event) => {
    if (event.detail === "home") renderUptime();
  });
  // A hidden window has nothing to show, so the poll and the timer stay quiet until it comes back.
  setInterval(() => {
    if (!document.hidden) watchSession();
  }, 2000);
  setInterval(() => {
    if (!document.hidden && homeView.dataset.active === "true") renderUptime();
  }, 1000);
  if (!mobile) await initWelcome();

  homeConnect.addEventListener("click", () =>
    guard(async () => {
      if (running) {
        await disconnect();
        return;
      }
      const entry = targetEntry();
      if (!entry) {
        appendLog("no server selected");
        return;
      }
      await connectEntry(entry.id);
    }, { connect: true }),
  );

  homeErrorDismiss.addEventListener("click", () => {
    connectError = null;
    renderHome();
  });

  checkAllButton.addEventListener("click", () => {
    // The results and their marks live in Servers, so go there first.
    showTab("servers", { fade: true });
    checkAllServers();
  });
}

initTheme();
initMotion();
initTabs();
initSettings();
start().catch((error) => appendLog(`error: ${error}`));
