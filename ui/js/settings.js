import { invoke } from "./api.js";
import { openAboutPage } from "./about.js";
import { openAppsPage } from "./apps.js";
import { currentLocale, setLocale, t } from "./i18n.js";
import { currentTheme, setTheme } from "./theme.js";
import { initPopupSelect, syncPopupSelects } from "./popup-select.js";
import { appendLog } from "./log.js";
import { openWelcome } from "./welcome.js";

const proxyToggle = document.querySelector("#proxy-toggle");
const pingKinds = [...document.querySelectorAll('input[name="ping-kind"]')];
const pingMode = document.querySelector("#ping-mode");
const pingUrl = document.querySelector("#ping-url");
const pingProxy = document.querySelector("#ping-proxy");
const tunToggle = document.querySelector("#tun-toggle");
const showIpToggle = document.querySelector("#show-ip-toggle");
const developerToggle = document.querySelector("#developer-toggle");
const developerNote = document.querySelector("#developer-note");
const homeEndpoint = document.querySelector("#home-endpoint");
const tunStatus = document.querySelector("#tun-status");
const tunInfo = document.querySelector("#tun-info");
const pingBlock = document.querySelector("#ping-block");
const pingToggle = document.querySelector("#ping-toggle");
const pingSummary = document.querySelector("#ping-summary");
const splitBlock = document.querySelector("#split-block");
const splitToggle = document.querySelector("#split-toggle");
const splitMode = document.querySelector("#split-mode");
const splitFields = document.querySelector("#split-fields");
const presetRussia = document.querySelector("#split-preset-ru");
const presetPrivate = document.querySelector("#split-preset-private");
const splitEntries = document.querySelector("#split-entries");
const splitState = document.querySelector("#split-state");
const coreVersion = document.querySelector("#core-version");
const openApps = document.querySelector("#open-apps");
const openAbout = document.querySelector("#open-about");
const themeSwitch = document.querySelector("#theme-switch");
const themeButtons = [...document.querySelectorAll("#theme-switch [data-theme]")];
const themePill = document.querySelector("#theme-switch .segment-pill");

let current = null;
// Whether the one-time privileged setup covers this user; without it the system asks for a password at every tunnel start.
let setupInstalled = false;
// The setup offer is shown once per run, when TUN is switched on.
let setupOffered = false;

const isProxy = (kind) => kind === "proxy";

const PING_LABELS = { proxy: "settings.pingProxy", tcp: "TCP", icmp: "ICMP" };
const PING_MODES = {
  default: "settings.pingDefault",
  double: "settings.pingDouble",
  keepalive: "settings.pingKeepalive",
};
const PING_COLLAPSED_KEY = "rumurule.pingCollapsed";
const SPLIT_COLLAPSED_KEY = "rumurule.splitCollapsed";

function setPingCollapsed(collapsed) {
  pingBlock.dataset.collapsed = String(collapsed);
  pingToggle.setAttribute("aria-expanded", String(!collapsed));
  localStorage.setItem(PING_COLLAPSED_KEY, String(collapsed));
}

function pingSummaryText(kind, mode) {
  const key = PING_LABELS[kind] ?? "TCP";
  const label = key.includes(".") ? t(key) : key;
  const modeKey = PING_MODES[mode];
  return isProxy(kind) ? `${label} · ${t(modeKey ?? "settings.pingDefault")}` : label;
}

function setSplitCollapsed(collapsed) {
  splitBlock.dataset.collapsed = String(collapsed);
  splitToggle.setAttribute("aria-expanded", String(!collapsed));
  localStorage.setItem(SPLIT_COLLAPSED_KEY, String(collapsed));
}

function splitSummaryText(mode, count) {
  if (mode === "off") return t("settings.off");
  const key = mode === "bypass" ? "settings.splitBypassShort" : "settings.splitOnlyShort";
  return `${t(key)} · ${count}`;
}

// Ready-made lists that would otherwise be typed by hand; the geo matchers read the data files installed next to the core.
const SPLIT_PRESETS = {
  ru: ["geosite:category-ru", "geoip:ru"],
  private: ["geoip:private"],
};

const PRESET_ENTRIES = new Set(
  Object.values(SPLIT_PRESETS).flat().map((entry) => entry.toLowerCase()),
);

function render(settings) {
  current = settings;
  proxyToggle.checked = settings.systemProxy;

  for (const radio of pingKinds) {
    radio.checked = radio.value === settings.pingKind;
  }
  pingMode.value = settings.pingMode;
  pingUrl.value = settings.pingUrl;
  pingProxy.hidden = !isProxy(settings.pingKind);
  pingSummary.textContent = pingSummaryText(settings.pingKind, settings.pingMode);

  const tun = settings.tunnelMode === "tun";
  tunToggle.checked = tun;
  showIpToggle.checked = settings.showAddress === true;
  developerToggle.checked = settings.developerMode === true;
  developerNote.hidden = settings.developerMode !== true;
  homeEndpoint.hidden = settings.developerMode !== true;

  const split = settings.split ?? { mode: "off", entries: [] };
  splitMode.value = split.mode ?? "off";
  const entries = (split.entries ?? []).join("\n");
  // Never rewrite the textarea under the cursor.
  if (document.activeElement !== splitEntries) splitEntries.value = entries;
  splitState.textContent = splitSummaryText(split.mode, split.entries?.length ?? 0);
  showSplitFields(split.mode ?? "off");
  syncPopupSelects();
}

// With the tunnel off the list would only make the section longer.
function showSplitFields(mode) {
  splitFields.hidden = mode === "off";
}

async function saveSplit() {
  const mode = splitMode.value;
  const entries = splitEntries.value
    .split("\n")
    .map((entry) => entry.trim())
    .filter(Boolean);
  try {
    const settings = await invoke("settings_set_split", { mode, entries });
    current = settings;
    splitState.textContent = splitSummaryText(mode, entries.length);
    appendLog(`split tunneling: ${mode}, ${entries.length} entries`);
    // Health marks were measured against the old rules.
    window.dispatchEvent(new CustomEvent("rumurule:split-changed"));
  } catch (error) {
    appendLog(`split error: ${error}`);
  }
}

async function refreshPrereqs() {
  try {
    const setup = await invoke("setup_state").catch(() => null);
    setupInstalled = setup?.installed === true && setup?.userMatches === true;
    const prereqs = await invoke("tun_prereqs");
    if (!prereqs.helper) {
      tunStatus.textContent = t("settings.helperMissing");
    } else if (!prereqs.polkit) {
      tunStatus.textContent = t("settings.polkitMissing");
    } else {
      tunStatus.textContent = t("settings.ready");
    }
    // Paths, the IP stack and errors are diagnostics: one hover away, not a permanent line under the switch.
    const parts = [];
    if (prereqs.helper) parts.push(`helper ${prereqs.helper}`);
    if (prereqs.xray) parts.push(`xray ${prereqs.xray}`);
    parts.push(prereqs.ipv6 ? "IPv4 + IPv6" : "IPv4 only");
    if (prereqs.error) parts.push(prereqs.error);
    tunInfo.title = parts.join(" · ");
    tunInfo.hidden = false;
    coreVersion.textContent = prereqs.xrayVersion
      ? `Xray ${prereqs.xrayVersion}`
      : t("settings.xrayNotFound");
  } catch (error) {
    tunStatus.textContent = t("settings.unavailable");
    tunInfo.title = String(error);
    tunInfo.hidden = false;
  }
}

async function savePing() {
  const kind = pingKinds.find((radio) => radio.checked)?.value ?? "tcp";
  try {
    const settings = await invoke("settings_set_ping", {
      kind,
      mode: pingMode.value,
      url: pingUrl.value,
    });
    render(settings);
    window.dispatchEvent(
      new CustomEvent("rumurule:ping-settings", { detail: settings }),
    );
    appendLog(`ping mode: ${kind}`);
  } catch (error) {
    render(current);
    appendLog(`settings error: ${error}`);
  }
}

let themeIndex = 0;
let themeAnim = null;

// Same sliding indicator as the language switch, with three segments.
function paintTheme(value, animate = false) {
  const index = Math.max(
    0,
    themeButtons.findIndex((button) => button.dataset.theme === value),
  );
  for (const button of themeButtons) {
    button.setAttribute("aria-checked", String(button.dataset.theme === value));
  }
  themeSwitch.dataset.selected = value;
  if (themePill) {
    const from = themeIndex * 100;
    const to = index * 100;
    themeAnim?.cancel();
    themePill.style.transform = `translateX(${to}%)`;
    if (animate && from !== to) {
      themeAnim = themePill.animate(
        [
          { transform: `translateX(${from}%) scaleX(1)` },
          {
            transform: `translateX(${(from + to) / 2}%) scaleX(1.06)`,
            offset: 0.45,
          },
          { transform: `translateX(${to}%) scaleX(1)` },
        ],
        { duration: 460, easing: "cubic-bezier(0.2, 0.8, 0.2, 1)" },
      );
    }
  }
  themeIndex = index;
}

export async function initSettings() {
  paintTheme(currentTheme());
  for (const button of themeButtons) {
    button.addEventListener("click", () => setTheme(button.dataset.theme));
    button.addEventListener("keydown", (event) => {
      const step = event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
      if (!step) return;
      event.preventDefault();
      const next =
        themeButtons[
          (themeButtons.indexOf(button) + step + themeButtons.length) %
            themeButtons.length
        ];
      next.focus();
      setTheme(next.dataset.theme);
    });
  }
  document.addEventListener("rumurule:theme", () => paintTheme(currentTheme(), true));
  initPopupSelect(splitMode);
  initPopupSelect(pingMode);
  openApps.addEventListener("click", openAppsPage);
  openAbout.addEventListener("click", openAboutPage);
  const localeSelect = document.querySelector("#locale-select");
  localeSelect.value = currentLocale();
  initPopupSelect(localeSelect);
  localeSelect.addEventListener("change", () => setLocale(localeSelect.value));

  // The switch repaints the marked markup; the values computed in this module follow here.
  document.addEventListener("rumurule:locale", () => {
    syncPopupSelects();
    if (current) render(current);
    refreshPrereqs();
  });

  try {
    render(await invoke("settings_get"));
  } catch (error) {
    appendLog(`settings error: ${error}`);
  }

  proxyToggle.addEventListener("change", async () => {
    try {
      render(await invoke("settings_set_system_proxy", { enabled: proxyToggle.checked }));
      appendLog(
        `system proxy ${proxyToggle.checked ? "enabled" : "disabled"}`,
      );
    } catch (error) {
      proxyToggle.checked = current?.systemProxy ?? true;
      appendLog(`settings error: ${error}`);
    }
  });

  tunToggle.addEventListener("change", async () => {
    const mode = tunToggle.checked ? "tun" : "proxy";
    try {
      render(await invoke("settings_set_tunnel_mode", { mode }));
      appendLog(`tunnel mode: ${mode}`);
      if (mode === "tun") {
        refreshPrereqs();
        // Turning TUN on is where the password starts to matter; offer the one-time setup here instead of leaving a button in the panel.
        if (!setupInstalled && !setupOffered) {
          setupOffered = true;
          openWelcome();
        }
      }
    } catch (error) {
      // The mode cannot change mid-session; put the switch back.
      render(current);
      appendLog(`settings error: ${error}`);
    }
  });

  developerToggle.addEventListener("change", async () => {
    try {
      const settings = await invoke("settings_set_developer", {
        enabled: developerToggle.checked,
      });
      render(settings);
      appendLog(`developer mode ${developerToggle.checked ? "on" : "off"}`);
    } catch (error) {
      developerToggle.checked = current?.developerMode === true;
      appendLog(`settings error: ${error}`);
    }
  });

  showIpToggle.addEventListener("change", async () => {
    try {
      const settings = await invoke("settings_set_show_address", {
        enabled: showIpToggle.checked,
      });
      render(settings);
      // The server list and the status tab repaint with the new privacy.
      window.dispatchEvent(
        new CustomEvent("rumurule:show-address", { detail: settings.showAddress }),
      );
      appendLog(`show addresses ${showIpToggle.checked ? "on" : "off"}`);
    } catch (error) {
      showIpToggle.checked = current?.showAddress === true;
      appendLog(`settings error: ${error}`);
    }
  });

  pingToggle.addEventListener("click", () => {
    setPingCollapsed(pingBlock.dataset.collapsed !== "true");
  });
  setPingCollapsed(localStorage.getItem(PING_COLLAPSED_KEY) === "true");

  splitToggle.addEventListener("click", () => {
    setSplitCollapsed(splitBlock.dataset.collapsed !== "true");
  });
  setSplitCollapsed(localStorage.getItem(SPLIT_COLLAPSED_KEY) === "true");

  splitMode.addEventListener("change", () => {
    showSplitFields(splitMode.value);
    saveSplit();
  });

  const applyPreset = async (preset) => {
    // A preset is a choice, not an addition: the previous preset's lines go away, hand-written ones stay.
    const kept = splitEntries.value
      .split("\n")
      .map((entry) => entry.trim())
      .filter((entry) => entry && !PRESET_ENTRIES.has(entry.toLowerCase()));
    splitEntries.value = [...kept, ...preset].join("\n");
    // A preset is only useful with a mode, so an untouched section switches to Bypass: the listed destinations skip the tunnel.
    if (splitMode.value === "off") splitMode.value = "bypass";
    showSplitFields(splitMode.value);
    await saveSplit();
  };
  presetRussia.addEventListener("click", () => applyPreset(SPLIT_PRESETS.ru));
  presetPrivate.addEventListener("click", () => applyPreset(SPLIT_PRESETS.private));
  splitEntries.addEventListener("change", saveSplit);

  refreshPrereqs();

  for (const radio of pingKinds) {
    radio.addEventListener("change", () => {
      if (!radio.checked) return;
      pingProxy.hidden = !isProxy(radio.value);
      savePing();
    });
  }
  pingMode.addEventListener("change", savePing);
  pingUrl.addEventListener("change", savePing);
}
