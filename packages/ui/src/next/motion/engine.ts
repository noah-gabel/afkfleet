// What moves everything: one loop over the browser's frames that sets the transform and the opacity of
// what's under way, and nothing that needs a new layout. A motion has no beginning of its own: told of
// another end, an element goes on from where it is and as fast as it goes, so a second press turns it
// around without a jump, and nothing waits for anything.
import { type Moment, SETTLED, type Spring, springAt } from "./spring";

export type Channel = "x" | "y" | "scale" | "opacity";

/** How each is at rest, and how close to its end one no longer sees it move. */
const REST: Readonly<Record<Channel, { value: number; near: number }>> = {
  x: { value: 0, near: 0.2 },
  y: { value: 0, near: 0.2 },
  scale: { value: 1, near: 0.0008 },
  opacity: { value: 1, near: 0.004 },
};

/** Where something goes. */
export interface Way {
  readonly spring: Spring;
  /** Its end; at rest if it's left out. */
  readonly to?: number;
  /** Where it starts, if it isn't under way already; at rest if it's left out. */
  readonly from?: number;
}
export type Ways = Partial<Readonly<Record<Channel, Way>>>;

/** One channel on its way, or at its end while others still go. */
interface Run {
  readonly start: Moment;
  readonly to: number;
  readonly begin: number;
  readonly spring: Spring;
  isThere: boolean;
}

interface Body {
  readonly runs: Map<Channel, Run>;
  /** What to do once all of it is at its end, or the element is gone from the page. */
  after: (() => void) | null;
}

const moving = new Map<HTMLElement, Body>();
let frame = 0;

function at(run: Run, now: number): Moment {
  const time = now - run.begin;
  if (run.isThere || time <= 0) {
    return run.isThere ? { value: run.to, speed: 0 } : run.start;
  }
  const { value, speed } = springAt(time, run.start.value - run.to, run.start.speed, run.spring);
  return { value: run.to + value, speed };
}

const round = (value: number, digits: number) => Number(value.toFixed(digits));

function write(element: HTMLElement, { runs }: Body, now: number) {
  const value = (channel: Channel) => {
    const run = runs.get(channel);
    return run === undefined ? REST[channel].value : at(run, now).value;
  };
  if (runs.has("x") || runs.has("y") || runs.has("scale")) {
    const [x, y, scale] = [round(value("x"), 2), round(value("y"), 2), round(value("scale"), 5)];
    element.style.transform = `translate(${x}px, ${y}px) scale(${scale})`;
  }
  if (runs.has("opacity")) {
    element.style.opacity = String(round(Math.min(1, Math.max(0, value("opacity"))), 3));
  }
}

/** Takes off what a motion set. */
function clear(element: HTMLElement) {
  element.style.transform = "";
  element.style.opacity = "";
  element.style.willChange = "";
}

function step(now: number) {
  frame = 0;
  for (const [element, body] of [...moving]) {
    let isOver = !element.isConnected;
    if (!isOver) {
      for (const [channel, run] of body.runs) {
        const { value, speed } = at(run, now);
        const near = Math.max(REST[channel].near, Math.abs(run.start.value - run.to) * SETTLED);
        run.isThere ||=
          now > run.begin && Math.abs(value - run.to) < near && Math.abs(speed) * 40 < near;
      }
      write(element, body, now);
      isOver = [...body.runs.values()].every((run) => run.isThere);
    }
    if (isOver) {
      moving.delete(element);
      if ([...body.runs].every(([channel, run]) => run.to === REST[channel].value)) {
        clear(element);
      }
      body.after?.();
    }
  }
  ask();
}

function ask() {
  if (moving.size > 0 && frame === 0) {
    frame = requestAnimationFrame(step);
  }
}

/**
 * Sends `element` on `ways`. A channel under way goes on from where it is, with its speed; the others
 * start as told. `after` is called once all of it is at its end, or the element is gone from the page,
 * unless it's sent elsewhere before.
 */
export function drive(element: HTMLElement, ways: Ways, after: (() => void) | null = null) {
  const now = performance.now();
  const body = moving.get(element) ?? { runs: new Map<Channel, Run>(), after: null };
  for (const channel of Object.keys(ways) as Channel[]) {
    const way = ways[channel];
    if (way !== undefined) {
      const before = body.runs.get(channel);
      const rest = REST[channel].value;
      const start = before === undefined ? { value: way.from ?? rest, speed: 0 } : at(before, now);
      const to = way.to ?? rest;
      body.runs.set(channel, { start, to, begin: now, spring: way.spring, isThere: false });
    }
  }
  body.after = after;
  moving.set(element, body);
  element.style.willChange = "transform, opacity";
  // Now, not at the next frame: until then it would be seen where it ends.
  write(element, body, now);
  ask();
}

/** `next` takes over from `before`: it's seen where that one is, and goes on as fast. */
export function handOver(before: HTMLElement, next: HTMLElement) {
  const body = moving.get(before);
  if (body !== undefined) {
    moving.delete(before);
    moving.set(next, { runs: body.runs, after: null });
  }
}
