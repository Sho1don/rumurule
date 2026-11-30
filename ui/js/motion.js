// Drop decorative motion only when the compositor really crawls.
// WebKitGTK runs at 30 FPS in the power-saver profile on some desktops; a short glide still reads fine there, so the cut sits below ~20 FPS where animations turn into a slide show.

const root = document.documentElement;
const SAMPLE_FRAMES = 30;
const SLOW_FRAME_MS = 48;

function measure() {
  return new Promise((resolve) => {
    const deltas = [];
    let last = performance.now();

    const frame = (now) => {
      deltas.push(now - last);
      last = now;
      if (deltas.length < SAMPLE_FRAMES) {
        requestAnimationFrame(frame);
        return;
      }
      const sorted = [...deltas].sort((a, b) => a - b);
      resolve(sorted[Math.floor(sorted.length / 2)]);
    };

    requestAnimationFrame(frame);
  });
}

async function update() {
  if (document.hidden) return;
  const median = await measure();
  root.dataset.motion = median > SLOW_FRAME_MS ? "reduced" : "full";
}

/** Measure after startup and whenever the window comes back, plus periodically. */
export function initMotion() {
  setTimeout(update, 1200);
  setInterval(update, 10000);
  window.addEventListener("focus", update);
  document.addEventListener("visibilitychange", update);
}
