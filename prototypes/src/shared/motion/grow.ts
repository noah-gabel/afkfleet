// How a sheet, a menu or a small window opens and closes, in each of the three styles:
//
//   Travel    the control becomes the sheet: its rectangle grows to the sheet's, and goes back into it.
//   Settle    the sheet comes forward from the control's side while the page behind it steps back.
//   Dissolve  it fades in over its control's page where it stands.
//
// Closed in the middle it turns around with the speed it has, and so does one that's opened again while
// it still closes. If the control is gone, the middle of the window stands for it.
import { makeGhost } from "./acts";
import { drive, type Goal, handOver, keepForm, release, seen, settle } from "./engine";
import { type Manner, mannerOf } from "./styles";

/** A rectangle on the page. */
interface Box {
  left: number;
  top: number;
  width: number;
  height: number;
}

/** What opens and what goes with it. */
export interface Opening {
  /** What this one is called: opened again while it closes, it goes on from there. */
  name: string;
  /** What React puts on the page and takes off, with everything in it. */
  around: HTMLElement;
  panel: HTMLElement;
  /** What's in the panel, which keeps its form while the panel is stretched. Without one it only grows. */
  inner: HTMLElement | null;
  /** The shade over the page. */
  shade: HTMLElement | null;
  /** The page behind it. */
  page: HTMLElement | null;
  /** The control it comes from. */
  source: HTMLElement | null;
}

/** The rectangle of `source`; a small one in the middle of the window around `panel` if it's gone. */
function boxOf(source: HTMLElement | null, panel: HTMLElement): Box {
  const frame = (
    panel.closest('[data-stage], [data-slot="app-window"]') ?? document.documentElement
  ).getBoundingClientRect();
  if (source?.isConnected === true) {
    // As it stands: it may be pressed in or faded by a motion of its own.
    const box = source.getBoundingClientRect();
    const isSeen =
      box.width > 0 &&
      box.bottom > frame.top &&
      box.top < frame.bottom &&
      box.right > frame.left &&
      box.left < frame.right;
    if (isSeen) {
      return box;
    }
  }
  return {
    left: frame.left + frame.width / 2 - 60,
    top: frame.top + frame.height / 2 - 20,
    width: 120,
    height: 40,
  };
}

/** Where `source` is seen from `panel`: its middle beside the panel's, and its size as a part of it. */
function fromPanel(source: HTMLElement | null, panel: HTMLElement) {
  const box = boxOf(source, panel);
  // The panel's own place without any motion, so one that's under way doesn't count.
  const around = panel.offsetParent?.getBoundingClientRect();
  const { offsetWidth: width, offsetHeight: height } = panel;
  const left = (around?.left ?? 0) + panel.offsetLeft;
  const top = (around?.top ?? 0) + panel.offsetTop;
  return {
    x: box.left + box.width / 2 - (left + width / 2),
    y: box.top + box.height / 2 - (top + height / 2),
    wide: Math.min(1, Math.max(0.03, box.width / width)),
    high: Math.min(1, Math.max(0.03, box.height / height)),
    width,
    height,
  };
}

/** Where the panel is when it's closed, and what it grows around. */
function closedAt({ panel, source, inner }: Opening, manner: Manner) {
  const { x, y, wide, high, width, height } = fromPanel(source, panel);
  if (manner.id === "1" && inner !== null) {
    return { x, y, wide, high, origin: "" };
  }
  // It grows out of the point of its edge that's nearest to the control, and starts a bit that way.
  const near = {
    x: Math.min(width, Math.max(0, x + width / 2)),
    y: Math.min(height, Math.max(0, y + height / 2)),
  };
  const size = { "1": 0.4, "2": 0.9, "3": 0.985 }[manner.id];
  const far = Math.max(1, Math.hypot(x, y));
  const some = manner.id === "2" && inner !== null ? 26 : 0;
  return {
    x: (x / far) * some,
    y: (y / far) * some,
    wide: size,
    high: size,
    origin: `${near.x}px ${near.y}px`,
  };
}

/** How far the edges of `panel` go between `at` and its place, in pixels, at most. */
const wayOf = (panel: HTMLElement, at: { x: number; y: number; wide: number; high: number }) =>
  Math.max(
    Math.abs(at.x),
    Math.abs(at.y),
    panel.offsetWidth * (1 - at.wide),
    panel.offsetHeight * (1 - at.high),
  );

/** Opens `opening`, or goes on from `before`, the same one as it was still closing. */
function open(opening: Opening, isBefore: boolean) {
  const { panel, inner, shade, page, source } = opening;
  const manner = mannerOf(panel);
  const fade = (longer = 1): Goal => ({ from: 0, spring: manner.spring("fade", longer) });
  if (shade !== null) {
    drive(shade, { opacity: fade(1.4) });
  }
  if (manner.reduced) {
    drive(panel, { opacity: fade() });
    return;
  }
  const at = closedAt(opening, manner);
  const far = wayOf(panel, at);
  const go = (from: number): Goal => ({ from, spring: manner.spring("go", 1, far) });
  panel.style.transformOrigin = at.origin;
  if (manner.id === "1" && inner !== null) {
    keepForm(panel, inner, "cover");
    // The rectangle first, and what's in it once there's room to read it.
    drive(inner, { opacity: { ...fade(), wait: manner.beat(45) } });
    if (source !== null) {
      drive(source, { opacity: { to: 0, spring: manner.spring("fade", 0.6) } });
    }
  }
  if (manner.id === "2" && page !== null) {
    // The control's page makes a step back for it.
    const back = { to: 0.982, spring: manner.spring("room") };
    drive(page, { scaleX: back, scaleY: back });
  }
  const goals = {
    x: go(at.x),
    y: go(at.y),
    scaleX: go(at.wide),
    scaleY: go(at.high),
    opacity: fade(manner.id === "1" ? 0.5 : 1),
  };
  if (isBefore) {
    settle(panel, (channel) =>
      channel === "opacity" ? manner.spring("fade") : manner.spring("go", 1, far),
    );
  } else {
    drive(panel, goals);
  }
}

/** Closes `opening`; `done` once it's gone. */
function close(opening: Opening, done: () => void) {
  const { panel, inner, shade, page, source } = opening;
  const manner = mannerOf(panel);
  const fade = (longer = 1, wait = 0): Goal => ({
    to: 0,
    spring: manner.spring("fade", longer),
    wait: manner.beat(wait),
    // Closed in the middle, it's still seen until it's nearly back.
    late: true,
  });
  if (shade !== null) {
    drive(shade, { opacity: fade(1.2) });
  }
  if (page !== null) {
    settle(page, () => manner.spring("room"));
  }
  if (source !== null) {
    // The control is there again when the sheet comes back into it.
    const back = { spring: manner.spring("fade"), wait: manner.beat(110), late: true };
    if (seen(source, "opacity").value < 1) {
      drive(source, { opacity: back });
    }
  }
  if (manner.reduced) {
    drive(panel, { opacity: fade() }, done);
    return;
  }
  const at = closedAt(opening, manner);
  const isRectangle = manner.id === "1" && inner !== null;
  panel.style.transformOrigin = at.origin;
  if (isRectangle) {
    keepForm(panel, inner, "cover");
    drive(inner, { opacity: fade(0.7) });
  }
  const far = wayOf(panel, at);
  const go = (to: number): Goal => ({
    to,
    spring: manner.spring("go", isRectangle ? 1 : 0.8, far),
  });
  drive(
    panel,
    {
      x: go(at.x),
      y: go(at.y),
      scaleX: go(at.wide),
      scaleY: go(at.high),
      opacity: isRectangle ? fade(0.7, 120) : fade(0.9),
    },
    done,
  );
}

/** What's still seen closing. */
interface Leaving extends Opening {
  parent: Element;
  /** React has just let it go, in the same moment: what opens now comes in its place. */
  fresh: boolean;
  /** What came in its place. */
  next: HTMLElement | null;
}
let leaving: readonly Leaving[] = [];

/** The control the one called `name` came from, if it's still closing or was let go just now. */
function sourceBefore(name: string, around: HTMLElement): HTMLElement | null {
  return (
    leaving.find((one) => one.parent === around.parentElement && (one.fresh || one.name === name))
      ?.source ?? null
  );
}

/**
 * Opens `opening` as it's put on the page. The answer closes it: called when React is about to take it
 * off, it puts it back as a ghost for as long as that's seen.
 */
export function grow(given: Opening): () => void {
  const opening = { ...given, source: sourceBefore(given.name, given.around) ?? given.source };
  const { name, around, panel, inner, shade } = opening;
  const same = leaving.find(
    (one) => one.name === name && !one.fresh && one.parent === around.parentElement,
  );
  const swapped = leaving.find((one) => one.fresh && one.parent === around.parentElement);
  if (same !== undefined) {
    // Opened again while it closes: it goes on from there.
    handOver(same.panel, panel);
    for (const [old, now] of [
      [same.inner, inner],
      [same.shade, shade],
    ] as const) {
      if (old !== null && now !== null) {
        handOver(old, now);
      }
    }
    same.around.remove();
    leaving = leaving.filter((one) => one !== same);
    open(opening, true);
  } else if (swapped !== undefined) {
    // One in another's place: they crossfade, and the shade and the page stay as they are.
    swapped.next = around;
    drive(panel, { opacity: { from: 0, spring: mannerOf(panel).spring("fade") } });
  } else {
    open(opening, false);
  }
  return () => {
    const parent = around.parentElement;
    if (parent === null) {
      return;
    }
    const scrolled = [...panel.querySelectorAll("*")]
      .filter((one) => one.scrollTop > 0)
      .map((one) => [one, one.scrollTop] as const);
    const one: Leaving = { ...opening, parent, fresh: true, next: null };
    leaving = [...leaving, one];
    const forget = () => {
      leaving = leaving.filter((other) => other !== one);
    };
    // After React's own work of this moment, before anything is painted.
    queueMicrotask(() => {
      one.fresh = false;
      // Still there: React only ran its effects again. Or its whole screen is gone.
      if (around.isConnected || !parent.isConnected) {
        forget();
        for (const part of [opening.source, opening.page]) {
          if (part !== null && !parent.isConnected) {
            release(part);
          }
        }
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
      const away = () => {
        around.remove();
        forget();
      };
      if (one.next === null) {
        close(one, away);
        return;
      }
      // The new one's own shade is there already.
      shade?.style.setProperty("visibility", "hidden");
      drive(panel, { opacity: { to: 0, spring: mannerOf(panel).spring("fade") } }, away);
    });
  };
}
