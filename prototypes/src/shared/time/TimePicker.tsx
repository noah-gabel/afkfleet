// The one way a time of day is set (D3-3): two wheels, hour and minute, over 24 hours, and the time zone
// beside them. Each wheel can be scrolled, dragged, thrown, clicked, turned with the arrow keys and typed
// into, and goes round past its end. What's set counts once a wheel was left alone for a moment, so the
// numbers it passes on its way never do.
import { type KeyboardEvent, type PointerEvent, useCallback, useEffect, useRef } from "react";
import { ROW, ROWS, useWheel } from "../motion/useWheel";
import type { TimeOfDay } from "../world/schedule";
import { ZonePicker } from "./ZonePicker";

/** How long a wheel must be left alone before its number counts, in milliseconds. */
const COUNTS = 350;
/** The same after a digit: another one may follow. */
const TYPES = 900;
/** What a mouse's wheel gives for one notch, at least; a touchpad gives many small ones. */
const NOTCH = 60;
const PAD = 26;
/** A page that's being scrolled goes on when the pointer comes over a wheel. */
const SCROLLS = 250;
/** Less than this is a click and no drag, in pixels. */
const CLICK = 5;

export function TimePicker({
  value,
  label,
  onChange,
}: {
  value: TimeOfDay;
  /** What the time is for, for a screen reader: "The payout's time". */
  label: string;
  onChange: (value: TimeOfDay) => void;
}) {
  const minutes = useRef<HTMLDivElement>(null);
  const now = useRef(value);
  now.current = value;
  const set = useCallback(
    (more: Partial<TimeOfDay>) => {
      now.current = { ...now.current, ...more };
      onChange(now.current);
    },
    [onChange],
  );
  return (
    <fieldset
      data-name="time-picker"
      aria-label={label}
      className="flex min-w-0 flex-wrap items-center gap-x-4 gap-y-3"
    >
      <div className="flex items-center gap-1.5 rounded-lg border border-input bg-background p-1">
        <Wheel
          label="Hour"
          size={24}
          leap={6}
          value={value.hour}
          onChange={(hour) => set({ hour })}
          onDone={() => minutes.current?.focus()}
        />
        <span aria-hidden="true" className="font-mono text-lg font-semibold">
          :
        </span>
        <Wheel
          label="Minute"
          size={60}
          leap={10}
          value={value.minute}
          box={minutes}
          onChange={(minute) => set({ minute })}
        />
      </div>
      <ZonePicker zone={value.zone} onChange={(zone) => set({ zone })} />
    </fieldset>
  );
}

function Wheel({
  label,
  size,
  leap,
  value,
  box: given,
  onChange,
  onDone,
}: {
  label: string;
  size: number;
  /** How far Page Up and Page Down go. */
  leap: number;
  value: number;
  box?: React.RefObject<HTMLDivElement | null>;
  onChange: (value: number) => void;
  /** Two digits were typed, or a colon: on to the next one. */
  onDone?: () => void;
}) {
  const own = useRef<HTMLDivElement>(null);
  const box = given ?? own;
  const typed = useRef("");
  /** Whether the hand that has it took it while it was still going. */
  const caught = useRef(false);
  /** The number that will count, once it's left alone. */
  const waits = useRef<{ value: number; timer: number } | null>(null);
  const change = useRef(onChange);
  change.current = onChange;
  const count = useCallback(() => {
    const next = waits.current;
    waits.current = null;
    typed.current = "";
    if (next !== null) {
      window.clearTimeout(next.timer);
      change.current(next.value);
    }
  }, []);
  // Whoever closes the settings at once means what the wheel shows.
  useEffect(() => count, [count]);
  const { turn, goTo, take, drag, letGo } = useWheel(box, {
    size,
    value,
    onAim: (next) => {
      window.clearTimeout(waits.current?.timer);
      const timer = window.setTimeout(count, typed.current === "" ? COUNTS : TYPES);
      waits.current = { value: next, timer };
      box.current?.setAttribute("aria-valuenow", String(next));
      box.current?.setAttribute("aria-valuetext", String(next).padStart(2, "0"));
    },
  });

  // React can't be told that this listener keeps the page from scrolling, so it's put on by hand.
  useEffect(() => {
    const element = box.current;
    if (element === null) {
      return;
    }
    let left = 0;
    let outside = 0;
    const elsewhere = (event: WheelEvent) => {
      if (event.target instanceof Node && !element.contains(event.target)) {
        outside = event.timeStamp;
      }
    };
    const scroll = (event: WheelEvent) => {
      if (event.timeStamp - outside < SCROLLS || event.ctrlKey) {
        outside = event.ctrlKey ? outside : event.timeStamp;
        return;
      }
      event.preventDefault();
      const by = event.deltaMode === WheelEvent.DOM_DELTA_PIXEL ? event.deltaY : event.deltaY * 40;
      if (Math.abs(by) >= NOTCH) {
        left = 0;
        turn(Math.sign(by));
        return;
      }
      left += by;
      const rows = Math.trunc(left / PAD);
      if (rows !== 0) {
        left -= rows * PAD;
        turn(rows);
      }
    };
    window.addEventListener("wheel", elsewhere, { capture: true, passive: true });
    element.addEventListener("wheel", scroll, { passive: false });
    return () => {
      window.removeEventListener("wheel", elsewhere, { capture: true });
      element.removeEventListener("wheel", scroll);
    };
  }, [box, turn]);

  const type = (digit: string) => {
    const both = typed.current + digit;
    const isOver = both.length > 2 || Number(both) >= size;
    typed.current = isOver ? digit : both;
    goTo(Number(typed.current));
    // "7" can't be the beginning of another hour, and neither can two digits.
    if (typed.current.length === 2 || Number(typed.current) * 10 >= size) {
      count();
      onDone?.();
    }
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.ctrlKey || event.metaKey || event.altKey) {
      return;
    }
    if (/^\d$/.test(event.key)) {
      event.preventDefault();
      type(event.key);
      return;
    }
    const does: Record<string, () => void> = {
      ArrowUp: () => turn(1),
      ArrowDown: () => turn(-1),
      PageUp: () => turn(leap),
      PageDown: () => turn(-leap),
      Home: () => goTo(0),
      End: () => goTo(size - 1),
      Enter: count,
      ":": () => onDone?.(),
      ArrowRight: () => onDone?.(),
    };
    const what = does[event.key];
    if (what !== undefined) {
      event.preventDefault();
      typed.current = "";
      what();
    }
  };
  const onPointerDown = (event: PointerEvent<HTMLDivElement>) => {
    if (event.button !== 0) {
      return;
    }
    event.currentTarget.setPointerCapture(event.pointerId);
    typed.current = "";
    caught.current = take(event.clientY);
  };
  const onPointerUp = (event: PointerEvent<HTMLDivElement>) => {
    if (!event.currentTarget.hasPointerCapture(event.pointerId)) {
      return;
    }
    event.currentTarget.releasePointerCapture(event.pointerId);
    // A press that caught it on its way only stops it.
    if (letGo() < CLICK && !caught.current) {
      // A click on a number beside the middle one goes there.
      const { top, height } = event.currentTarget.getBoundingClientRect();
      const row = Math.round((event.clientY - top - height / 2) / ROW);
      if (row !== 0) {
        turn(row);
      }
    }
  };
  return (
    <div
      ref={box}
      role="spinbutton"
      tabIndex={0}
      data-name="time-wheel"
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={size - 1}
      aria-valuenow={value}
      aria-valuetext={String(value).padStart(2, "0")}
      onKeyDown={onKeyDown}
      onBlur={count}
      onPointerDown={onPointerDown}
      onPointerMove={(event) => drag(event.clientY)}
      onPointerUp={onPointerUp}
      onPointerCancel={onPointerUp}
      className="wheel-box relative w-14 cursor-grab touch-none overflow-hidden rounded-md select-none active:cursor-grabbing"
      style={{ height: ROW * (ROWS - 2) }}
    >
      {Array.from({ length: ROWS }, (_, row) => (
        <span
          // biome-ignore lint/suspicious/noArrayIndexKey: the rows are places, and their numbers change
          key={row}
          data-row={row}
          aria-hidden="true"
          className="absolute inset-x-0 flex items-center justify-center font-mono text-lg font-semibold tabular-nums"
          style={{ height: ROW, top: ((ROWS - 2) * ROW - ROW) / 2 }}
        />
      ))}
      <span
        aria-hidden="true"
        className="pointer-events-none absolute inset-x-0.5 -z-10 rounded-md bg-accent"
        style={{ height: ROW, top: ((ROWS - 2) * ROW - ROW) / 2 }}
      />
    </div>
  );
}
