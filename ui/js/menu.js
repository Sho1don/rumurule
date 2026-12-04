// Floating menu and the rename dialog.

const menuRoot = document.querySelector("#menu");
const modal = document.querySelector("#modal");
const modalForm = document.querySelector("#modal-form");
const modalTitle = document.querySelector("#modal-title");
const modalInput = document.querySelector("#modal-input");
const modalCancel = document.querySelector("#modal-cancel");

let fine = false;
let menuOnClose = null;

const CHECK = `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor"
  stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round">
  <path d="M4.5 12.5 9.5 17.5 19.5 6.5"></path>
</svg>`;

export function closeMenu() {
  const onClose = menuOnClose;
  menuOnClose = null;
  menuRoot.hidden = true;
  menuRoot.textContent = "";
  menuRoot.className = "menu";
  menuRoot.setAttribute("role", "menu");
  menuRoot.style.minWidth = "";
  if (onClose) onClose();
}

function placeMenu(anchor) {
  const rect = anchor.getBoundingClientRect();
  const width = menuRoot.offsetWidth;
  const height = menuRoot.offsetHeight;
  const left = Math.max(8, Math.min(rect.right - width, window.innerWidth - width - 8));
  let top = rect.bottom + 4;
  if (top + height > window.innerHeight - 8) {
    top = Math.max(8, rect.top - height - 4);
  }
  menuRoot.style.left = `${left}px`;
  menuRoot.style.top = `${top}px`;
}

// `checked` turns the menu into the picker behind the M3 popup fields.
export function openMenu(anchor, items, onPick, { onClose = null, choices = false } = {}) {
  const isChoice = choices || items.some((item) => "checked" in item);
  menuRoot.textContent = "";
  menuRoot.className = isChoice ? "menu menu-choices" : "menu";
  menuRoot.setAttribute("role", isChoice ? "listbox" : "menu");
  menuOnClose = onClose;

  for (const item of items) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = item.danger ? "menu-item danger" : "menu-item";
    if (isChoice) {
      button.setAttribute("role", "option");
      button.setAttribute("aria-selected", String(item.checked === true));
    } else {
      button.setAttribute("role", "menuitem");
    }
    button.append(Object.assign(document.createElement("span"), { textContent: item.label }));
    if (isChoice) {
      const mark = document.createElement("span");
      mark.className = "menu-check";
      if (item.checked) mark.innerHTML = CHECK;
      button.append(mark);
    }
    button.addEventListener("click", () => {
      closeMenu();
      onPick(item.action);
    });
    menuRoot.append(button);
  }

  if (isChoice) {
    // The popup lines up with its field instead of shrinking to its longest option.
    menuRoot.style.minWidth = `${anchor.getBoundingClientRect().width}px`;
  }
  menuRoot.hidden = false;
  placeMenu(anchor);
}

// Trimmed text, or null on cancel.
export function askName({ title, label, value }) {
  modalTitle.textContent = title;
  document.querySelector("#modal-label").textContent = label;
  modalInput.value = value;
  modal.hidden = false;
  modalInput.focus();
  modalInput.select();

  return new Promise((resolve) => {
    fine = (name) => {
      modal.hidden = true;
      fine = false;
      resolve(name);
    };
  });
}

function cancel() {
  if (fine) fine(null);
}

modalForm.addEventListener("submit", (event) => {
  event.preventDefault();
  const name = modalInput.value.trim();
  if (!name) return;
  if (fine) fine(name);
});

modalCancel.addEventListener("click", cancel);

modal.addEventListener("click", (event) => {
  if (event.target === modal) cancel();
});

window.addEventListener(
  "pointerdown",
  (event) => {
    if (!menuRoot.hidden && !menuRoot.contains(event.target)) {
      // A popup field toggles its own list; closing here would reopen it on click.
      if (event.target.closest?.(".popup-trigger")) return;
      closeMenu();
    }
  },
  true,
);

window.addEventListener("keydown", (event) => {
  if (event.key !== "Escape") return;
  closeMenu();
  cancel();
});

window.addEventListener("resize", closeMenu);
window.addEventListener("blur", closeMenu);
