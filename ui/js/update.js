// Update check: one GitHub lookup per launch, one dialog per version.

import { invoke } from "./api.js";
import { t } from "./i18n.js";
import { appendLog } from "./log.js";

const SEEN_KEY = "rumurule.updateSeen";

function close(root) {
  root.remove();
}

function showDialog(info) {
  const root = document.createElement("div");
  root.className = "modal";

  const box = document.createElement("div");
  box.className = "dialog";
  box.setAttribute("role", "dialog");
  box.setAttribute("aria-modal", "true");
  box.setAttribute("aria-labelledby", "update-title");

  const title = document.createElement("h2");
  title.id = "update-title";
  title.textContent = t("update.title");

  const text = document.createElement("p");
  text.textContent = t("update.text", { version: info.version });

  const actions = document.createElement("div");
  actions.className = "dialog-actions";

  const later = document.createElement("button");
  later.className = "text";
  later.type = "button";
  later.textContent = t("update.later");

  const download = document.createElement("button");
  download.className = "tonal";
  download.type = "button";
  download.textContent = t("update.download");

  const remember = () => localStorage.setItem(SEEN_KEY, info.version);
  later.addEventListener("click", () => {
    remember();
    close(root);
  });
  download.addEventListener("click", () => {
    remember();
    invoke("open_url", { url: info.apkUrl || info.url }).catch((error) =>
      appendLog(`update: ${error}`),
    );
    close(root);
  });

  actions.append(later, download);
  box.append(title, text, actions);
  root.append(box);
  document.body.append(root);
}

export async function checkForUpdate() {
  let info = null;
  try {
    info = await invoke("update_check");
  } catch (error) {
    appendLog(`update check: ${error}`);
    return;
  }
  if (!info?.version) return;
  // One dialog per version: "Later" still means later, not every launch.
  if (localStorage.getItem(SEEN_KEY) === info.version) return;
  showDialog(info);
}
