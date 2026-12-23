// The app's window: a box of exactly the chosen size, in which the whole app renders and scrolls. It's
// a container (`@container/app`), so the app reacts to the box's width and never to the browser's.
import { XIcon } from "lucide-react";
import { type ReactNode, useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { WindowSize } from "./choices";
import { type Tuning, tuned } from "./tuning";
import { AppWindowContext, type AppWindowTools, type TipSide } from "./window";

const SIZE: Record<WindowSize, string> = {
  "800": "m-auto h-[600px] w-[800px] shrink-0",
  "1100": "m-auto h-[720px] w-[1100px] shrink-0",
  fill: "min-h-[25rem] min-w-[30rem] flex-1",
};

/** How long a note stays. */
const NOTE_MS = 5000;

interface Tip {
  label: string;
  side: TipSide;
  left: number;
  top: number;
}

export function AppWindow({
  size,
  tuning,
  children,
}: {
  size: WindowSize;
  tuning: Tuning;
  children: ReactNode;
}) {
  const box = useRef<HTMLDivElement>(null);
  const [layer, setLayer] = useState<HTMLDivElement | null>(null);
  const [tip, setTip] = useState<Tip | null>(null);
  const [note, setNote] = useState<{ text: string; id: number } | null>(null);
  const [held, setHeld] = useState(0);
  const opener = useRef<HTMLElement | null>(null);

  const hold = useCallback(() => {
    const active = document.activeElement;
    // One sheet in another's place finds the focus on nothing: the first one's opener still counts.
    if (
      active instanceof HTMLElement &&
      active !== document.body &&
      layer?.contains(active) !== true
    ) {
      opener.current = active;
    }
    setTip(null);
    // A note from before would lie over the sheet's buttons.
    setNote(null);
    setHeld((now) => now + 1);
    return () => setHeld((now) => now - 1);
  }, [layer]);

  // Once a sheet is gone, the control that opened it gets the focus back; if that's gone too, the
  // screen's heading does.
  useEffect(() => {
    if (held === 0 && opener.current !== null) {
      if (document.activeElement === document.body) {
        const back = opener.current.isConnected
          ? opener.current
          : box.current?.querySelector<HTMLElement>("h1[tabindex]");
        back?.focus({ preventScroll: true });
      }
      opener.current = null;
    }
  }, [held]);

  const showTip = useCallback((label: string, control: Element, side: TipSide) => {
    const frame = box.current?.getBoundingClientRect();
    if (frame === undefined) {
      return;
    }
    const at = control.getBoundingClientRect();
    const middle = at.left - frame.left + at.width / 2;
    setTip({
      label,
      side,
      left: side === "right" ? at.right - frame.left + 8 : middle,
      top:
        side === "right"
          ? at.top - frame.top + at.height / 2
          : side === "top"
            ? at.top - frame.top - 6
            : at.bottom - frame.top + 6,
    });
  }, []);
  const hideTip = useCallback(() => setTip(null), []);

  // A click or Escape closes the tip: the control under it may be gone.
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        setTip(null);
      }
    };
    const close = () => setTip(null);
    document.addEventListener("keydown", onKey);
    document.addEventListener("click", close);
    return () => {
      document.removeEventListener("keydown", onKey);
      document.removeEventListener("click", close);
    };
  }, []);

  const say = useCallback((text: string) => {
    setNote((now) => ({ text, id: (now?.id ?? 0) + 1 }));
  }, []);
  useEffect(() => {
    if (note === null) {
      return;
    }
    const timer = window.setTimeout(() => setNote(null), NOTE_MS);
    return () => window.clearTimeout(timer);
  }, [note]);

  const tools = useMemo<AppWindowTools>(
    () => ({ layer, hold, showTip, hideTip, note: say }),
    [layer, hold, showTip, hideTip, say],
  );

  return (
    <AppWindowContext value={tools}>
      <div
        data-slot="designed"
        className={`flex min-w-full ${size === "fill" ? "min-h-0 flex-1 p-3" : "p-6"}`}
      >
        <div
          ref={box}
          data-slot="app-window"
          {...tuned(tuning)}
          className={`@container/app relative overflow-clip rounded-lg bg-background text-sm text-foreground shadow-xl ring-1 ring-input ${SIZE[size]}`}
        >
          <div className="h-full" inert={held > 0}>
            {children}
          </div>
          <div ref={setLayer} className="pointer-events-none absolute inset-0 z-40" />
          <output className="pointer-events-none absolute inset-x-0 bottom-0 z-50 flex justify-center p-4">
            {note === null ? null : (
              <span
                data-name="note"
                key={note.id}
                className="pointer-events-auto flex max-w-md motion-note items-center gap-3 rounded-lg border border-input bg-popover py-2 pr-2 pl-3 text-popover-foreground shadow-lg"
              >
                {note.text}
                <button
                  type="button"
                  aria-label="Close the note"
                  onClick={() => setNote(null)}
                  className="inline-flex size-6 shrink-0 items-center justify-center rounded-md hover:bg-accent"
                >
                  <XIcon aria-hidden className="size-3.5" />
                </button>
              </span>
            )}
          </output>
          {tip === null ? null : <TipLabel key={`${tip.label} ${tip.left} ${tip.top}`} tip={tip} />}
        </div>
      </div>
    </AppWindowContext>
  );
}

const TIP_SHIFT: Record<TipSide, string> = {
  right: "-translate-y-1/2",
  top: "-translate-x-1/2 -translate-y-full",
  bottom: "-translate-x-1/2",
};

/** The tip, moved sideways if it would leave the window. */
function TipLabel({ tip }: { tip: Tip }) {
  const keepInside = useCallback((label: HTMLSpanElement | null) => {
    const frame = label?.offsetParent?.getBoundingClientRect();
    if (label === null || frame === undefined) {
      return;
    }
    const at = label.getBoundingClientRect();
    const over = Math.max(0, at.right - frame.right + 4) - Math.max(0, frame.left + 4 - at.left);
    if (over !== 0) {
      label.style.marginLeft = `${-over}px`;
    }
  }, []);
  return (
    <span
      ref={keepInside}
      aria-hidden="true"
      className={`pointer-events-none absolute z-50 rounded-md border bg-popover px-2 py-1 text-xs whitespace-nowrap text-popover-foreground shadow-sm ${TIP_SHIFT[tip.side]}`}
      style={{ left: tip.left, top: tip.top }}
    >
      {tip.label}
    </span>
  );
}
