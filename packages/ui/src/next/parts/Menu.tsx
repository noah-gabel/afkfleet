// A button that opens a short list of things to do or to pick from. It's a button that shows a list, not an
// ARIA menu: Tab goes through the entries as through any buttons, and so do the arrow keys.
import { type KeyboardEvent, type ReactNode, useId, useRef, useState } from "react";

import { Button } from "./Button";
import { type Align, Float } from "./Float";

export interface MenuItem {
  readonly key: string;
  readonly label: ReactNode;
  /** It's the one that holds now. */
  readonly isCurrent?: boolean;
  readonly onChoose: () => void;
}

export function Menu({
  label,
  trigger,
  items,
  align = "left",
  variant = "outline",
  size = "default",
}: {
  /** What the button is called, where `trigger` is only a picture. */
  label?: string;
  /** What's on the button. */
  trigger: ReactNode;
  items: readonly MenuItem[];
  align?: Align;
  variant?: "outline" | "ghost";
  size?: "default" | "sm" | "icon" | "icon-sm";
}) {
  const [isOpen, setOpen] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  const list = useRef<HTMLUListElement>(null);
  const id = useId();
  const onArrow = (event: KeyboardEvent) => {
    const entries = [...(list.current?.querySelectorAll("button") ?? [])];
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (step === undefined || entries.length === 0) {
      return;
    }
    event.preventDefault();
    const now = entries.indexOf(document.activeElement as HTMLButtonElement);
    // From the button itself, down leads to the first and up to the last.
    const next = now === -1 && step === -1 ? entries.length - 1 : now + step;
    entries[(next + entries.length) % entries.length]?.focus();
  };
  return (
    <>
      <Button
        ref={button}
        variant={variant}
        size={size}
        aria-label={label}
        aria-expanded={isOpen}
        aria-controls={isOpen ? id : undefined}
        onClick={() => setOpen(!isOpen)}
        onKeyDown={onArrow}
      >
        {trigger}
      </Button>
      {isOpen ? (
        <Float
          id={id}
          control={button}
          onClose={() => setOpen(false)}
          align={align}
          className="min-w-44 p-1"
        >
          <ul ref={list} className="flex flex-col gap-0.5">
            {items.map((item) => (
              <li key={item.key}>
                <button
                  type="button"
                  aria-current={item.isCurrent === true ? "true" : undefined}
                  onKeyDown={onArrow}
                  onClick={() => {
                    setOpen(false);
                    // First, so that a window this opens comes from the menu's button and goes back to it.
                    button.current?.focus();
                    item.onChoose();
                  }}
                  className="flex w-full items-center gap-2 rounded-md px-2.5 py-1.5 text-left whitespace-nowrap [--focus-offset:-2px] hover:bg-accent aria-[current=true]:font-semibold"
                >
                  {item.label}
                </button>
              </li>
            ))}
          </ul>
        </Float>
      ) : null}
    </>
  );
}
