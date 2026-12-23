// A sheet, a menu or a small window grows out of the control that opened it and shrinks back into it. It
// starts at that control's rectangle, or in the middle of the app window if the control is gone; in look
// 1 it only slides a few pixels from that side.
import { type Manner, makeGhost, mannerOf, play, progressOf, type Time } from "./play";

/** A rectangle on the page. */
export interface Box {
  left: number;
  top: number;
  width: number;
  height: number;
}

/** How a floating thing is seen at one moment, and how far it had come. */
interface Seen {
  way: number;
  transform: string;
  panel: string;
  inside: string;
  behind: string;
}

/** Look 1 slides by this many pixels. */
const SLIDE = 14;
/** Turned around, a motion takes as much of the look's time as it had come, but at least this much. */
const SHORTEST = 0.4;

/** The control that was pressed last: what opens in the same moment grows out of it. */
let pressed: { control: HTMLElement; at: number } | null = null;
const PRESSABLE = "button, select, input, [role=button]";
document.addEventListener(
  "click",
  ({ target }) => {
    const control = target instanceof Element ? target.closest<HTMLElement>(PRESSABLE) : null;
    pressed = control === null ? null : { control, at: performance.now() };
  },
  { capture: true },
);

/** What was pressed just now, or what has the focus. */
export function sourceNow(): HTMLElement | null {
  // A menu's entry is gone with its menu, which gave the focus back to its own control.
  if (pressed?.control.isConnected === true && performance.now() - pressed.at < 1_000) {
    return pressed.control;
  }
  const { activeElement } = document;
  return activeElement instanceof HTMLElement && activeElement !== document.body
    ? activeElement
    : null;
}

/** The rectangle of `source`; a small one in the middle of the window around `panel` if it's gone. */
function boxOf(source: HTMLElement | null, panel: HTMLElement): Box {
  const frame = (
    panel.closest('[data-slot="app-window"]') ?? document.documentElement
  ).getBoundingClientRect();
  const box = source?.isConnected === true ? source.getBoundingClientRect() : null;
  const isSeen =
    box !== null &&
    box.width > 0 &&
    box.bottom > frame.top &&
    box.top < frame.bottom &&
    box.right > frame.left &&
    box.left < frame.right;
  return isSeen
    ? box
    : {
        left: frame.left + frame.width / 2 - 60,
        top: frame.top + frame.height / 2 - 20,
        width: 120,
        height: 40,
      };
}

/** The transform that lays `panel`, from where it stands, over `box`. */
function over(panel: HTMLElement, box: Box, { grow }: Manner): string {
  // Its place without any motion, so one that's under way doesn't count.
  const around = panel.offsetParent?.getBoundingClientRect();
  const { offsetWidth: width, offsetHeight: height } = panel;
  const left = (around?.left ?? 0) + panel.offsetLeft;
  const top = (around?.top ?? 0) + panel.offsetTop;
  const x = box.left + box.width / 2 - (left + width / 2);
  const y = box.top + box.height / 2 - (top + height / 2);
  if (grow === 0) {
    const far = Math.max(1, Math.hypot(x, y));
    return `translate(${(x / far) * SLIDE}px, ${(y / far) * SLIDE}px)`;
  }
  return `translate(${x}px, ${y}px) scale(${Math.max(0.02, box.width / width)}, ${Math.max(0.02, box.height / height)})`;
}

const insideOf = (panel: HTMLElement) => [...panel.children];

/** How `panel` and what's behind it are seen now. */
export function seenNow(panel: HTMLElement, behind: HTMLElement | null): Seen {
  const { transform, opacity } = getComputedStyle(panel);
  const [first] = insideOf(panel);
  return {
    way: progressOf(panel, "grow"),
    transform: transform === "none" ? "translate(0px, 0px)" : transform,
    panel: opacity,
    inside: first === undefined ? "1" : getComputedStyle(first).opacity,
    behind: behind === null ? "1" : getComputedStyle(behind).opacity,
  };
}

/** Lets `panel` grow out of `source`, or go on from how another one was `seen`. */
export function growIn(
  panel: HTMLElement,
  behind: HTMLElement | null,
  source: HTMLElement | null,
  time: Time,
  seen: Seen | null = null,
) {
  const manner = mannerOf(panel, time);
  const start: Seen = seen ?? {
    way: 0,
    transform: manner.reduced ? "none" : over(panel, boxOf(source, panel), manner),
    panel: "0",
    inside: "0",
    behind: "0",
  };
  const still = manner.reduced ? "none" : "translate(0px, 0px)";
  play(
    panel,
    "grow",
    [
      { transform: start.transform, opacity: start.panel },
      { opacity: 1, offset: manner.reduced ? 1 : 0.3 },
      { transform: still, opacity: 1 },
    ],
    manner,
  );
  if (!manner.reduced && manner.grow > 0) {
    // What's in it is squeezed at first: it shows once there's room.
    for (const part of insideOf(panel)) {
      play(
        part,
        "inside",
        [{ opacity: start.inside }, { opacity: start.inside, offset: 0.45 }, { opacity: 1 }],
        manner,
      );
    }
  }
  if (behind !== null) {
    play(behind, "behind", [{ opacity: start.behind }, { opacity: 1 }], manner);
  }
}

/** Lets `panel` shrink back into `source` from how it was `seen`; `done` once it's gone. */
function shrink(
  panel: HTMLElement,
  behind: HTMLElement | null,
  source: HTMLElement | null,
  time: Time,
  seen: Seen,
  done: () => void,
) {
  const whole = mannerOf(panel, time);
  const manner = {
    ...whole,
    duration: whole.duration * Math.min(1, Math.max(SHORTEST, seen.way)),
  };
  const end = manner.reduced ? "none" : over(panel, boxOf(source, panel), manner);
  const forwards: KeyframeAnimationOptions = { fill: "forwards" };
  const going = play(
    panel,
    "grow",
    [
      { transform: seen.transform, opacity: seen.panel },
      ...(manner.reduced ? [] : [{ opacity: seen.panel, offset: 0.5 }]),
      { transform: end, opacity: 0 },
    ],
    manner,
    forwards,
  );
  if (!manner.reduced && manner.grow > 0) {
    for (const part of insideOf(panel)) {
      play(
        part,
        "inside",
        [{ opacity: seen.inside }, { opacity: 0, offset: 0.4 }, { opacity: 0 }],
        manner,
        forwards,
      );
    }
  }
  if (behind !== null) {
    play(behind, "behind", [{ opacity: seen.behind }, { opacity: 0 }], manner, forwards);
  }
  going.addEventListener("finish", done);
  going.addEventListener("cancel", done);
}

/** What's still seen shrinking, by the name of what it was. */
interface Leaving {
  name: string;
  parent: Element;
  around: HTMLElement;
  panel: HTMLElement;
  behind: HTMLElement | null;
  source: HTMLElement | null;
  /** React has just let it go, in the same moment: what opens now comes in its place. */
  fresh: boolean;
  /** What came in its place. */
  next: HTMLElement | null;
  seen: Seen;
}
let leaving: readonly Leaving[] = [];

/**
 * What `around`, called `name` and just opened, goes on from: itself, opened again while it closes, or
 * another one that's let go in this very moment (`swap`).
 */
export function takeOver(
  name: string,
  around: HTMLElement,
): { seen: Seen; source: HTMLElement | null; swap: boolean } | null {
  const same = leaving.find((one) => one.name === name && !one.fresh);
  if (same !== undefined) {
    const seen = seenNow(same.panel, same.behind);
    same.around.remove();
    leaving = leaving.filter((one) => one !== same);
    return { seen, source: same.source, swap: false };
  }
  const swapped = leaving.find((one) => one.fresh && one.parent === around.parentElement);
  if (swapped === undefined) {
    return null;
  }
  swapped.next = around;
  return { seen: swapped.seen, source: swapped.source, swap: true };
}

/**
 * Shrinks what React is about to take off the page: \`around\` with its \`panel\`. It's put back as a ghost
 * for as long as that takes. Called while it's still there, so it's known how it's seen.
 */
export function growOut({
  name,
  around,
  panel,
  behind,
  source,
  time,
}: {
  name: string;
  around: HTMLElement;
  panel: HTMLElement;
  behind: HTMLElement | null;
  source: HTMLElement | null;
  time: Time;
}) {
  const parent = around.parentElement;
  if (parent === null) {
    return;
  }
  const scrolled = [...panel.querySelectorAll("*")]
    .filter((one) => one.scrollTop > 0)
    .map((one) => [one, one.scrollTop] as const);
  const one: Leaving = {
    name,
    parent,
    around,
    panel,
    behind,
    source,
    fresh: true,
    next: null,
    seen: seenNow(panel, behind),
  };
  leaving = [...leaving, one];
  const over = () => {
    around.remove();
    leaving = leaving.filter((other) => other !== one);
  };
  // After React's own work of this moment, before anything is painted.
  queueMicrotask(() => {
    one.fresh = false;
    // Still there: React only ran its effects again. Or its whole screen is gone.
    if (around.isConnected || !parent.isConnected) {
      leaving = leaving.filter((other) => other !== one);
      return;
    }
    makeGhost(around);
    if (one.next === null) {
      parent.append(around);
    } else {
      one.next.before(around);
    }
    for (const [part, top] of scrolled) {
      part.scrollTop = top;
    }
    if (one.next !== null) {
      // The new one's own shade is there already.
      behind?.style.setProperty("visibility", "hidden");
      const fading = play(
        panel,
        "grow",
        [{ opacity: one.seen.panel }, { opacity: 0 }],
        { ...mannerOf(panel, "fade"), easing: "ease-out" },
        { fill: "forwards" },
      );
      fading.addEventListener("finish", over);
      fading.addEventListener("cancel", over);
      return;
    }
    shrink(panel, behind, source, time, one.seen, over);
  });
}
