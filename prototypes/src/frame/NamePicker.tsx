// The element names, so a person can say exactly which part they mean: while it's on, or while Alt is
// held, the part under the pointer gets an outline with its name, and a click copies that name instead
// of doing what the part does. The innermost part with a `data-name` counts; with Shift the one around
// it. The keyboard goes on working the app as always.
import { useEffect, useRef, useState } from "react";
import { copyText } from "./copy";

const APP = '[data-slot="app-window"]';
/** How long "Copied" stays. */
const SAID_MS = 1600;
/** What a click is made of: none of it may reach the app. */
const CLICKS = [
  "pointerdown",
  "pointerup",
  "mousedown",
  "mouseup",
  "click",
  "dblclick",
  "contextmenu",
] as const;

/** The innermost named part at `x`, `y`, or with `outer` the one around that. */
function partAt(x: number, y: number, outer: boolean): HTMLElement | null {
  const [top, ...under] = document.elementsFromPoint(x, y);
  if (top === undefined || top.closest(APP) === null) {
    return null;
  }
  let inner = top.closest<HTMLElement>("[data-name]");
  // A bot's card is one large button over everything in it: what's under that counts too, as long as
  // it's a part of what's on top.
  for (const element of under) {
    const part = element.closest<HTMLElement>("[data-name]");
    if (part !== null && part !== inner && inner?.contains(part) === true) {
      inner = part;
    }
  }
  const around = inner?.parentElement?.closest<HTMLElement>("[data-name]") ?? null;
  return outer && around !== null ? around : inner;
}

interface Mark {
  name: string;
  left: number;
  top: number;
  width: number;
  height: number;
  /** Whether its label fits above it. */
  above: boolean;
}

/** Where `part` shows, cut off at the app window's edges. */
function markOf(part: HTMLElement): Mark | null {
  const window = part.closest(APP)?.getBoundingClientRect();
  if (window === undefined || !part.isConnected) {
    return null;
  }
  const at = part.getBoundingClientRect();
  const left = Math.max(at.left, window.left);
  const top = Math.max(at.top, window.top);
  return {
    name: part.dataset.name ?? "",
    left,
    top,
    width: Math.max(0, Math.min(at.right, window.right) - left),
    height: Math.max(0, Math.min(at.bottom, window.bottom) - top),
    above: top > 90,
  };
}

const same = (one: Mark | null, other: Mark | null) =>
  JSON.stringify(one) === JSON.stringify(other);

export function NamePicker({ on }: { on: boolean }) {
  const [alt, setAlt] = useState(false);
  const [mark, setMark] = useState<Mark | null>(null);
  const [said, setSaid] = useState<{ mark: Mark; text: string } | null>(null);
  const active = on || alt;
  // Where the pointer is, also before the names are on: holding Alt shows the part at once.
  const pointer = useRef<[x: number, y: number]>([-1, -1]);
  const copied = useRef<HTMLElement | null>(null);

  // Alt alone, not AltGr. The browser would open its menu at the key's release.
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Alt") {
        event.preventDefault();
        setAlt(event.type === "keydown");
      }
    };
    const off = () => setAlt(false);
    window.addEventListener("keydown", onKey);
    window.addEventListener("keyup", onKey);
    window.addEventListener("blur", off);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("keyup", onKey);
      window.removeEventListener("blur", off);
    };
  }, []);

  useEffect(() => {
    let outer = false;
    const look = () => {
      if (active) {
        const part = partAt(...pointer.current, outer);
        const next = part === null ? null : markOf(part);
        setMark((now) => (same(now, next) ? now : next));
        // On another part already: that one's name is what counts now.
        if (part !== null && part !== copied.current) {
          setSaid(null);
        }
      }
    };
    const onMove = (event: PointerEvent) => {
      pointer.current = [event.clientX, event.clientY];
      outer = event.shiftKey;
      look();
    };
    const onShift = (event: KeyboardEvent) => {
      if (event.key === "Shift") {
        outer = event.type === "keydown";
        look();
      }
    };
    const onClick = (event: MouseEvent) => {
      // A click without a pointer is the keyboard's: that one works the app.
      if (!(event.target instanceof Element) || event.target.closest(APP) === null) {
        return;
      }
      if (event.type === "click" && event.detail === 0) {
        return;
      }
      event.preventDefault();
      event.stopImmediatePropagation();
      if (event.type !== "click") {
        return;
      }
      const part = partAt(event.clientX, event.clientY, event.shiftKey);
      const at = part === null ? null : markOf(part);
      if (at !== null) {
        copied.current = part;
        void copyText(at.name).then((worked) =>
          setSaid({ mark: at, text: `${worked ? "Copied" : "Not copied"}: ${at.name}` }),
        );
      }
    };
    window.addEventListener("pointermove", onMove, true);
    if (!active) {
      setMark(null);
      return () => window.removeEventListener("pointermove", onMove, true);
    }
    // The app moves under a pointer that stands still: a scroll, a line more in the chat.
    const timer = window.setInterval(look, 150);
    look();
    window.addEventListener("keydown", onShift);
    window.addEventListener("keyup", onShift);
    for (const type of CLICKS) {
      window.addEventListener(type, onClick, true);
    }
    return () => {
      window.clearInterval(timer);
      window.removeEventListener("pointermove", onMove, true);
      window.removeEventListener("keydown", onShift);
      window.removeEventListener("keyup", onShift);
      for (const type of CLICKS) {
        window.removeEventListener(type, onClick, true);
      }
    };
  }, [active]);

  useEffect(() => {
    if (said === null) {
      return;
    }
    const timer = window.setTimeout(() => setSaid(null), SAID_MS);
    return () => window.clearTimeout(timer);
  }, [said]);

  const shown = said?.mark ?? mark;
  return (
    <>
      {shown === null ? null : (
        <div
          aria-hidden="true"
          data-slot="name-mark"
          className="pointer-events-none fixed z-50 border-2 border-frame bg-frame/10 outline-1 outline-frame-foreground"
          style={{ left: shown.left, top: shown.top, width: shown.width, height: shown.height }}
        >
          <span
            className={`absolute left-[-2px] rounded-sm bg-frame px-1.5 py-0.5 font-mono text-xs font-semibold whitespace-nowrap text-frame-foreground outline-1 outline-frame-foreground ${
              shown.above ? "bottom-full" : "top-0"
            }`}
          >
            {said?.text ?? shown.name}
          </span>
        </div>
      )}
      <output className="sr-only">{said?.text}</output>
    </>
  );
}
