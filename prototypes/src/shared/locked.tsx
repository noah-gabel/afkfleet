// D7: while somebody plays as a bot nothing of it can be changed here. What could change it stays where it is,
// looks as if it's off, and says why at a press, with the pointer as with the keys: it isn't taken away, since
// a page mustn't move under somebody's hand when another one begins to play. In the other topics it does
// nothing.
import {
  type FormEvent,
  type KeyboardEvent,
  type MouseEvent,
  type ReactNode,
  useLayoutEffect,
  useRef,
} from "react";
import { useManages } from "../frame/rights";
import { useViewSwitches } from "../frame/view";
import { useAppWindow } from "../frame/window";
import type { Bot } from "./world/types";
import { useWorld } from "./world/world";

/** Why nothing of `bot` can be changed now; null if it can, and always outside D7. */
export function useLocked(bot: Bot): string | null {
  const { world } = useWorld();
  return world.view === null || bot.state !== "taken"
    ? null
    : bot.playedBy === undefined
      ? `You're playing as ${bot.name}. Nothing of it can be changed here until you give it back.`
      : `${bot.playedBy} plays as ${bot.name}. Nothing of it can be changed here until ${bot.playedBy} gives it back.`;
}

/** Why the person may not stop or restart `bot` now: somebody else plays as it. Null if they may. */
export function useRefusedMeanwhile(bot: Bot, what: "stop" | "restart"): string | null {
  const { world } = useWorld();
  const manages = useManages()(bot);
  const { stop, restart } = useViewSwitches();
  const isOpen = (what === "stop" ? stop : restart) === "control";
  return world.view === null || manages || isOpen || bot.state !== "taken"
    ? null
    : `${bot.playedBy ?? "Somebody"} plays as ${bot.name}. To ${what} it meanwhile you need Manage. ${bot.sharedBy ?? "Its owner"} can give it to you.`;
}

/** The same in a few words, at the title of what's locked: its row is there anyway, so nothing moves. */
export function LockedNote({ bot }: { bot: Bot }) {
  return useLocked(bot) === null ? null : (
    <span data-name="locked-note" className="text-note text-muted-foreground">
      {bot.playedBy === undefined ? "Not while you play" : `Not while ${bot.playedBy} plays`}
    </span>
  );
}

const CONTROLS = "button, input, select, textarea, [role=button], [role=switch]";
/** Marked by this, and not by the control itself: only those are unmarked again. */
const MARK = "data-was-open";

export function Locked({
  bot,
  className,
  children,
}: {
  bot: Bot;
  className?: string;
  children: ReactNode;
}) {
  const why = useLocked(bot);
  const { note } = useAppWindow();
  const box = useRef<HTMLDivElement>(null);
  // After every change of what's inside: a control that has just come is locked as well.
  useLayoutEffect(() => {
    for (const control of box.current?.querySelectorAll(CONTROLS) ?? []) {
      if (why !== null && !control.hasAttribute("aria-disabled")) {
        control.setAttribute("aria-disabled", "true");
        control.setAttribute(MARK, "");
      } else if (why === null && control.hasAttribute(MARK)) {
        control.removeAttribute("aria-disabled");
        control.removeAttribute(MARK);
      }
    }
  });
  const stop = (event: MouseEvent | FormEvent | KeyboardEvent) => {
    if (why !== null && event.target instanceof Element && event.target.closest(CONTROLS)) {
      event.preventDefault();
      event.stopPropagation();
      note(why);
    }
  };
  return (
    <div
      ref={box}
      data-locked={why !== null || undefined}
      title={why ?? undefined}
      className={className}
      onClickCapture={stop}
      onBeforeInputCapture={stop}
      onKeyDownCapture={(event) => {
        // A slider and a list are changed by the arrows, without a click.
        if (
          event.target instanceof Element &&
          event.target.matches("select, input[type=range], [role=slider]") &&
          event.key !== "Tab"
        ) {
          stop(event);
        }
      }}
      onMouseDownCapture={(event) => {
        if (event.target instanceof Element && event.target.closest("select, input")) {
          stop(event);
        }
      }}
    >
      {children}
    </div>
  );
}
