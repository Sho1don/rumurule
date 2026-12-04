// A full-height page that slides over the app, with its own header and a back button; Settings rows open one of these instead of leaving the app.

const root = document.querySelector("#subpage");
const scrim = document.querySelector("#subpage-scrim");
const title = document.querySelector("#subpage-title");
const body = document.querySelector("#subpage-body");
const back = document.querySelector("#subpage-back");

const CLOSE_MS = 340;
let closeTimer = 0;
let dismissed = null;
let historyOpen = false;

export function isSubpageOpen() {
  return root ? !root.hidden && root.classList.contains("open") : false;
}

/** Show `content` under `heading`; a second call swaps the page in place. */
export function openSubpage({ heading, content, onClose = null }) {
  if (!root) return;
  window.clearTimeout(closeTimer);
  dismissed = onClose;
  title.textContent = heading;
  body.textContent = "";
  body.append(content);

  // Android back closes the page instead of leaving the app.
  if (!isSubpageOpen() && !historyOpen) {
    history.pushState({ subpage: true }, "");
    historyOpen = true;
  }

  scrim.hidden = false;
  root.hidden = false;
  root.setAttribute("aria-hidden", "false");
  // Force a frame at the off-screen position so the slide has a start point.
  void root.offsetWidth;
  void scrim.offsetWidth;
  root.classList.add("open");
  scrim.classList.add("open");
}

export function closeSubpage() {
  if (!root || root.hidden || !root.classList.contains("open")) return;
  root.classList.remove("open");
  if (historyOpen) {
    historyOpen = false;
    history.back();
  }
  scrim.classList.remove("open");
  root.setAttribute("aria-hidden", "true");
  closeTimer = window.setTimeout(() => {
    root.hidden = true;
    scrim.hidden = true;
    body.textContent = "";
    const callback = dismissed;
    dismissed = null;
    if (callback) callback();
  }, CLOSE_MS);
}

if (root) {
  back.addEventListener("click", closeSubpage);
  window.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && isSubpageOpen()) closeSubpage();
  });
  window.addEventListener("popstate", () => {
    historyOpen = false;
    if (isSubpageOpen()) closeSubpage();
  });
}
