// The app's window: a box of exactly the chosen size, in which the whole app renders and scrolls. It's
// a container (`@container/app`), so the app reacts to the box's width and never to the browser's.
import { XIcon } from "lucide-react";
import {
  type ReactNode,
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { arrive, leaveBehind } from "../shared/motion/acts";
import type { MovesId } from "../shared/motion/styles";
import { cx } from "../shared/ui";
import { type AlternativeId, AlternativesContext } from "./alternatives";
import type { WindowSize } from "./choices";
import type { LookId } from "./looks";
import { type Tuning, tuned } from "./tuning";
import { AppWindowContext, type AppWindowTools, type TipSide } from "./window";

const SIZE: Record<WindowSize, string> = {
  "800": "m-auto h-[600px] w-[800px] shrink-0",
  "1100": "m-auto h-[720px] w-[1100px] shrink-0",
  fill: "min-h-[25rem] min-w-[30rem] flex-1",
};

/** Below this width the window is compact: where the bots' column folds too. Nobody chooses it (D2-4). */
const ROOMY_FROM = 960;

/** The element around the window that has the look and nothing of the tuning: what's recoloured starts there. */
export const DESIGNED_SLOT = "designed";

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
  look,
  moves,
  tuning,
  alternatives,
  slow,
  children,
}: {
  size: WindowSize;
  look: LookId;
  moves: MovesId;
  tuning: Tuning;
  alternatives: readonly AlternativeId[];
  /** How many times slower than set every motion goes, to look at it. */
  slow: number;
  children: ReactNode;
}) {
  const box = useRef<HTMLDivElement>(null);
  const [compact, setCompact] = useState(size === "800");
  useLayoutEffect(() => {
    const element = box.current;
    if (element === null) {
      return;
    }
    const watch = new ResizeObserver(([entry]) => {
      if (entry !== undefined) {
        setCompact(entry.contentRect.width < ROOMY_FROM);
      }
    });
    watch.observe(element);
    return () => watch.disconnect();
  }, []);
  const [layer, setLayer] = useState<HTMLDivElement | null>(null);
  const [tip, setTip] = useState<Tip | null>(null);
  const [note, setNote] = useState<{
    text: string;
    id: number;
    /** What it's to stand over, and where that is; null at the window's bottom. */
    over: "stream" | undefined;
    top: number | null;
  } | null>(null);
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
          : // Not the one of a screen that's just fading out.
            box.current?.querySelector<HTMLElement>("h1[tabindex]:not([data-ghost] *)");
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

  /** D5: in the chat's room the window's bottom is where somebody types. */
  const topOf = useCallback((over: "stream" | undefined): number | null => {
    const stream = over === undefined ? null : box.current?.querySelector(`[data-name="${over}"]`);
    return stream == null || box.current === null
      ? null
      : stream.getBoundingClientRect().top - box.current.getBoundingClientRect().top;
  }, []);
  const say = useCallback(
    (text: string, over?: "stream") =>
      setNote((now) => ({ text, id: (now?.id ?? 0) + 1, over, top: topOf(over) })),
    [topOf],
  );
  // Said where the chat wasn't there yet, such as on the screen of its rules: it goes along to the chat.
  useEffect(() => {
    if (note?.over === undefined || note.top !== null || box.current === null) {
      return;
    }
    let timer = 0;
    const watch = new MutationObserver(() => {
      if (timer === 0 && topOf(note.over) !== null) {
        // Once the screen stands.
        timer = window.setTimeout(() => setNote({ ...note, top: topOf(note.over) }), 300);
      }
    });
    watch.observe(box.current, { childList: true, subtree: true });
    return () => {
      watch.disconnect();
      window.clearTimeout(timer);
    };
  }, [note, topOf]);
  useEffect(() => {
    if (note === null) {
      return;
    }
    const timer = window.setTimeout(() => setNote(null), NOTE_MS);
    return () => window.clearTimeout(timer);
  }, [note]);

  const tools = useMemo<AppWindowTools>(
    () => ({ layer, stage: null, compact, hold, showTip, hideTip, note: say }),
    [layer, compact, hold, showTip, hideTip, say],
  );

  return (
    <AppWindowContext value={tools}>
      <div
        data-slot={DESIGNED_SLOT}
        data-look={look}
        className={`flex min-w-full ${size === "fill" ? "min-h-0 flex-1 p-3" : "p-6"}`}
      >
        <div
          ref={box}
          data-slot="app-window"
          {...tuned(look, moves, tuning, slow)}
          data-density={compact ? "compact" : "roomy"}
          data-alt={alternatives.join(" ")}
          className={`@container/app relative overflow-clip rounded-[4px] bg-background text-sm text-foreground shadow-xl ring-1 ring-input ${SIZE[size]}`}
        >
          <AlternativesContext value={alternatives}>
            <div className="h-full" inert={held > 0}>
              {children}
            </div>
          </AlternativesContext>
          <div ref={setLayer} className="pointer-events-none absolute inset-0 z-40" />
          <output
            className={cx(
              "pointer-events-none absolute inset-x-0 z-50 flex justify-center",
              note?.top == null ? "bottom-0 p-4" : "p-2",
            )}
            style={note?.top == null ? undefined : { top: note.top }}
          >
            {note === null ? null : (
              <Note
                key={note.id}
                text={note.text}
                from={note.top === null ? 24 : -24}
                onClose={() => setNote(null)}
              />
            )}
          </output>
          {tip === null ? null : <TipLabel key={`${tip.label} ${tip.left} ${tip.top}`} tip={tip} />}
        </div>
      </div>
    </AppWindowContext>
  );
}

/** What the app says for a moment. */
function Note({ text, from, onClose }: { text: string; from: number; onClose: () => void }) {
  const box = useRef<HTMLSpanElement>(null);
  useLayoutEffect(() => {
    const element = box.current;
    if (element === null) {
      return;
    }
    arrive(element, { way: { x: 0, y: from } });
    return () => leaveBehind(element, { way: { x: 0, y: from } });
  }, [from]);
  return (
    <span
      ref={box}
      data-name="note"
      className="pointer-events-auto flex max-w-md items-center gap-3 surface-float py-2 pr-2 pl-3"
    >
      {text}
      <button
        type="button"
        aria-label="Close the note"
        onClick={onClose}
        className="inline-flex size-6 shrink-0 items-center justify-center rounded-lg hover:bg-accent"
      >
        <XIcon aria-hidden className="size-3.5" />
      </button>
    </span>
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
      className={`pointer-events-none absolute z-50 w-max max-w-72 surface-float px-2 py-1 text-xs break-words ${TIP_SHIFT[tip.side]}`}
      style={{ left: tip.left, top: tip.top }}
    >
      {tip.label}
    </span>
  );
}
