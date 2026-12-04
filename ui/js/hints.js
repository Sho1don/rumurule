// `title` is dead on touch: Android never shows it, and a tap would toggle the switch the hint sits inside.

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
  // Drop the title, or it pops up over the bubble on desktop hover.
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

// Capture: the label default action toggles the switch before the click reaches us.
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
