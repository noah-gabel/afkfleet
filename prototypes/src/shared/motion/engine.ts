// What moves everything: one loop over the browser's frames that sets the transform, the opacity and,
// where a style needs it, the blur of what's under way, and nothing that needs a new layout. A motion
// has no beginning of its own: told of another end, an element goes on from where it is and as fast as
// it goes, so a second click turns it around without a jump and nothing waits for anything.
import { type Moment, SETTLED, type Spring, springAt } from "./spring";

export type Channel = "x" | "y" | "scaleX" | "scaleY" | "opacity" | "blur";

/** How each is at rest, and how close to its end one no longer sees it move. */
const REST: Record<Channel, { value: number; near: number }> = {
  x: { value: 0, near: 0.2 },
  y: { value: 0, near: 0.2 },
  scaleX: { value: 1, near: 0.0008 },
  scaleY: { value: 1, near: 0.0008 },
  opacity: { value: 1, near: 0.004 },
  blur: { value: 0, near: 0.05 },
};

export interface Goal {
  spring: Spring;
  /** Its end; at rest if it's left out. */
  to?: number;
  /** Where it starts, if it isn't under way already. */
  from?: number;
  /** A push: added to the speed it has, per millisecond. */
  push?: number;
  /** How long it stays as it is first, if it isn't under way already. */
  wait?: number;
  /** With this a wait holds for one that's under way too: it goes on as it was until then. */
  late?: boolean;
}
export type Goals = Partial<Record<Channel, Goal>>;

/** One channel's way to its end. */
interface Run {
  from: Moment;
  to: number;
  begin: number;
  spring: Spring;
  near: number;
  /** Where it goes after that, from a moment on. */
  next: { goal: Goal; begin: number } | null;
}

interface Body {
  runs: Map<string, Run>;
  /** What it has where nothing runs, if that isn't rest: held by a hand, or gone and not yet off. */
  held: Map<string, Moment>;
  write: (body: Body, now: number) => void;
  isThere: () => boolean;
  /** What to do once all of it is at rest, or gone from the page. */
  after: (() => void) | null;
  /** What's inside a stretched thing and isn't stretched with it. */
  inner: { element: HTMLElement; fit: "cover" | "own" } | null;
  /** For the scripts that measure: when it left its last rest. */
  since: number;
  name: string;
}

const bodies = new WeakMap<object, Body>();
const moving = new Map<object, Body>();
let frame = 0;

const restOf = (channel: string) => REST[channel as Channel]?.value ?? 0;

function at(body: Body, channel: string, now: number): Moment {
  const run = body.runs.get(channel);
  if (run === undefined) {
    return body.held.get(channel) ?? { value: restOf(channel), speed: 0 };
  }
  const time = now - run.begin;
  if (time <= 0) {
    return run.from;
  }
  const { value, speed } = springAt(time, run.from.value - run.to, run.from.speed, run.spring);
  return { value: run.to + value, speed };
}

const round = (value: number, digits: number) => Number(value.toFixed(digits));

function writeElement(element: HTMLElement) {
  return (body: Body, now: number) => {
    const has = (channel: Channel) => body.runs.has(channel) || body.held.has(channel);
    const value = (channel: Channel) => at(body, channel, now).value;
    if (has("x") || has("y") || has("scaleX") || has("scaleY")) {
      const [wide, high] = [Math.max(0.001, value("scaleX")), Math.max(0.001, value("scaleY"))];
      const scale = wide === 1 && high === 1 ? "" : ` scale(${round(wide, 5)}, ${round(high, 5)})`;
      element.style.transform = `translate(${round(value("x"), 2)}px, ${round(value("y"), 2)}px)${scale}`;
      if (body.inner !== null) {
        const size = body.inner.fit === "cover" ? Math.max(wide, high) : 1;
        body.inner.element.style.transform =
          scale === "" ? "" : `scale(${round(size / wide, 5)}, ${round(size / high, 5)})`;
      }
    }
    if (has("opacity")) {
      element.style.opacity = String(round(Math.min(1, Math.max(0, value("opacity"))), 3));
    }
    if (has("blur")) {
      element.style.filter = `blur(${round(Math.max(0, value("blur")), 2)}px)`;
    }
  };
}

const nameOf = (owner: object) =>
  owner instanceof HTMLElement
    ? (owner.dataset.motion ??
      owner.dataset.name ??
      owner.dataset.key ??
      owner.tagName.toLowerCase())
    : "name" in owner
      ? String(owner.name)
      : "number";

function bodyOf(owner: object, write?: Body["write"]): Body {
  const before = bodies.get(owner);
  if (before !== undefined) {
    if (write !== undefined) {
      before.write = write;
    }
    return before;
  }
  const body: Body = {
    runs: new Map(),
    held: new Map(),
    write: write ?? writeElement(owner as HTMLElement),
    isThere: () => !(owner instanceof Element) || owner.isConnected,
    after: null,
    inner: null,
    since: performance.now(),
    name: nameOf(owner),
  };
  bodies.set(owner, body);
  return body;
}

/** Takes off what a motion set, where nothing of it is left. */
function clear(owner: object, body: Body) {
  if (!(owner instanceof HTMLElement)) {
    return;
  }
  owner.style.willChange = "";
  if (body.held.size > 0) {
    return;
  }
  for (const property of ["transform", "opacity", "filter"] as const) {
    owner.style[property] = "";
  }
  if (body.inner !== null) {
    body.inner.element.style.transform = "";
    body.inner.element.style.willChange = "";
    body.inner = null;
  }
  bodies.delete(owner);
}

/** Said at each rest, so a script can measure a motion from outside. Nothing in the app listens. */
function report(body: Body, now: number) {
  document.dispatchEvent(
    new CustomEvent("motion-rest", {
      detail: { name: body.name, since: body.since, took: now - body.since },
    }),
  );
}

function step(now: number) {
  frame = 0;
  for (const [owner, body] of [...moving]) {
    if (!body.isThere()) {
      // Whatever it was in is gone, and it with it: nobody sees it end, but it has ended.
      moving.delete(owner);
      bodies.delete(owner);
      body.after?.();
      continue;
    }
    for (const [channel, run] of [...body.runs]) {
      if (run.next !== null) {
        if (now >= run.next.begin) {
          const { wait: _, ...goal } = run.next.goal;
          aim(body, channel, goal, now, run.near);
        }
        continue;
      }
      const { value, speed } = at(body, channel, now);
      const isNear = Math.abs(value - run.to) < run.near && Math.abs(speed) * 40 < run.near;
      if (now > run.begin && isNear) {
        body.runs.delete(channel);
        // Exactly there, also while the others go on.
        body.held.set(channel, { value: run.to, speed: 0 });
      }
    }
    body.write(body, now);
    if (body.runs.size > 0) {
      continue;
    }
    for (const [channel, { value }] of [...body.held]) {
      if (value === restOf(channel)) {
        body.held.delete(channel);
      }
    }
    moving.delete(owner);
    clear(owner, body);
    report(body, now);
    const { after } = body;
    body.after = null;
    after?.();
  }
  if (moving.size > 0 && frame === 0) {
    frame = requestAnimationFrame(step);
  }
}

function begin(owner: object, body: Body, now: number) {
  if (!moving.has(owner)) {
    body.since = now;
    moving.set(owner, body);
  }
  // Now, not at the next frame: until then it would be seen where it ends.
  body.write(body, now);
  if (frame === 0) {
    frame = requestAnimationFrame(step);
  }
}

function aim(body: Body, channel: string, goal: Goal, now: number, near: number) {
  const run = body.runs.get(channel);
  if (run !== undefined && goal.late === true && (goal.wait ?? 0) > 0) {
    run.next = { goal, begin: now + (goal.wait ?? 0) };
    return;
  }
  const isHeld = body.held.has(channel);
  const seen = at(body, channel, now);
  const from = {
    value: run === undefined && !isHeld ? (goal.from ?? seen.value) : seen.value,
    speed: seen.speed + (goal.push ?? 0),
  };
  const to = goal.to ?? restOf(channel);
  body.runs.set(channel, {
    from,
    to,
    begin: now + (run === undefined ? (goal.wait ?? 0) : 0),
    spring: goal.spring,
    near: Math.max(near, Math.abs(from.value - to) * SETTLED),
    next: null,
  });
}

/**
 * Sends `element` to `goals`. A channel under way goes on from where it is, with its speed; the others
 * start as told. `after` is called once all of it is at rest or it's gone from the page, unless it's sent
 * elsewhere before.
 */
export function drive(element: HTMLElement, goals: Goals, after: (() => void) | null = null) {
  const now = performance.now();
  const body = bodyOf(element);
  for (const [channel, goal] of Object.entries(goals)) {
    aim(body, channel, goal, now, REST[channel as Channel].near);
  }
  body.after = after;
  element.style.willChange = "blur" in goals ? "transform, opacity, filter" : "transform, opacity";
  begin(element, body, now);
}

/** Sends whatever of `element` isn't at rest there. */
export function settle(
  element: HTMLElement,
  springFor: (channel: Channel) => Spring,
  after: (() => void) | null = null,
) {
  const body = bodies.get(element);
  const goals: Goals = {};
  for (const channel of new Set([...(body?.runs.keys() ?? []), ...(body?.held.keys() ?? [])])) {
    goals[channel as Channel] = { spring: springFor(channel as Channel) };
  }
  if (Object.keys(goals).length > 0) {
    drive(element, goals, after);
  } else {
    after?.();
  }
}

/** Runs a number for `owner` and hands each step to `write`. */
export function driveNumber(
  owner: object,
  goal: Goal & { near: number },
  write: (value: number) => void,
) {
  const now = performance.now();
  const body = bodyOf(owner, (one, when) => write(at(one, "number", when).value));
  aim(body, "number", goal, now, goal.near);
  begin(owner, body, now);
}

/** Lets `inner` keep its form while `element` around it is stretched. */
export function keepForm(element: HTMLElement, inner: HTMLElement, fit: "cover" | "own") {
  bodyOf(element).inner = { element: inner, fit };
  inner.style.willChange = "transform";
}

/** How `element` is seen in `channel` now. */
export function seen(element: object, channel: Channel | "number"): Moment {
  const body = bodies.get(element);
  return body === undefined
    ? { value: restOf(channel), speed: 0 }
    : at(body, channel, performance.now());
}

export const isMoving = (element: object) => moving.has(element);

/**
 * `element` was put elsewhere, or got another size, by the layout: it's seen where it was, `x` and `y`
 * beside its new place, `wide` times its new width and `tall` times its new height, and keeps the speed
 * it has.
 */
export function displace(
  element: HTMLElement,
  { x = 0, y = 0, wide = 1, tall = 1 }: { x?: number; y?: number; wide?: number; tall?: number },
) {
  const now = performance.now();
  const body = bodyOf(element);
  const shift = (channel: Channel, change: (seen: Moment) => Moment) => {
    const next = change(at(body, channel, now));
    const run = body.runs.get(channel);
    if (run === undefined) {
      body.held.set(channel, next);
    } else {
      body.runs.set(channel, { ...run, from: next, begin: Math.max(now, run.begin) });
    }
  };
  if (x !== 0) {
    shift("x", ({ value, speed }) => ({ value: value + x, speed }));
  }
  if (y !== 0) {
    shift("y", ({ value, speed }) => ({ value: value + y, speed }));
  }
  if (wide !== 1) {
    shift("scaleX", ({ value, speed }) => ({ value: value * wide, speed: speed * wide }));
  }
  if (tall !== 1) {
    shift("scaleY", ({ value, speed }) => ({ value: value * tall, speed: speed * tall }));
  }
}

/** Puts `element` where a hand holds it. Let go, by `drive`, it goes on with the hand's speed. */
export function holdAt(element: HTMLElement, x: Moment, y: Moment) {
  const body = bodyOf(element);
  body.runs.delete("x");
  body.runs.delete("y");
  body.held.set("x", x);
  body.held.set("y", y);
  body.write(body, performance.now());
}

/** `next` takes over from `before`, which stood `x` and `y` beside it: how it's seen, and its speed. */
export function handOver(before: HTMLElement, next: HTMLElement, x = 0, y = 0) {
  const old = bodies.get(before);
  if (old === undefined) {
    if (x !== 0 || y !== 0) {
      displace(next, { x, y });
    }
    return;
  }
  const now = performance.now();
  const body = bodyOf(next);
  for (const channel of new Set([...old.runs.keys(), ...old.held.keys()])) {
    body.runs.delete(channel);
    body.held.set(channel, at(old, channel, now));
  }
  old.after = null;
  old.runs.clear();
  old.held.clear();
  moving.delete(before);
  clear(before, old);
  displace(next, { x, y });
}

/** Ends what `element` does and takes off what a motion set on it. */
export function release(element: HTMLElement) {
  const body = bodies.get(element);
  if (body !== undefined) {
    body.runs.clear();
    body.held.clear();
    moving.delete(element);
    clear(element, body);
  }
}
