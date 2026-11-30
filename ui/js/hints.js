// Hints behind the small "i" marks.
// The text lives in a `title` attribute, which only shows on mouse hover; on a phone a tap does nothing and, worse, a hint inside a switch label toggles the switch instead, so a tap now opens the same text in a small bubble.

const bubble = document.createElement("div");
bubble.className = "hint-bubble";
bubble.hidden = true;
document.body.append(bubble);

let anchor = null;

function hide() {
  if (anchor) {
    anchor.setAttribute("title", anchor.dataset.hint ?? "");
    delete anchor.dataset.hint;
    anchor = null;
  }
  bubble.hidden = true;
}

function show(hint) {
  const text = hint.getAttribute("title");
  if (!text) return;
  // The native tooltip would compete with the bubble for the same tap.
  hint.dataset.hint = text;
  hint.removeAttribute("title");

  bubble.textContent = text;
  bubble.hidden = false;

  const mark = hint.getBoundingClientRect();
  const size = bubble.getBoundingClientRect();
  const left = Math.min(
    Math.max(8, mark.left + mark.width / 2 - size.width / 2),
    window.innerWidth - size.width - 8,
  );
  const above = mark.top - size.height - 8;
  bubble.style.left = `${left}px`;
  bubble.style.top = `${above >= 8 ? above : mark.bottom + 8}px`;
  anchor = hint;
}

// Capture phase: the hint usually sits inside a label, and the default action would toggle the switch behind the hint.
document.addEventListener(
  "click",
  (event) => {
    const hint = event.target.closest?.(".hint");
    if (hint) {
      event.preventDefault();
      event.stopPropagation();
      const same = anchor === hint;
      hide();
      if (!same) show(hint);
      return;
    }
    if (!bubble.hidden) hide();
  },
  true,
);

window.addEventListener("keydown", (event) => {
  if (event.key === "Escape") hide();
});
window.addEventListener("resize", hide);
window.addEventListener("scroll", hide, true);
