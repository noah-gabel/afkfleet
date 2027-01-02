// How a window or a small floating thing opens and closes: it's set down over the page from its control's
// side, with a little depth, and the page stays put (docs/design/decisions.md, D2-1).
//
// Closed in the middle it turns around with the speed it has, and so does one that's opened again while it
// still closes. React takes what's closed off the page at once, so nothing waits for a motion: what's still
// seen is the same element put back as a ghost, which takes no press and no focus and says nothing.
import { drive, handOver, type Ways } from "./engine";
import { mannerNow, springOf } from "./manner";

/** What opens, and what goes with it. */
export interface Opening {
  /** What React puts on the page and takes off, with everything in it. */
  readonly around: HTMLElement;
  /** What moves: `around` itself, or a part of it. */
  readonly panel: HTMLElement;
  /** The shade over the page, for a window. */
  readonly shade: HTMLElement | null;
  /** The control it comes from. */
  readonly control: HTMLElement | null;
  /** It shows a secret: closed, it's gone in the same moment, and no ghost of it stays (D2-7). */
  readonly isSecret?: boolean;
}

/** How small it starts, and how far to its control's side a window does, in pixels. */
const SMALL = 0.9;
const ASIDE = 26;

/** The middle of `control` as it stands; the middle of the page if it's gone or out of sight. */
function middleOf(control: HTMLElement | null): { x: number; y: number } {
  const box = control?.isConnected === true ? control.getBoundingClientRect() : null;
  const isSeen =
    box !== null &&
    box.width > 0 &&
    box.bottom > 0 &&
    box.top < window.innerHeight &&
    box.right > 0 &&
    box.left < window.innerWidth;
  return isSeen
    ? { x: box.left + box.width / 2, y: box.top + box.height / 2 }
    : { x: window.innerWidth / 2, y: window.innerHeight / 2 };
}

/** The closed end of its way, and its spring. It grows around the point of it that's nearest to its control. */
function closedAt({ panel, shade, control }: Opening) {
  // Its own place without any motion, so one that's under way doesn't count.
  const around = panel.offsetParent?.getBoundingClientRect();
  const { offsetWidth: width, offsetHeight: height } = panel;
  const { x, y } = middleOf(control);
  const [left, top] = [
    x - (around?.left ?? 0) - panel.offsetLeft,
    y - (around?.top ?? 0) - panel.offsetTop,
  ];
  panel.style.transformOrigin = `${Math.min(width, Math.max(0, left))}px ${Math.min(height, Math.max(0, top))}px`;
  const aside = shade === null ? 0 : ASIDE;
  const [beside, over] = [left - width / 2, top - height / 2];
  const far = Math.max(1, Math.hypot(beside, over));
  return {
    x: (beside / far) * aside,
    y: (over / far) * aside,
    way: Math.max(aside, Math.max(width, height) * (1 - SMALL)),
  };
}

function comeOut(opening: Opening) {
  const { panel, shade } = opening;
  const fade = { from: 0, spring: springOf("fade") };
  if (shade !== null) {
    drive(shade, { opacity: { from: 0, spring: springOf("fade", 0, 1.4) } });
  }
  if (mannerNow() === "less") {
    drive(panel, { opacity: fade });
    return;
  }
  const { x, y, way } = closedAt(opening);
  const spring = springOf("go", way);
  drive(panel, {
    x: { from: x, spring },
    y: { from: y, spring },
    scale: { from: SMALL, spring },
    opacity: fade,
  });
}

function goBack(opening: Opening, after: () => void) {
  const { panel, shade } = opening;
  if (shade !== null) {
    drive(shade, { opacity: { to: 0, spring: springOf("fade", 0, 1.2) } });
  }
  const gone: Ways = { opacity: { to: 0, spring: springOf("fade", 0, 0.9) } };
  if (mannerNow() === "less") {
    drive(panel, gone, after);
    return;
  }
  const { x, y, way } = closedAt(opening);
  const spring = springOf("go", way, 0.8);
  drive(
    panel,
    { ...gone, x: { to: x, spring }, y: { to: y, spring }, scale: { to: SMALL, spring } },
    after,
  );
}

/** What's closed and still seen. */
interface Leaving extends Opening {
  readonly parent: Element;
  /** React lets it go in this very moment: what opens now comes in its place. */
  isFresh: boolean;
  /** What came in its place. */
  next: HTMLElement | null;
}
const leaving = new Set<Leaving>();

/** Makes `element` something that's only seen. No control in it counts beside another of the same name. */
function makeGhost(element: HTMLElement) {
  element.inert = true;
  element.setAttribute("aria-hidden", "true");
  element.dataset.ghost = "";
  for (const part of [element, ...element.querySelectorAll("*")]) {
    part.removeAttribute("id");
    part.removeAttribute("name");
  }
}

/**
 * Opens `opening`, which React has just put on the page. The answer closes it: called when React is about to
 * take it off, it puts it back as a ghost for as long as that's seen.
 */
export function open(opening: Opening): () => void {
  const { around, panel, shade, control } = opening;
  if (mannerNow() !== "off") {
    const before = [...leaving].find(
      (one) => one.parent === around.parentElement && (one.isFresh || one.control === control),
    );
    if (before === undefined) {
      comeOut(opening);
    } else if (!before.isFresh) {
      // Opened again while it closes: it goes on from there.
      handOver(before.panel, panel);
      if (before.shade !== null && shade !== null) {
        handOver(before.shade, shade);
      }
      before.around.remove();
      leaving.delete(before);
      comeOut(opening);
    } else if (before.around !== around) {
      // One in another's place: they crossfade, and the shade stays as it is.
      before.next = around;
      drive(panel, { opacity: { from: 0, spring: springOf("fade") } });
    }
  }
  return () => {
    const parent = around.parentElement;
    if (parent === null || opening.isSecret === true || mannerNow() === "off") {
      return;
    }
    const scrolled = [...panel.querySelectorAll("*")]
      .filter((part) => part.scrollTop > 0)
      .map((part) => [part, part.scrollTop] as const);
    const one: Leaving = { ...opening, parent, isFresh: true, next: null };
    leaving.add(one);
    // After React's own work of this moment, before anything is painted.
    queueMicrotask(() => {
      one.isFresh = false;
      // Still there: React only ran its effects again. Or all that was around it is gone too.
      if (around.isConnected || !parent.isConnected) {
        leaving.delete(one);
        return;
      }
      makeGhost(around);
      parent.insertBefore(around, one.next);
      for (const [part, top] of scrolled) {
        part.scrollTop = top;
      }
      const after = () => {
        around.remove();
        leaving.delete(one);
      };
      if (one.next === null) {
        goBack(one, after);
        return;
      }
      // The new one's own shade is there already.
      shade?.style.setProperty("visibility", "hidden");
      drive(panel, { opacity: { to: 0, spring: springOf("fade") } }, after);
    });
  };
}

/** Something new comes into its place on the page, from a little above and a little larger (D2-1). */
export function arrive(element: HTMLElement) {
  const manner = mannerNow();
  if (manner === "off") {
    return;
  }
  const spring = springOf("go");
  drive(element, {
    opacity: { from: 0, spring: springOf("fade") },
    ...(manner === "less" ? {} : { y: { from: -6, spring }, scale: { from: 1.035, spring } }),
  });
}
