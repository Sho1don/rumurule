// M3 Expressive active indicator for the dock: one capsule that glides between sections on a spatial spring and follows the finger during a drag.

// Soft enough to show the travel at 60 and 30 FPS alike: a stiffer spring crossed the dock in a handful of frames, which reads as a jump, not a glide.
const SPRING_STIFFNESS = 300;
const SPRING_DAMPING = 0.82;
// How much speed stretches the capsule, in extra pixels per px/s, capped so it stays inside the dock.
const STRETCH_GAIN = 0.014;
const STRETCH_MAX = 22;
// A moving capsule also flattens a little, the way a soft shape squashes while it is pulled; it springs back when the motion stops.
const SQUASH_GAIN = 0.008;
const SQUASH_MAX = 7;
const SQUASH_FLOOR = 16;
// The leading end rounds off into a flatter side while it travels or presses against an end tab; 550 px/s reads as fully pressed.
const FLAT_SPEED = 550;
const FLAT_MIN = 3;
const DRAG_START = 4;
// A release only nudges the spring: at full finger speed the capsule flew past the chosen icon and had to come back, which read as "it goes further than my finger".
const RELEASE_GAIN = 0.35;
const RELEASE_SPEED_MAX = 900;

const clamp = (value, min, max) => Math.min(max, Math.max(min, value));

/** Drives the capsule inside `dock`; `onSelect` is called with the section under the finger when a drag is released, and the caller activates it while the spring picks the motion up from there. */
export function createDockPill({ dock, tabs, activeTab, onSelect }) {
  const pill = dock?.querySelector(".dock-pill");

  let center = null;
  let target = 0;
  let velocity = 0;
  let width = 56;
  let top = 0;
  let height = 28;
  let minCenter = 0;
  let maxCenter = 0;
  let frame = 0;
  let sampledAt = 0;
  let shapeTimer = 0;
  let drag = null;

  function reducedMotion() {
    return (
      document.documentElement.dataset.motion === "reduced" ||
      window.matchMedia("(prefers-reduced-motion: reduce)").matches
    );
  }

  /** Every icon box in dock coordinates, measured in one pass; a drag caches the result, so pointer moves never force a layout read. */
  function tabBoxes() {
    if (!dock) return null;
    const outer = dock.getBoundingClientRect();
    const boxes = [];
    for (const tab of tabs) {
      const icon = tab.querySelector(".tab-icon");
      if (!icon) continue;
      const box = icon.getBoundingClientRect();
      const left = box.left - outer.left;
      boxes.push({
        name: tab.dataset.tab,
        left,
        right: left + box.width,
        center: left + box.width / 2,
        top: box.top - outer.top,
        width: box.width,
        height: box.height,
      });
    }
    return boxes.length ? { left: outer.left, boxes } : null;
  }

  function paint(nextWidth, squash = 0, flatten = 0) {
    if (!pill) return;
    const nextHeight = Math.max(SQUASH_FLOOR, height - squash);
    const radius = nextHeight / 2;
    // A negative `flatten` presses the left end, a positive one the right end; the pressed side loses its round cap and reads as squashed against a wall.
    const flat = Math.max(FLAT_MIN, radius * (1 - 0.7 * Math.min(1, Math.abs(flatten))));
    const left = flatten < 0 ? flat : radius;
    const right = flatten > 0 ? flat : radius;
    pill.hidden = false;
    pill.style.width = `${nextWidth.toFixed(2)}px`;
    pill.style.height = `${nextHeight.toFixed(2)}px`;
    // Keep the flattened capsule on the same centre line as the icon.
    pill.style.top = `${(top + (height - nextHeight) / 2).toFixed(2)}px`;
    pill.style.borderTopLeftRadius = `${left.toFixed(2)}px`;
    pill.style.borderBottomLeftRadius = `${left.toFixed(2)}px`;
    pill.style.borderTopRightRadius = `${right.toFixed(2)}px`;
    pill.style.borderBottomRightRadius = `${right.toFixed(2)}px`;
    pill.style.transform = `translate3d(${(center - nextWidth / 2).toFixed(2)}px, 0, 0)`;
  }

  function step(now) {
    // Springs are integrated per frame, and a long gap while the window was hidden must not launch the capsule through the whole dock.
    const dt = Math.min(0.032, Math.max(0.001, (now - sampledAt) / 1000));
    sampledAt = now;

    const damping = 2 * SPRING_DAMPING * Math.sqrt(SPRING_STIFFNESS);
    const force = -SPRING_STIFFNESS * (center - target) - damping * velocity;
    velocity += force * dt;
    center += velocity * dt;

    if (Math.abs(center - target) < 0.4 && Math.abs(velocity) < 8) {
      center = target;
      frame = 0;
      paint(width, 0);
      return;
    }

    // The capsule stretches and flattens symmetrically around its moving centre, so it reads as one soft body carried by the spring.
    const speed = Math.abs(velocity);
    const stretch = Math.min(STRETCH_MAX, speed * STRETCH_GAIN);
    const nextWidth = width + stretch;
    // The shape follows the travel before the edge bounce, so the pressed end stays flat instead of flipping to the other side.
    const flatten = clamp(velocity / FLAT_SPEED, -1, 1);
    // The end tabs are the stops: a release that carries too much speed lands on Connect or Logs instead of flying past them, with a small bounce off the edge.
    const edge = clamp(center, minCenter, Math.max(minCenter, maxCenter));
    if (edge !== center) {
      center = edge;
      velocity = -velocity * 0.3;
    }
    paint(nextWidth, Math.min(SQUASH_MAX, speed * SQUASH_GAIN), flatten);
    frame = requestAnimationFrame(step);
  }

  /** Snap or glide the capsule to the selected destination. */
  function sync({ animate = true } = {}) {
    const geo = tabBoxes();
    if (!geo) return;
    // Connect and Logs hold the capsule in place, so it can never travel past the end tabs.
    minCenter = geo.boxes[0].center;
    maxCenter = geo.boxes[geo.boxes.length - 1].center;
    const box = geo.boxes.find((entry) => entry.name === activeTab());
    if (!box) return;
    width = box.width;
    height = box.height;
    top = box.top;

    if (center === null || !animate || reducedMotion()) {
      center = box.center;
      target = box.center;
      velocity = 0;
      if (frame) cancelAnimationFrame(frame);
      frame = 0;
      paint(width);
      return;
    }

    target = box.center;
    sampledAt = performance.now();
    if (!frame) frame = requestAnimationFrame(step);
  }

  /** The tab whose icon the finger is on, or the nearest one. */
  function tabAt(x, boxes = tabBoxes()?.boxes) {
    if (!boxes) return null;
    let best = null;
    for (const box of boxes) {
      if (x >= box.left && x <= box.right) return box.name;
      const distance = Math.abs(x - box.center);
      if (!best || distance < best.distance) best = { name: box.name, distance };
    }
    return best?.name ?? null;
  }

  function markNear(x, boxes) {
    const name = tabAt(x, boxes);
    for (const tab of tabs) {
      if (tab.dataset.tab === name) tab.dataset.near = "true";
      else delete tab.dataset.near;
    }
  }

  function clearNear() {
    for (const tab of tabs) delete tab.dataset.near;
    if (dock) delete dock.dataset.dragging;
  }

  function begin(event) {
    if (drag || !pill) return;
    if (event.pointerType === "mouse" && event.button !== 0) return;
    const geo = tabBoxes();
    if (!geo) return;
    drag = {
      id: event.pointerId,
      startX: event.clientX,
      lastX: event.clientX,
      lastAt: performance.now(),
      speed: 0,
      shape: 0,
      press: 0,
      moved: false,
      geo,
    };
  }

  function move(event) {
    if (!drag || event.pointerId !== drag.id || !dock) return;

    if (!drag.moved) {
      if (Math.abs(event.clientX - drag.startX) < DRAG_START) return;
      drag.moved = true;
      // The capsule leaves its spring path and follows the finger exactly.
      if (frame) cancelAnimationFrame(frame);
      frame = 0;
      dock.dataset.dragging = "true";
    }

    const raw = event.clientX - drag.geo.left;
    const x = clamp(raw, minCenter, Math.max(minCenter, maxCenter));
    const now = performance.now();
    const elapsed = Math.max(8, now - drag.lastAt);
    drag.speed = ((event.clientX - drag.lastX) / elapsed) * 1000;
    // Smooth the shape's speed so pointer jitter does not flicker the squash; the release still uses the raw speed.
    drag.shape = drag.shape * 0.7 + drag.speed * 0.3;
    drag.press = raw - x;
    drag.lastX = event.clientX;
    drag.lastAt = now;

    center = x;
    target = x;
    velocity = 0;
    markNear(x, drag.geo.boxes);
    // The capsule squashes while it is pulled, so a fast drag reads as a soft shape rather than a rigid pill.
    const speed = Math.abs(drag.shape);
    // Pushing past an end tab presses the capsule against it, so the end square off even under a slow finger.
    paint(
      width + Math.min(STRETCH_MAX, speed * STRETCH_GAIN),
      Math.min(SQUASH_MAX, speed * SQUASH_GAIN),
      clamp(drag.shape / FLAT_SPEED + (raw - x) / 10, -1, 1),
    );
    // A finger that stops moving leaves no more pointer events, so the shape relaxes on its own.
    clearTimeout(shapeTimer);
    shapeTimer = setTimeout(() => {
      if (!drag) return;
      drag.shape = 0;
      // A finger held against an end tab keeps that end flat even without movement.
      paint(width, 0, clamp(drag.press / 10, -1, 1));
    }, 90);
  }

  function end(event, cancelled = false) {
    if (!drag || event.pointerId !== drag.id) return;
    const gesture = drag;
    drag = null;
    clearTimeout(shapeTimer);
    clearNear();
    // A plain tap is not a drag, so the tab's own click stays in charge.
    if (!gesture.moved) return;
    if (cancelled) {
      sync();
      return;
    }

    // The finger may have moved past the last pointermove before lifting, so the release point itself decides the destination.
    const x = clamp(event.clientX - gesture.geo.left, minCenter, Math.max(minCenter, maxCenter));
    center = x;
    target = x;
    paint(width);

    // Carry a little of the finger's momentum into the spring so the capsule lands with the gesture instead of stopping dead.
    velocity = clamp(gesture.speed * RELEASE_GAIN, -RELEASE_SPEED_MAX, RELEASE_SPEED_MAX);
    onSelect(tabAt(x, gesture.geo.boxes) ?? activeTab());
  }

  return {
    sync,
    snap: () => sync({ animate: false }),
    begin,
    move,
    end,
  };
}
