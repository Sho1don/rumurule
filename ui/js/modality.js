// Which input the user last reached the page with.
// WebView marks a button focused by a tap as `:focus-visible`, so the keyboard ring would stay around a dock tab after every tap; the ring is useful only while someone navigates with a keyboard, so the page records the modality and the stylesheet drops the ring for pointer input.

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
