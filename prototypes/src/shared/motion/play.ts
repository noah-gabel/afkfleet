// The one place that plays a motion the stylesheet can't: one that must be measured first. It uses the
// browser's own Web Animations and nothing else. How long and on which curve comes from the variables of
// the look on the app window (tokens.css), read at the moment a motion starts.
//
// Every motion here starts from where its element is seen, not from where it would stand: one that's
// still under way is taken over, so a second click turns it around and nothing waits for anything.

/** The look's times, by what they're for (`--time-sheet` and so on). */
export type Time = "sheet" | "small" | "move" | "arrive" | "fold" | "roll" | "knob" | "fade";

export interface Manner {
  /** In milliseconds. */
  duration: number;
  easing: string;
  /** Less motion was asked for: nothing travels, it crossfades. */
  reduced: boolean;
  /** 1 where a sheet grows out of what opened it, 0 where it only slides a few pixels. */
  grow: number;
}

function milliseconds(time: string): number {
  const value = Number.parseFloat(time);
  return Number.isFinite(value) ? value * (time.trim().endsWith("ms") ? 1 : 1000) : 0;
}

/** How `element` moves now, for a motion that takes the look's `time`. */
export function mannerOf(element: Element, time: Time): Manner {
  const style = getComputedStyle(element);
  const reduced = element.closest('[data-motion="reduce"]') !== null;
  return {
    duration: milliseconds(style.getPropertyValue(`--time-${reduced ? "fade" : time}`)),
    easing: reduced ? "linear" : style.getPropertyValue("--ease-move").trim() || "ease-out",
    reduced,
    grow: Number.parseFloat(style.getPropertyValue("--grow")) || 0,
  };
}

/** What each element plays, by the motion's name, so another one of that name takes it over. */
const playing = new WeakMap<Element, Map<string, Animation>>();

/** Plays `keyframes` on `element` as the motion `name`, in place of one of that name under way. */
export function play(
  element: Element,
  name: string,
  keyframes: Keyframe[],
  { duration, easing }: Pick<Manner, "duration" | "easing">,
  options: KeyframeAnimationOptions = {},
): Animation {
  const mine = playing.get(element) ?? new Map<string, Animation>();
  playing.set(element, mine);
  mine.get(name)?.cancel();
  const animation = element.animate(keyframes, { duration, easing, ...options });
  // Seen in the browser's own animation panel, and by the script that measures the motions.
  animation.id = name;
  mine.set(name, animation);
  const forget = () => {
    if (mine.get(name) === animation) {
      mine.delete(name);
    }
  };
  animation.addEventListener("finish", forget);
  animation.addEventListener("cancel", forget);
  return animation;
}

/** Whether `element` is in the motion `name` now. */
export function isPlaying(element: Element, name: string): boolean {
  return playing.get(element)?.has(name) === true;
}

/** Ends the motion `name` of `element` where it is; whether there was one. */
export function stop(element: Element, name: string): boolean {
  const animation = playing.get(element)?.get(name);
  animation?.cancel();
  playing.get(element)?.delete(name);
  return animation !== undefined;
}

/** How far the motion `name` of `element` has come, from 0 to 1: 1 once it's over. */
export function progressOf(element: Element, name: string): number {
  return playing.get(element)?.get(name)?.effect?.getComputedTiming().progress ?? 1;
}

/** How far `element` is seen from its place now, by the motion it's in. */
export function offsetOf(element: Element): { x: number; y: number } {
  if (!isPlaying(element, "move") && !isPlaying(element, "arrive")) {
    return { x: 0, y: 0 };
  }
  const { transform } = getComputedStyle(element);
  const { m41: x, m42: y } = new DOMMatrixReadOnly(transform === "none" ? "" : transform);
  return { x, y };
}

/** Lets `element`, which stands in its new place, travel there from `x`, `y` beside it. */
export function travel(element: Element, x: number, y: number, manner: Manner) {
  if (manner.reduced) {
    play(element, "move", [{ opacity: 0.2 }, { opacity: 1 }], manner);
    return;
  }
  // The place it's seen in now decides where it starts; what it plays ends here.
  play(
    element,
    "move",
    [{ transform: `translate(${x}px, ${y}px)` }, { transform: "none" }],
    manner,
  );
}

/** Something new fades in and rises by a few pixels. `from` is how much of it is seen already. */
export function arrive(element: Element, manner = mannerOf(element, "arrive"), from = 0) {
  play(
    element,
    "arrive",
    [
      {
        opacity: from,
        ...(manner.reduced ? {} : { transform: `translateY(${(1 - from) * 0.5}rem)` }),
      },
      { opacity: 1, ...(manner.reduced ? {} : { transform: "none" }) },
    ],
    manner,
  );
}

/** An element that's gone from the app and still seen leaving. It takes no click and no focus. */
export function makeGhost(element: HTMLElement) {
  element.inert = true;
  element.dataset.ghost = "";
  element.setAttribute("aria-hidden", "true");
  element.removeAttribute("id");
  element.style.pointerEvents = "none";
  // Nobody finds it by its name or its key any more: another one may already stand there.
  for (const named of [
    element,
    ...element.querySelectorAll<HTMLElement>("[data-name], [data-key]"),
  ]) {
    delete named.dataset.name;
    delete named.dataset.key;
  }
}

/** Lets `ghost`, which lies over the place it had, fade out, and takes it off the page. */
export function leave(ghost: HTMLElement, manner = mannerOf(ghost, "arrive")) {
  const seen = Number.parseFloat(getComputedStyle(ghost).opacity) || 1;
  const fading = play(
    ghost,
    "leave",
    [
      { opacity: seen },
      { opacity: 0, ...(manner.reduced ? {} : { transform: "translateY(-0.375rem)" }) },
    ],
    manner,
    { fill: "forwards" },
  );
  const away = () => ghost.remove();
  fading.addEventListener("finish", away);
  fading.addEventListener("cancel", away);
}

/**
 * Lets `element`, which React is about to take off the page, be seen leaving from the place it has. Called
 * while it's still there. `into` is what it's put into for that, if what's around it goes too. One that's
 * marked `data-moved` by then stands elsewhere already.
 */
export function leaveBehind(element: HTMLElement, into?: Element | null) {
  const parent = into ?? element.parentElement;
  const { offsetLeft, offsetTop, offsetWidth, offsetHeight } = element;
  const { opacity } = getComputedStyle(element);
  // After React's own work of this moment, before anything is painted.
  queueMicrotask(() => {
    // Still there: React only ran its effects again. Or everything around it is gone too.
    if (
      parent === null ||
      element.isConnected ||
      !parent.isConnected ||
      element.dataset.moved !== undefined
    ) {
      return;
    }
    makeGhost(element);
    Object.assign(element.style, {
      position: "absolute",
      margin: "0",
      left: `${offsetLeft}px`,
      top: `${offsetTop}px`,
      width: `${offsetWidth}px`,
      height: `${offsetHeight}px`,
      opacity,
    });
    parent.append(element);
    leave(element);
  });
}
