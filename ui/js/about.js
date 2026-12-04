// About screen: versions, device details and the source link.

import { invoke } from "./api.js";
import { t } from "./i18n.js";
import { openSubpage } from "./subpage.js";

const REPO = "https://github.com/Sho1don/rumurule";

function row(label, value) {
  const line = document.createElement("div");
  line.className = "about-row";
  const key = document.createElement("span");
  key.className = "about-label";
  key.textContent = label;
  const text = document.createElement("span");
  text.className = "about-value";
  text.textContent = value;
  line.append(key, text);
  return line;
}

function button(label, onClick) {
  const action = document.createElement("button");
  action.className = "tonal about-github";
  action.type = "button";
  action.textContent = label;
  action.addEventListener("click", onClick);
  return action;
}

export function openAboutPage() {
  const content = document.createElement("div");
  content.className = "subpage-content about-page";

  const head = document.createElement("div");
  head.className = "about-head";
  const icon = document.createElement("img");
  icon.className = "about-icon";
  icon.src = "icon.png";
  icon.alt = "";
  const names = document.createElement("div");
  names.className = "about-name-block";
  const name = document.createElement("span");
  name.className = "about-name";
  name.textContent = "RumuRule";
  const version = document.createElement("span");
  version.className = "about-version";
  names.append(name, version);
  head.append(icon, names);

  const list = document.createElement("div");
  list.className = "about-list";

  const hwidCard = document.createElement("div");
  hwidCard.className = "about-hwid";

  const hwidSwitch = document.createElement("label");
  hwidSwitch.className = "switch";
  const hwidMain = document.createElement("span");
  hwidMain.className = "item-main";
  const hwidTitle = document.createElement("span");
  hwidTitle.className = "item-title";
  hwidTitle.textContent = t("settings.hwid");
  const hwidHint = document.createElement("span");
  hwidHint.className = "hint";
  hwidHint.textContent = "i";
  hwidHint.title = t("settings.hwidHint");
  hwidTitle.append(hwidHint);
  hwidMain.append(hwidTitle);
  const hwidInput = document.createElement("input");
  hwidInput.type = "checkbox";
  hwidSwitch.append(hwidMain, hwidInput);

  const hwidRow = document.createElement("div");
  hwidRow.className = "hwid-row";
  const hwidCode = document.createElement("code");
  hwidCode.className = "hwid";
  const hwidReset = document.createElement("button");
  hwidReset.className = "text";
  hwidReset.type = "button";
  hwidReset.textContent = t("settings.reset");
  hwidRow.append(hwidCode, hwidReset);
  hwidCard.append(hwidSwitch, hwidRow);

  hwidInput.addEventListener("change", async () => {
    try {
      const settings = await invoke("settings_set_hwid", {
        enabled: hwidInput.checked,
      });
      hwidInput.checked = settings.hwidEnabled;
      hwidCode.textContent = settings.hwid;
      hwidCode.title = settings.hwid;
    } catch {
      hwidInput.checked = !hwidInput.checked;
    }
  });
  hwidReset.addEventListener("click", async () => {
    try {
      const settings = await invoke("settings_reset_hwid");
      hwidCode.textContent = settings.hwid;
      hwidCode.title = settings.hwid;
    } catch {
      // The old value stays visible when the reset fails.
    }
  });

  const github = button(t("about.github"), () => {
    invoke("open_url", { url: REPO }).catch(() => {});
  });

  const license = document.createElement("p");
  license.className = "muted about-license";
  license.textContent = t("about.license");

  content.append(head, list, hwidCard, github, license);
  openSubpage({ heading: t("about.title"), content });

  Promise.all([
    invoke("app_info").catch(() => null),
    invoke("settings_get").catch(() => null),
  ]).then(([info, settings]) => {
    version.textContent = info?.version ? `v${info.version}` : "";
    list.textContent = "";
    if (info?.model) list.append(row(t("about.device"), info.model));
    if (info?.system) list.append(row(t("about.system"), info.system));
    if (info?.kernel) list.append(row(t("about.kernel"), info.kernel));
    hwidInput.checked = settings?.hwidEnabled === true;
    hwidCode.textContent = settings?.hwid ?? "";
    hwidCode.title = hwidCode.textContent;
  });
}
