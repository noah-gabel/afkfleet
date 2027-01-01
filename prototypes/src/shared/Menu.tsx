// A small list that opens from a control: the sidebar's user, the board's server switcher. It's a
// disclosure, not an ARIA menu: Tab goes through its buttons, Escape closes it. It grows out of its
// control and shrinks back into it.
import { type ReactNode, useEffect, useId, useRef, useState } from "react";
import { leaves } from "../frame/window";
import { useGrowth } from "./motion/useGrowth";
import { cx } from "./ui";

export interface MenuItem {
  key: string;
  label: ReactNode;
  current: boolean;
  onChoose: () => void;
}

export function Menu({
  name,
  label,
  trigger,
  items,
  side,
  align = "left",
  className,
  triggerClassName,
}: {
  /** What the control is called (`data-name`); its list is `menu`. */
  name: string;
  /** The control's name, where `trigger` doesn't say it. */
  label: string;
  trigger: ReactNode;
  items: readonly MenuItem[];
  side: "above" | "below";
  /** Which edge of its control the list keeps to. */
  align?: "left" | "right";
  className?: string;
  triggerClassName: string;
}) {
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const listId = useId();
  const list = useGrowth<HTMLUListElement>("menu", button);
  useEffect(() => {
    if (!open) {
      return;
    }
    const leave = (event: Event) => {
      if (leaves(event, box.current)) {
        setOpen(false);
      }
    };
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        setOpen(false);
        button.current?.focus();
      }
    };
    document.addEventListener("pointerdown", leave);
    document.addEventListener("focusin", leave);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("pointerdown", leave);
      document.removeEventListener("focusin", leave);
      document.removeEventListener("keydown", onKey);
    };
  }, [open]);
  return (
    <div ref={box} className={cx("relative", className)}>
      <button
        ref={button}
        type="button"
        data-name={name}
        aria-label={label}
        aria-expanded={open}
        aria-controls={open ? listId : undefined}
        onClick={() => setOpen(!open)}
        className={triggerClassName}
      >
        {trigger}
      </button>
      {open ? (
        <ul
          ref={list}
          id={listId}
          data-name="menu"
          className={cx(
            "absolute z-30 flex min-w-44 flex-col gap-0.5 surface-float p-1 text-sm font-normal",
            align === "left" ? "left-0" : "right-0",
            side === "above" ? "bottom-full mb-1" : "top-full mt-1",
          )}
        >
          {items.map((item) => (
            <li key={item.key}>
              <button
                type="button"
                aria-current={item.current ? "true" : undefined}
                onClick={() => {
                  setOpen(false);
                  button.current?.focus();
                  item.onChoose();
                }}
                className="flex w-full items-center gap-2 rounded-md px-2.5 py-1.5 text-left whitespace-nowrap hover:bg-accent aria-[current=true]:font-semibold aria-[current=true]:text-chosen"
              >
                {item.label}
              </button>
            </li>
          ))}
        </ul>
      ) : null}
    </div>
  );
}
