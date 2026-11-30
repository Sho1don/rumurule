// Material 3 wavy linear progress, built on the AndroidX LinearProgressIndicator tokens.
// The box is 4dp high with a 3dp wave amplitude, a 40dp wavelength for the determinate phases, 20dp for the indeterminate sweep, a 4dp gap before the track and a 4dp stop dot.
// Every phase draws the same sine path and only its amplitude and dash pattern move, so a phase change morphs the wave instead of swapping its shape.
// Strokes and dash markers keep the ends rounded, so the active part never looks chopped off.

const HEIGHT = 16;
const STROKE = 4;
const AMPLITUDE = 3;
const WAVELENGTH_DETERMINATE = 40;
const WAVELENGTH_INDETERMINATE = 20;
const GAP = 4;
const RAMP_START = 0.1;
const RAMP_END = 0.9;
const RAMP_MS = 500;
const PROGRESS_MS = 260;
const CYCLE_MS = 1800;
// Keep in sync with the wave-drift animation duration in components.css.
const SETTLE_MS = 420;

const clamp = (value, min, max) => Math.min(max, Math.max(min, value));
const smooth = (t) => t * t * (3 - 2 * t);

/** One full sine wave across the box, optionally running `extend` units past the right edge so a CSS drift can slide it without showing a seam. */
function wavePath(width, amplitude, wavelength, offset = 0, extend = 0) {
  const middle = HEIGHT / 2;
  const start = STROKE / 2;
  const end = Math.max(start, width - STROKE / 2 + extend);
  const turn = (Math.PI * 2) / Math.max(2, wavelength);
  const at = (x) => middle - amplitude * Math.sin((x - start - offset) * turn);
  const step = 2;
  let d = `M${start.toFixed(2)} ${at(start).toFixed(2)}`;
  for (let x = start + step; x < end; x += step) {
    d += ` L${x.toFixed(2)} ${at(x).toFixed(2)}`;
  }
  // Land exactly on the end so the far cap sits inside the box.
  return `${d} L${end.toFixed(2)} ${at(end).toFixed(2)}`;
}

/** Full amplitude between 10% and 90%, fading out towards both ends. */
function amplitudeAt(progress) {
  if (progress <= RAMP_START) return clamp(progress / RAMP_START, 0, 1);
  if (progress >= RAMP_END) return clamp((1 - progress) / (1 - RAMP_END), 0, 1);
  return 1;
}

/** Drives one indicator; `set` receives a phase ("connecting", "determinate", "connected", "idle") and, for the determinate phase, a 0..1 value. */
export function createWave(root) {
  const svg = root.querySelector(".wave-path");
  const path = svg.querySelector("path");
  const track = root.querySelector(".wave-track");
  const reduced = window.matchMedia("(prefers-reduced-motion: reduce)");

  let width = 0;
  let phase = "idle";
  let progress = 0;
  let progressFrom = 0;
  let progressTo = 0;
  let progressStart = 0;
  let amplitude = 0;
  let amplitudeFrom = 0;
  let amplitudeTo = 0;
  let amplitudeStart = 0;
  let frame = 0;
  let startedAt = performance.now();
  // A live session starts from whatever shape the connect animation reached.
  let settleStart = 0;
  let settleAmplitudeFrom = 0;
  let settleProgressFrom = 0;
  // The determinate wavelength eases in from the indeterminate one.
  let wavelengthMorphAt = 0;
  // A live session hands the drift to CSS once the settle has finished.
  let live = false;

  function paint(now) {
    if (!width) return;

    if (phase === "connected") {
      if (live) return;

      // Settle in place: the dash keeps growing from the reported progress and the frozen amplitude rises back to full before the CSS drift takes over.
      const settle = clamp((now - settleStart) / (reduced.matches ? 1 : SETTLE_MS), 0, 1);
      const eased = 1 - (1 - settle) ** 3;
      const growing = settleAmplitudeFrom + (AMPLITUDE - settleAmplitudeFrom) * eased;
      const dash = settleProgressFrom + (1 - settleProgressFrom) * eased;
      path.setAttribute("d", wavePath(width, growing, WAVELENGTH_DETERMINATE));
      path.style.strokeDasharray = `${dash} 2`;
      path.style.strokeDashoffset = "0";
      path.style.opacity = "1";
      track.style.opacity = "0";

      if (settle >= 1) {
        // One period past the box and a transform animation: no more scripting per frame.
        live = true;
        path.setAttribute("d", wavePath(width, AMPLITUDE, WAVELENGTH_DETERMINATE, 0, WAVELENGTH_DETERMINATE));
        path.style.strokeDasharray = "";
        path.style.strokeDashoffset = "";
        root.dataset.live = "true";
      }
      return;
    }

    const wavelength =
      phase === "connecting" ? WAVELENGTH_INDETERMINATE : wavelengthAt(now);
    path.setAttribute("d", wavePath(width, amplitude, wavelength));

    if (phase === "connecting") {
      // A segment enters from the left, stretches while it crosses and shrinks as it leaves; both ends extend past the path, so no part of the loop snaps back into view.
      const cycle = reduced.matches ? 2400 : CYCLE_MS;
      const turn = ((now - startedAt) % cycle) / cycle;
      const head = smooth(clamp(turn, 0, 1)) * 1.6;
      const tail = smooth(clamp((turn - 0.3) / 0.7, 0, 1)) * 1.6;
      path.style.strokeDasharray = `${Math.max(0, head - tail)} 2`;
      path.style.strokeDashoffset = String(-tail);
      path.style.opacity = "1";
      track.style.left = "0px";
      track.style.opacity = "1";
    } else {
      path.style.strokeDasharray = `${progress} 2`;
      path.style.strokeDashoffset = "0";
      path.style.opacity = progress > 0.002 ? "1" : "0";

      if (progress >= 0.998) {
        track.style.opacity = "0";
      } else {
        track.style.opacity = "1";
        const left = progress <= 0.002 ? 0 : STROKE + GAP + progress * (width - STROKE);
        track.style.left = `${Math.min(width, left)}px`;
      }
    }
  }

  /** Determinate wavelength, easing in from the indeterminate one. */
  function wavelengthAt(now) {
    if (!wavelengthMorphAt) return WAVELENGTH_DETERMINATE;
    const t = clamp((now - wavelengthMorphAt) / (reduced.matches ? 1 : PROGRESS_MS), 0, 1);
    const back = 1 - smooth(t);
    return WAVELENGTH_DETERMINATE - (WAVELENGTH_DETERMINATE - WAVELENGTH_INDETERMINATE) * back;
  }

  function tick(now) {
    let active = false;

    if (phase === "connecting") {
      paint(now);
      active = true;
    } else {
      if (progress !== progressTo) {
        const t = clamp((now - progressStart) / (reduced.matches ? 1 : PROGRESS_MS), 0, 1);
        progress = progressFrom + (progressTo - progressFrom) * smooth(t);
        if (t >= 1) progress = progressTo;
        active = progress !== progressTo;
      }
      if (amplitude !== amplitudeTo) {
        const t = clamp((now - amplitudeStart) / (reduced.matches ? 1 : RAMP_MS), 0, 1);
        // Ramp up with emphasized, down with emphasized-accelerate.
        const eased = amplitudeTo >= amplitudeFrom ? 1 - (1 - t) ** 3 : t * t;
        amplitude = amplitudeFrom + (amplitudeTo - amplitudeFrom) * eased;
        if (t >= 1) amplitude = amplitudeTo;
        active = active || amplitude !== amplitudeTo;
      }
      paint(now);
      // Only the settle needs frames; the drift itself is a CSS animation.
      if (phase === "connected" && !live) active = true;
      // Keep stepping while the determinate wavelength is still easing.
      if (
        phase === "determinate" &&
        wavelengthMorphAt &&
        now - wavelengthMorphAt < (reduced.matches ? 1 : PROGRESS_MS)
      ) {
        active = true;
      }
    }

    frame = active ? requestAnimationFrame(tick) : 0;
  }

  function wake() {
    if (!frame) {
      frame = requestAnimationFrame(tick);
    }
  }

  function measure() {
    const next = Math.round(root.getBoundingClientRect().width);
    if (!next || next === width) return;
    width = next;
    svg.setAttribute("viewBox", `0 0 ${width} ${HEIGHT}`);
    if (live) path.setAttribute("d", wavePath(width, AMPLITUDE, WAVELENGTH_DETERMINATE, 0, WAVELENGTH_DETERMINATE));
    else paint(performance.now());
  }

  function tweenProgress(value) {
    progressFrom = progress;
    progressTo = value;
    progressStart = performance.now();
    wake();
  }

  function tweenAmplitude(value) {
    amplitudeFrom = amplitude;
    amplitudeTo = value;
    amplitudeStart = performance.now();
    wake();
  }

  function set(nextPhase, value = 0) {
    const previous = phase;
    const changed = nextPhase !== phase;
    phase = nextPhase;

    if (changed) {
      root.dataset.phase = phase;
      root.hidden = phase === "idle";
      if (phase !== "connected" && live) {
        // Leave the CSS drift behind and let the next phase own the path again.
        live = false;
        delete root.dataset.live;
      }
      if (phase === "connected") {
        // Freeze progress and amplitude where the connect animation left them; the settle continues from exactly that shape.
        const now = performance.now();
        startedAt = now;
        settleStart = now;
        settleAmplitudeFrom = amplitude;
        settleProgressFrom = progress;
        progressFrom = progressTo = progress;
        amplitudeFrom = amplitudeTo = amplitude;
      }
      if (phase === "connecting") {
        startedAt = performance.now();
        wavelengthMorphAt = 0;
        progress = 0;
        progressFrom = 0;
        progressTo = 0;
        amplitude = AMPLITUDE;
        amplitudeFrom = AMPLITUDE;
        amplitudeTo = AMPLITUDE;
      }
      if (phase === "determinate" && previous === "connecting") {
        wavelengthMorphAt = performance.now();
      }
      if (phase === "idle") {
        progress = 0;
        progressFrom = 0;
        progressTo = 0;
        amplitude = 0;
        amplitudeFrom = 0;
        amplitudeTo = 0;
        wavelengthMorphAt = 0;
        root.removeAttribute("aria-valuenow");
      }
    }

    if (phase === "determinate") {
      const target = clamp(value, 0, 1);
      tweenProgress(target);
      tweenAmplitude(AMPLITUDE * amplitudeAt(target));
      root.removeAttribute("aria-hidden");
      root.setAttribute("aria-valuenow", String(Math.round(target * 100)));
    } else if (phase === "connected") {
      // The session is live: the wave is decoration now, not progress.
      root.removeAttribute("aria-valuenow");
      root.setAttribute("aria-hidden", "true");
    } else {
      root.removeAttribute("aria-valuenow");
      root.removeAttribute("aria-hidden");
    }

    measure();
    // Paint now so the new phase never shows one frame of the old path.
    paint(performance.now());
    wake();
  }

  new ResizeObserver(measure).observe(root);
  measure();

  return { set };
}
