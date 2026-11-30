// Xray log panel.

const logBox = document.querySelector("#log");
// Old lines are dropped once the buffer is full, so a long session cannot grow the text without bound.
const MAX_LINES = 500;

const lines = [];
let flushFrame = 0;

function flush() {
  flushFrame = 0;
  const atBottom = logBox.scrollTop + logBox.clientHeight >= logBox.scrollHeight - 24;
  logBox.textContent = `${lines.join("\n")}\n`;
  if (atBottom) logBox.scrollTop = logBox.scrollHeight;
}

/** Append a line and repaint once per frame, so a burst of Xray output does not re-lay out the panel line by line. */
export function appendLog(line) {
  lines.push(line);
  if (lines.length > MAX_LINES) lines.splice(0, lines.length - MAX_LINES);
  if (!flushFrame) flushFrame = requestAnimationFrame(flush);
}

// Show the newest lines when the log tab becomes visible.
document.addEventListener("viewchange", (event) => {
  if (event.detail === "logs") logBox.scrollTop = logBox.scrollHeight;
});
