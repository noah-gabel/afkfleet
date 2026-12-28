// What a part of a screen does when it comes, goes, or is put elsewhere, in each of the three styles.
// Every motion of the app but the growing of a sheet is one of these.
//
//   Travel    comes from where it was before (or from its control) and goes on to somewhere.
//   Settle    is set down from a little above, larger than it is, and gives a hint.
//   Dissolve  fades in where it stands. What must move only goes a short way; a longer one it fades
//             out here and in there.
//
// With less motion asked for, all three crossfade and nothing travels.
import { displace, drive, type Goals, handOver, isMoving, settle } from "./engine";
import { type Manner, mannerOf } from "./styles";

/** How far beside its place something comes from or goes to, in pixels. */
export interface Way {
  x: number;
  y: number;
}
/** What it is decides how deep it comes and how far it goes. */
export type What = "line" | "word" | "item" | "pip";

/** Per kind: how far it travels by itself, and the size it's set down from and picked up to. */
const SIZES: Record<What, { far: number; from: number; away: number }> = {
  line: { far: 14, from: 1.035, away: 0.96 },
  word: { far: 14, from: 1.12, away: 0.86 },
  item: { far: 18, from: 1.45, away: 0.6 },
  pip: { far: 8, from: 1.6, away: 0.4 },
};

/** `way`, but at most `most` pixels of it. */
export function capped({ x, y }: Way, most: number): Way {
  const far = Math.hypot(x, y);
  return far <= most ? { x, y } : { x: (x / far) * most, y: (y / far) * most };
}

/** An element that's gone from the app and still seen leaving. It takes no click and no focus. */
export function makeGhost(element: HTMLElement) {
  element.inert = true;
  element.dataset.ghost = "";
  element.setAttribute("aria-hidden", "true");
  element.style.pointerEvents = "none";
  // Nothing in it is found by a name, a key or an ID any more, and no choice of it counts beside another's
  // of the same name: the next one may already stand there.
  for (const part of [element, ...element.querySelectorAll("*")]) {
    for (const mark of ["id", "name", "data-name", "data-key"]) {
      part.removeAttribute(mark);
    }
  }
}

/** The ghosts around each parent, by what they were: one that comes back goes on from its ghost. */
const ghosts = new WeakMap<Element, Map<string, HTMLElement>>();

/** The box a part had in its parent, from the outer edge of the parent's border: that may change. */
export interface Place {
  left: number;
  top: number;
  width: number;
  height: number;
}
export const placeOf = (element: HTMLElement): Place => ({
  left: element.offsetLeft + (element.offsetParent?.clientLeft ?? 0),
  top: element.offsetTop + (element.offsetParent?.clientTop ?? 0),
  width: element.offsetWidth,
  height: element.offsetHeight,
});

/** The same in `into`, an ancestor that isn't its parent. */
function placeIn(element: HTMLElement, into: Element): Place {
  const place = placeOf(element);
  let around = element.offsetParent;
  while (around instanceof HTMLElement && around !== into) {
    const outer: Element | null = around.offsetParent;
    place.left += around.offsetLeft + (outer?.clientLeft ?? 0);
    place.top += around.offsetTop + (outer?.clientTop ?? 0);
    around = outer;
  }
  return place;
}

export interface Leaving {
  what?: What;
  /** Where it goes to, for a style in which it goes. */
  way?: Way;
  wait?: number;
}

interface Arriving extends Leaving {
  key?: string;
  into?: Element | null;
  /** It's never seen through on its way: where a paler look says something else, such as "not known". */
  solid?: boolean;
}

/** Puts `element` back into `parent` as a ghost over the `place` it had, and lets it go from there. */
export function leaveFrom(
  element: HTMLElement,
  parent: Element,
  key: string,
  place: Place,
  { what = "line", way, wait = 0 }: Leaving = {},
) {
  makeGhost(element);
  Object.assign(element.style, {
    position: "absolute",
    margin: "0",
    left: `${place.left - parent.clientLeft}px`,
    top: `${place.top - parent.clientTop}px`,
    width: `${place.width}px`,
    height: `${place.height}px`,
  });
  parent.append(element);
  if (what === "word" && parent instanceof HTMLElement) {
    // Words stand in the middle of their control, also of one that has another width by now.
    element.style.left = `${(parent.offsetWidth - place.width) / 2 - parent.clientLeft}px`;
  }
  const around = ghosts.get(parent) ?? new Map<string, HTMLElement>();
  ghosts.set(parent, around);
  around.get(key)?.remove();
  around.set(key, element);

  const manner = mannerOf(element);
  const { far, away } = SIZES[what];
  const later = manner.beat(wait);
  const gone: Goals = { opacity: { to: 0, spring: manner.spring("fade", 0.8), wait: later } };
  if (!manner.reduced && manner.id === "1") {
    const { x, y } = way ?? { x: 0, y: -far };
    gone.x = { to: x, spring: manner.spring("go", 0.8), wait: later };
    gone.y = { to: y, spring: manner.spring("go", 0.8), wait: later };
  } else if (!manner.reduced) {
    const to = manner.id === "2" ? away : 1 - (1 - away) * 0.3;
    gone.scaleX = { to, spring: manner.spring("go", 0.8), wait: later };
    gone.scaleY = gone.scaleX;
  }
  drive(element, gone, () => {
    element.remove();
    if (around.get(key) === element) {
      around.delete(key);
    }
  });
}

/**
 * Lets `element`, which React is about to take off the page, be seen leaving from the place it has. Called
 * while it's still there. `into` is what it's put into for that, if what's around it goes too. One that's
 * marked `data-moved` by then stands elsewhere already.
 */
export function leaveBehind(
  element: HTMLElement,
  { key = "", into, ...leaving }: Leaving & { key?: string; into?: Element | null } = {},
) {
  const parent = into ?? element.parentElement;
  const place = into == null ? placeOf(element) : placeIn(element, into);
  // After React's own work of this moment, before anything is painted.
  queueMicrotask(() => {
    // Still there: React only ran its effects again. Or everything around it is gone too.
    if (
      parent !== null &&
      !element.isConnected &&
      parent.isConnected &&
      element.dataset.moved === undefined
    ) {
      leaveFrom(element, parent, key, place, leaving);
    }
  });
}

/** The ghost called `key` in `parent`, which whoever asks replaces now. */
function takeGhost(parent: Element | null, key: string): HTMLElement | null {
  const ghost = parent === null ? undefined : ghosts.get(parent)?.get(key);
  if (parent === null || ghost === undefined) {
    return null;
  }
  ghosts.get(parent)?.delete(key);
  ghost.remove();
  return ghost;
}

const springsOf =
  (manner: Manner, far = 0) =>
  (channel: string) =>
    channel === "opacity" || channel === "blur"
      ? manner.spring("fade")
      : manner.spring("go", 1, far);

/**
 * Something new comes into its place. If the same one, by its `key`, is still leaving, it turns around
 * instead: it goes on from where its ghost is seen, with its speed.
 */
export function arrive(
  element: HTMLElement,
  { key = "", what = "line", way, wait = 0, into, solid = false }: Arriving = {},
) {
  const manner = mannerOf(element);
  const around = into ?? element.parentElement;
  const ghost = takeGhost(around, key);
  if (ghost !== null && around !== null) {
    const place = into == null ? placeOf(element) : placeIn(element, into);
    const left = Number.parseFloat(ghost.style.left) + around.clientLeft;
    const top = Number.parseFloat(ghost.style.top) + around.clientTop;
    handOver(ghost, element, left - place.left, top - place.top);
    settle(element, springsOf(manner));
    return;
  }
  const { far, from } = SIZES[what];
  const later = manner.beat(wait);
  const come: Goals = solid
    ? {}
    : { opacity: { from: 0, spring: manner.spring("fade"), wait: later } };
  if (!manner.reduced && manner.id === "1") {
    const { x, y } = way ?? { x: 0, y: far };
    const spring = manner.spring("go", 1, Math.hypot(x, y));
    come.x = { from: x, spring, wait: later };
    come.y = { from: y, spring, wait: later };
  } else if (!manner.reduced && manner.id === "2") {
    // What's seen from the first moment on needn't be as large to be noticed.
    const size = solid ? 1 + (from - 1) * 0.4 : from;
    come.scaleX = { from: size, spring: manner.spring("go"), wait: later };
    come.scaleY = come.scaleX;
    come.y = { from: -far * 0.4, spring: manner.spring("go"), wait: later };
  } else if (!manner.reduced) {
    come.scaleX = { from: 1 - (from - 1) * 0.25, spring: manner.spring("go"), wait: later };
    come.scaleY = come.scaleX;
    if (what === "item") {
      come.blur = { from: 3, spring: manner.spring("fade"), wait: later };
    }
  }
  drive(element, come);
}

/** The parts of a page come one after the other, the first few of them: each starts this much after. */
const IN_ORDER = 45;
const FIRST_FEW = 6;

/** `parts` arrive in their order, so one can follow what the page is made of. */
export function arriveInOrder(parts: Iterable<Element>, { what = "line", wait = 0 }: Leaving = {}) {
  let nth = 0;
  for (const part of parts) {
    if (part instanceof HTMLElement) {
      arrive(part, { what, wait: wait + Math.min(nth, FIRST_FEW) * IN_ORDER });
      nth += 1;
    }
  }
}

/** The key of what an element left behind where it stood before it dissolved to its new place. */
const AGAIN = "again";

/**
 * `element` stands elsewhere now and doesn't travel there: what it was fades out in the old place, `x`
 * and `y` beside the new one, and it fades in here.
 */
export function reappear(element: HTMLElement, { x, y }: Way) {
  const manner = mannerOf(element);
  const parent = element.parentElement;
  if (parent === null) {
    return;
  }
  const place = placeOf(element);
  const key = `${AGAIN} ${element.dataset.key ?? ""}`;
  // Sent back in the middle: what's still fading out over there is what fades in again.
  const ghost = takeGhost(parent, key);
  const copy = element.cloneNode(true) as HTMLElement;
  copy.style.opacity = "";
  handOver(element, copy);
  if (ghost !== null) {
    handOver(ghost, element);
  }
  leaveFrom(copy, parent, key, { ...place, left: place.left + x, top: place.top + y });
  if (ghost === null) {
    drive(element, { opacity: { from: 0, spring: manner.spring("fade") } });
  } else {
    settle(element, springsOf(manner));
  }
}

/** The layout put `element` elsewhere; before, it stood `x` and `y` beside. It's seen getting there. */
export function relocate(element: HTMLElement, { x, y }: Way, wait = 0) {
  const manner = mannerOf(element);
  // One place further, to make room for another, is no journey: that much moves in every style.
  const isFar =
    Math.abs(x) > Math.max(8, element.offsetWidth * 0.6) ||
    Math.abs(y) > element.offsetHeight * 1.6;
  if (manner.reduced || (manner.id === "3" && isFar)) {
    if (isFar) {
      reappear(element, { x, y });
    }
    return;
  }
  const was = isMoving(element);
  displace(element, { x, y });
  const goal = {
    spring: manner.spring("room", 1, Math.hypot(x, y)),
    wait: was ? 0 : manner.beat(wait),
  };
  drive(element, { x: goal, y: goal });
}

/** A place that something was put into, lit for a moment: the change where nothing travels. */
export function light(place: Element) {
  const manner = mannerOf(place);
  const glow = document.createElement("span");
  glow.setAttribute("aria-hidden", "true");
  glow.dataset.ghost = "";
  glow.className = "pointer-events-none absolute inset-0 rounded-md bg-fill";
  place.prepend(glow);
  drive(glow, { opacity: { from: 0.9, to: 0, spring: manner.spring("fade", 2) } }, () =>
    glow.remove(),
  );
}

/** Whether `element` is in sight. What isn't needn't move. */
export function inSight(element: HTMLElement): boolean {
  const { top, bottom } = element.getBoundingClientRect();
  return bottom > -200 && top < window.innerHeight + 200;
}
