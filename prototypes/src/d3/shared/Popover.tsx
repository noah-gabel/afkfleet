// A small box that opens from a control in a sentence and fills what stands there. It's in the page's
// flow of focus: it takes the focus when it opens and gives it back when it closes. Leaving it in any way
// keeps what was typed, unless that isn't valid.
import {
  type KeyboardEvent,
  type ReactNode,
  useCallback,
  useEffect,
  useRef,
  useState,
} from "react";
import { leaves } from "../../frame/window";
import { growIn, growOut, takeOver } from "../../shared/motion/grow";
import { cx } from "../../shared/ui";

export function Popover({
  label,
  title,
  trigger,
  triggerClassName,
  children,
}: {
  /** The control's name: what it holds, and what's in it now. */
  label: string;
  /** What the box asks. */
  title: string;
  trigger: ReactNode;
  triggerClassName: string;
  /** Gets the way to close the box. */
  children: (close: () => void) => ReactNode;
}) {
  const [open, setOpen] = useState(false);
  const around = useRef<HTMLSpanElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const close = useCallback((focus: boolean) => {
    // A field hands on what was typed when it's left, and this leaves it.
    if (
      document.activeElement instanceof HTMLElement &&
      around.current?.contains(document.activeElement) === true
    ) {
      document.activeElement.blur();
    }
    setOpen(false);
    if (focus) {
      button.current?.focus();
    }
  }, []);
  useEffect(() => {
    if (!open) {
      return;
    }
    const leave = (event: Event) => {
      if (leaves(event, around.current)) {
        close(false);
      }
    };
    document.addEventListener("pointerdown", leave);
    document.addEventListener("focusin", leave);
    return () => {
      document.removeEventListener("pointerdown", leave);
      document.removeEventListener("focusin", leave);
    };
  }, [open, close]);
  // Into view, and never over the window's edge.
  const place = useCallback((box: HTMLSpanElement | null) => {
    const frame = box?.closest("main")?.getBoundingClientRect();
    if (box === null || frame === undefined) {
      return;
    }
    const over = box.getBoundingClientRect().right - (frame.right - 12);
    if (over > 0) {
      box.style.left = `${-over}px`;
    }
    box.scrollIntoView({ block: "nearest" });
    // Once it stands where it stays: it grows out of the blank, and shrinks back into it.
    growIn(box, null, button.current, "small", takeOver("blank-window", box)?.seen);
    (box.querySelector<HTMLElement>("input") ?? box).focus({ preventScroll: true });
    return () =>
      growOut({
        name: "blank-window",
        around: box,
        panel: box,
        behind: null,
        source: button.current,
        time: "small",
      });
  }, []);
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === "Escape") {
      event.preventDefault();
      close(true);
    }
    if (
      event.key === "Enter" &&
      event.target instanceof HTMLInputElement &&
      event.target.getAttribute("aria-invalid") !== "true"
    ) {
      event.preventDefault();
      close(true);
    }
  };
  return (
    <span ref={around} className="relative inline-block max-w-full align-baseline">
      <button
        ref={button}
        type="button"
        data-name="line-blank"
        aria-label={label}
        aria-haspopup="dialog"
        aria-expanded={open}
        onClick={() => (open ? close(true) : setOpen(true))}
        className={triggerClassName}
      >
        {trigger}
      </button>
      {open ? (
        <span
          ref={place}
          role="dialog"
          data-name="blank-window"
          aria-label={title}
          tabIndex={-1}
          onKeyDown={onKeyDown}
          className={cx(
            "absolute top-full left-0 z-30 mt-1.5 flex w-88 max-w-[80vw] flex-col gap-3 surface-float p-3 text-left text-sm font-normal outline-none",
          )}
        >
          {children(() => close(true))}
        </span>
      ) : null}
    </span>
  );
}
