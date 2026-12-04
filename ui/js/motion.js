// WebKitGTK drops to 30 FPS in power saver and still reads fine; 48 ms (~21 FPS) is where the dock spring becomes a slide show.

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

export function initMotion() {
  setTimeout(update, 1200);
  setInterval(update, 10000);
  window.addEventListener("focus", update);
  document.addEventListener("visibilitychange", update);
}
