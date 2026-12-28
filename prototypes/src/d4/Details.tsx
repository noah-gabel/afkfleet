// What there is to say about an item: its kind, the name somebody gave it, what's on it, its lore and its uses
// left, as the bot tells it. In a small box beside the slot that's pointed at or reached by the keys, or,
// where a layout has the room, in a place of its own beside the grid. A given name and the lore are a
// player's or a server's text: the kind comes first, and theirs stands under it, in quotation marks and as
// text, whatever is in it. In the same place the page asks before it takes something off the bot (D2-7).
import { HandIcon, XIcon } from "lucide-react";
import { type ReactNode, useEffect, useLayoutEffect, useRef } from "react";
import { createPortal } from "react-dom";
import { useAppWindow } from "../frame/window";
import { capital, count } from "../shared/format";
import { Button, cx } from "../shared/ui";
import { inside, itOrThem, OFFHAND, placeOf, WORN_FROM } from "../shared/world/facts";
import type { Bot, Item } from "../shared/world/types";
import type { BotTold, Told } from "./told";

/**
 * Why a slot's item isn't certain, in a line; null while it is. A menu that opened just now is no reason yet:
 * a bot that sells opens one every few seconds.
 */
export function uncertainWords({ at, is, item }: Told, menu: BotTold["menu"]): string | null {
  if (is === "known" || (menu === "just" && at >= WORN_FROM)) {
    return null;
  }
  if (is === "never") {
    return "Not known yet.";
  }
  const had = item === null ? "It was empty." : "This is what it had.";
  return menu === "open" && at >= WORN_FROM
    ? `Not known while it has a menu open. ${had}`
    : `Not known right now. ${had}`;
}

export function Details({
  told,
  menu,
  actions,
}: {
  told: Told;
  menu: BotTold["menu"];
  actions?: ReactNode;
}) {
  const { item, at } = told;
  const uncertain = uncertainWords(told, menu);
  if (item === null) {
    return (
      <p className="text-note text-muted-foreground">
        {uncertain ?? `${capital(placeOf(at))} is empty.`}
      </p>
    );
  }
  const { uses, enchantments = [], lore = [] } = item;
  return (
    <div data-name="item-details" className="flex flex-col gap-1.5">
      <div className="flex flex-col">
        <p className="font-semibold break-words">{item.name}</p>
        {item.title === undefined ? null : (
          <p data-name="given-name" className="break-words italic">
            “{item.title}”
          </p>
        )}
        <p className="text-note text-muted-foreground">
          {item.count === 1 ? "" : `${count(item.count)} · `}
          {placeOf(at)}
        </p>
      </div>
      {enchantments.length === 0 ? null : (
        <ul data-name="item-enchantments" className="text-note text-chosen">
          {enchantments.map((one) => (
            <li key={one}>{one}</li>
          ))}
        </ul>
      )}
      {lore.length === 0 ? null : (
        <div data-name="item-lore" className="text-note text-muted-foreground italic">
          {lore.map((line) => (
            <p key={line} className="break-words">
              {line}
            </p>
          ))}
        </div>
      )}
      {uses === undefined ? null : (
        <p data-name="item-uses" className="text-note">
          {count(uses.left)} of {count(uses.most)} uses left
        </p>
      )}
      {uncertain === null ? null : (
        <p data-name="item-uncertain" className="text-note text-muted-foreground">
          {uncertain}
        </p>
      )}
      {actions}
    </div>
  );
}

/** What a pinned item offers: to move it without dragging, and to let it go. */
export function PinnedActions({
  onMove,
  onClose,
}: {
  /** Null where the person can't move it now. */
  onMove: (() => void) | null;
  onClose: () => void;
}) {
  return (
    <div className="flex items-center gap-1.5 pt-0.5">
      {onMove === null ? null : (
        <Button data-name="move-item" variant="outline" size="sm" onClick={onMove}>
          <HandIcon aria-hidden />
          Move it
        </Button>
      )}
      <Button data-name="unpin-item" variant="ghost" size="sm" onClick={onClose}>
        <XIcon aria-hidden />
        Close
      </Button>
    </div>
  );
}

/**
 * Before one of the five worn slots is emptied: what comes off, and what that means. The focus goes to the
 * answer that changes nothing, and Escape is that answer.
 */
export function WornQuestion({
  bot,
  item,
  at,
  onYes,
  onNo,
}: {
  bot: Bot;
  /** What `bot` wears in the slot `at`. */
  item: Item;
  at: number;
  onYes: () => void;
  onNo: () => void;
}) {
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    box.current
      ?.querySelector<HTMLElement>('[data-name="leave-it-on"]')
      ?.focus({ preventScroll: true });
  }, []);
  const isInHand = at === OFFHAND;
  return (
    // biome-ignore lint/a11y/useSemanticElements: a fieldset is for a form's fields
    <div
      ref={box}
      role="group"
      aria-label="Before it's moved"
      data-name="worn-question"
      className="flex flex-col gap-2"
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          // Only this: what lies around the grid stays open.
          event.preventDefault();
          event.stopPropagation();
          onNo();
        }
      }}
    >
      <p>
        <span className="font-semibold">
          {isInHand
            ? `Take ${inside(item)} out of its offhand?`
            : `Take off its ${item.name.toLowerCase()}?`}
        </span>{" "}
        {bot.name} {isInHand ? "may die" : "dies"} sooner without {itOrThem(item)}.
      </p>
      <div className="flex flex-wrap items-center gap-1.5">
        <Button data-name="take-it-off" variant="outline" size="sm" onClick={onYes}>
          {isInHand ? "Take out" : "Take off"}
        </Button>
        <Button data-name="leave-it-on" variant="ghost" size="sm" onClick={onNo}>
          {isInHand ? "Leave in" : "Leave on"}
        </Button>
      </div>
    </div>
  );
}

/** How far the box stands from its slot, and from the window's edge. */
const GAP = 8;
const EDGE = 6;

/**
 * The box beside its slot, never over it: at the right, at the left where there's no room, and always inside
 * the window. Only one that stays can be pressed; the others let the pointer through.
 */
export function SlotBox({
  anchor,
  stays,
  children,
}: {
  /** The slot, looked up each time: a grid may draw it anew. */
  anchor: () => Element | null;
  stays: boolean;
  children: ReactNode;
}) {
  const { layer } = useAppWindow();
  const box = useRef<HTMLDivElement>(null);
  const find = useRef(anchor);
  find.current = anchor;
  useLayoutEffect(() => {
    const element = box.current;
    if (element === null || layer === null) {
      return;
    }
    const place = () => {
      const [slot, frame] = [
        find.current()?.getBoundingClientRect(),
        layer.getBoundingClientRect(),
      ];
      if (slot === undefined) {
        return;
      }
      const { offsetWidth: wide, offsetHeight: tall } = element;
      const right = slot.right - frame.left + GAP;
      const left = slot.left - frame.left - GAP - wide;
      const x = right + wide + EDGE <= frame.width ? right : Math.max(EDGE, left);
      const y = Math.min(slot.top - frame.top, frame.height - tall - EDGE);
      element.style.left = `${x}px`;
      element.style.top = `${Math.max(EDGE, y)}px`;
    };
    place();
    const watch = new ResizeObserver(place);
    watch.observe(element);
    window.addEventListener("scroll", place, true);
    return () => {
      watch.disconnect();
      window.removeEventListener("scroll", place, true);
    };
  });
  return layer === null
    ? null
    : createPortal(
        <div
          ref={box}
          data-name="item-tip"
          data-pinned={stays}
          // Read out where the slot is reached; this one is only seen, until it's pinned: then all of it is
          // read, the lore too.
          aria-hidden={stays ? undefined : true}
          role={stays ? "status" : undefined}
          className={cx(
            "absolute w-max max-w-60 surface-float px-3 py-2 text-sm",
            stays ? "pointer-events-auto" : "pointer-events-none",
          )}
        >
          {children}
        </div>,
        layer,
      );
}
