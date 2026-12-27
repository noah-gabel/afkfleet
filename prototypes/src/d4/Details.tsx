// What there is to say about an item: its name, what's on it, its lore and its uses left, as the bot tells
// it. In a small box beside the slot that's pointed at or reached by the keys, or, where a layout has the
// room, in a place of its own beside the grid. A server's text is shown as text, whatever is in it.
import { HandIcon, XIcon } from "lucide-react";
import { type ReactNode, useLayoutEffect, useRef } from "react";
import { createPortal } from "react-dom";
import { useAppWindow } from "../frame/window";
import { ItemSlot } from "../shared/bot/Inventory";
import { capital, count } from "../shared/format";
import { Button, cx } from "../shared/ui";
import { placeOf, WORN_FROM } from "../shared/world/facts";
import type { Told } from "./told";

/** Why a slot's item isn't certain, in a line; null while it is. */
export function uncertainWords({ at, is }: Told, isChestOpen: boolean): string | null {
  if (is === "known") {
    return null;
  }
  if (is === "never") {
    return "Not known yet.";
  }
  return isChestOpen && at >= WORN_FROM
    ? "Not known while a chest is open. This is what it had."
    : "Not known right now. This is what it had.";
}

export function Details({
  told,
  isChestOpen,
  actions,
}: {
  told: Told;
  isChestOpen: boolean;
  actions?: ReactNode;
}) {
  const { item, at } = told;
  const uncertain = uncertainWords(told, isChestOpen);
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
        <p className={cx("font-semibold break-words", item.title !== undefined && "italic")}>
          {item.title ?? item.name}
        </p>
        <p className="text-note text-muted-foreground">
          {item.title === undefined ? "" : `${item.name} · `}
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

/** How far the box stands from its slot, and from the window's edge. */
const GAP = 8;
const EDGE = 6;

/**
 * The box beside its slot, never over it: at the right, at the left where there's no room, and always inside
 * the window. Only a pinned one can be pressed; the others let the pointer through.
 */
export function ItemTip({
  told,
  isChestOpen,
  anchor,
  pinned,
  children,
}: {
  told: Told;
  isChestOpen: boolean;
  /** The slot, looked up each time: a grid may draw it anew. */
  anchor: () => Element | null;
  pinned: boolean;
  children?: ReactNode;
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
          data-pinned={pinned}
          // Read out where the slot is reached; this one is only seen, until it's pinned.
          aria-hidden={pinned ? undefined : true}
          className={cx(
            "absolute w-max max-w-60 surface-float px-3 py-2 text-sm",
            pinned ? "pointer-events-auto" : "pointer-events-none",
          )}
        >
          <Details told={told} isChestOpen={isChestOpen} actions={children} />
        </div>,
        layer,
      );
}

/** The item's picture, large, for the place beside a grid. */
export const BigItem = ({ told }: { told: Told }) => <ItemSlot item={told.item} big />;
