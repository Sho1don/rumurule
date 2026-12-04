const logBox = document.querySelector("#log");
// Xray writes a line per request; 500 keeps the DOM small and the tail readable.
const MAX_LINES = 500;

const lines = [];
let flushFrame = 0;

function flush() {
  flushFrame = 0;
  const atBottom = logBox.scrollTop + logBox.clientHeight >= logBox.scrollHeight - 24;
  logBox.textContent = `${lines.join("\n")}\n`;
  if (atBottom) logBox.scrollTop = logBox.scrollHeight;
}

// One repaint per frame: a burst of lines would otherwise force a layout per line.
export function appendLog(line) {
  lines.push(line);
  if (lines.length > MAX_LINES) lines.splice(0, lines.length - MAX_LINES);
  if (!flushFrame) flushFrame = requestAnimationFrame(flush);
}

// Show the newest lines when the log tab becomes visible.
document.addEventListener("viewchange", (event) => {
  if (event.detail === "logs") logBox.scrollTop = logBox.scrollHeight;
});
