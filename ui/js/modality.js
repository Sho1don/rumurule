// Android WebView marks a tapped button as :focus-visible, so the ring would stick to the dock tab; CSS shows it only on body.keyboard.

let keyboard = false;

function useKeyboard() {
  if (keyboard) return;
  keyboard = true;
  document.body.classList.add("keyboard");
}

function usePointer() {
  if (!keyboard) return;
  keyboard = false;
  document.body.classList.remove("keyboard");
}

window.addEventListener("keydown", useKeyboard, true);
window.addEventListener("pointerdown", usePointer, true);
window.addEventListener("touchstart", usePointer, { capture: true, passive: true });
