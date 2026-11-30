// Material 3 Expressive loading indicator.
// One solid shape turns while it morphs through a short sequence of rounded forms; the forms are radial profiles sampled on a circle and interpolated by radius, so the motion is self-contained and needs no shape library.
// Timing follows the M3 loading indicator: one morph every 650ms, a quarter turn per morph, and a slow full turn underneath.

const MORPH_INTERVAL = 650; // one shape per interval
const FULL_TURN = 4666; // continuous background rotation
const QUARTER_TURN = 90; // extra turn added by each morph
// Default M3 sizes: a 38dp indicator inside a 48dp container.
const SHAPE_SCALE = 38 / 48;
const SPRING_DAMPING = 0.6;
const SPRING_STIFFNESS = 200;
const SAMPLES = 96;

/** Sample a radial profile, normalized to the unit circle. */
function radial(profile) {
  const values = [];
  for (let i = 0; i < SAMPLES; i += 1) {
    const angle = (i / SAMPLES) * Math.PI * 2;
    values.push(Math.max(0.08, profile(angle)));
  }
  const max = Math.max(...values);
  return values.map((value) => value / max);
}

/** Distance to the edge of a regular polygon, blended towards a circle. */
function polygon(sides, round) {
  const step = (Math.PI * 2) / sides;
  return (angle) => {
    const local = (((angle % step) + step) % step) - step / 2;
    const edge = Math.cos(step / 2) / Math.cos(local);
    return edge * (1 - round) + round;
  };
}

/** Distance to an ellipse whose horizontal radius is one. */
function ellipse(squash) {
  return (angle) => 1 / Math.hypot(Math.cos(angle), Math.sin(angle) / squash);
}

const SHAPES = [
  radial((angle) => 1 + 0.24 * Math.cos(12 * angle)), // sunny
  radial((angle) => 1 + 0.1 * Math.cos(9 * angle)), // cookie
  radial(polygon(5, 0.16)), // pentagon
  radial(ellipse(0.58)), // pill
  radial((angle) => 1 + 0.22 * Math.cos(8 * angle)), // sunny
  radial((angle) => 1 + 0.14 * Math.cos(4 * angle)), // cookie
  radial(ellipse(0.76)), // oval
];

// One buffer is enough: the path is painted straight after the blend.
const frameValues = new Array(SAMPLES);

/** Interpolate two radial profiles; the spring may overshoot a little. */
function blend(from, to, progress) {
  for (let i = 0; i < SAMPLES; i += 1) {
    frameValues[i] = Math.max(0.06, from[i] + (to[i] - from[i]) * progress);
  }
  return frameValues;
}

function paintShape(path, values) {
  let d = "";
  for (let i = 0; i < SAMPLES; i += 1) {
    const angle = (i / SAMPLES) * Math.PI * 2 - Math.PI / 2;
    const radius = values[i] * 0.5;
    const x = 0.5 + Math.cos(angle) * radius;
    const y = 0.5 + Math.sin(angle) * radius;
    d += `${i === 0 ? "M" : "L"}${x.toFixed(4)} ${y.toFixed(4)}`;
  }
  path.setAttribute("d", `${d}Z`);
}

/** Compose's spring(dampingRatio = 0.6, stiffness = 200) as 0 → 1. */
function spring(ms) {
  const omega = Math.sqrt(SPRING_STIFFNESS);
  const damped = omega * Math.sqrt(1 - SPRING_DAMPING * SPRING_DAMPING);
  const t = ms / 1000;
  const decay = Math.exp(-SPRING_DAMPING * omega * t);
  const wave =
    Math.cos(damped * t) + ((SPRING_DAMPING * omega) / damped) * Math.sin(damped * t);
  return 1 - decay * wave;
}

/** Paints the indicator into one SVG: `rotor` is the group that turns, `active` the path that receives each morphed shape, and the box comes from the viewBox so the same code serves the 48px overlay and the small splash. */
export function createIndicator(rotor, active) {
  const box = rotor.ownerSVGElement?.viewBox.baseVal.width || 48;
  const reduced = window.matchMedia("(prefers-reduced-motion: reduce)");
  let frame = 0;
  let startedAt = 0;
  let running = false;

  const place = (turn) => {
    rotor.setAttribute(
      "transform",
      `translate(${box / 2} ${box / 2}) rotate(${turn}) ` +
        `scale(${box * SHAPE_SCALE}) translate(-0.5 -0.5)`,
    );
  };

  function paint(now) {
    if (!running) return;
    // A frame timestamp can predate the call that started the animation; clamping keeps the shape index valid on the first frame.
    const elapsed = Math.max(0, now - startedAt);
    const index = Math.floor(elapsed / MORPH_INTERVAL) % SHAPES.length;
    const progress = spring(elapsed % MORPH_INTERVAL);
    const turn = QUARTER_TURN * (index + 1) + QUARTER_TURN * progress;
    const global = (elapsed / FULL_TURN) * 360;

    paintShape(active, blend(SHAPES[index], SHAPES[(index + 1) % SHAPES.length], progress));
    place(turn + global);
    frame = requestAnimationFrame(paint);
  }

  function start() {
    if (running) return;
    if (reduced.matches) {
      paintShape(active, SHAPES[0]);
      place(QUARTER_TURN);
      return;
    }
    running = true;
    startedAt = performance.now();
    cancelAnimationFrame(frame);
    frame = requestAnimationFrame(paint);
  }

  function stop() {
    running = false;
    cancelAnimationFrame(frame);
    frame = 0;
  }

  return { start, stop };
}

let overlay = null;

/** The health check overlay's indicator, built on first use. */
function overlayIndicator() {
  overlay ??= createIndicator(
    document.querySelector("#check-overlay .indicator-rotor"),
    document.querySelector("#check-overlay .indicator-shape"),
  );
  return overlay;
}

export function startCheckIndicator() {
  overlayIndicator().start();
}

export function stopCheckIndicator() {
  overlayIndicator().stop();
}
