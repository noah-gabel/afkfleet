// "Pause updates": while it's on, a list that goes on by itself stands still, so a person can read it,
// and what comes meanwhile is only counted. Switched off, all of it comes in at once (D2-7).
import { useId, useState } from "react";
import { count } from "./format";
import { Switch } from "./ui";
import type { Bot, ChatLine, FleetEvent, World } from "./world/types";
import { useWorld } from "./world/world";

const DAY = 24 * 3_600;

/** What was there when the updates were paused. */
type Held = Pick<World, "clock" | "nextId" | "events"> & { chat: readonly ChatLine[] };

/** How many of the server's lines for sales in `line` came after those `before` had. */
function moreSales(line: ChatLine, before: readonly ChatLine[]): number {
  const known = before.find((one) => one.many?.from === line.many?.from)?.many?.lines.length ?? 0;
  return Math.max(0, (line.many?.lines.length ?? 0) - known);
}

/**
 * The events `isShown` lets through, and the chat of `bot` if there's one, as they're shown: as they are,
 * or as they were when the person paused them. What the person says themselves is shown at once either way.
 */
export function useUpdates(bot: Bot | null, isShown: (event: FleetEvent) => boolean) {
  const { world } = useWorld();
  const [held, setHeld] = useState<Held | null>(null);
  const chat = bot?.chat ?? [];
  const isOwn = (line: ChatLine) => line.from !== null && line.from === bot?.name;
  const setPaused = (on: boolean) =>
    setHeld(on ? { clock: world.clock, nextId: world.nextId, events: world.events, chat } : null);
  if (held === null) {
    return {
      events: world.events.filter(isShown),
      chat,
      clock: world.clock,
      isPaused: false,
      fresh: 0,
      setPaused,
    };
  }
  const isNew = ({ id }: { id: number }) => id >= held.nextId;
  // Yesterday's stay yesterday's when a day goes by meanwhile.
  const days = Math.floor(world.clock / DAY) - Math.floor(held.clock / DAY);
  return {
    events: held.events.filter(isShown).map((event) => ({ ...event, day: event.day + days })),
    chat: [...held.chat, ...chat.filter((line) => isNew(line) && isOwn(line))],
    /** The time these are of. */
    clock: held.clock,
    isPaused: true,
    fresh:
      world.events.filter((event) => isNew(event) && isShown(event)).length +
      chat.reduce(
        (sum, line) =>
          sum +
          (line.many !== undefined
            ? moreSales(line, held.chat)
            : Number(isNew(line) && !isOwn(line))),
        0,
      ),
    setPaused,
  };
}

/** The control, with how much came meanwhile beside it. */
export function PauseUpdates({
  paused: { isPaused, fresh, setPaused },
  className = "",
}: {
  paused: Pick<ReturnType<typeof useUpdates>, "isPaused" | "fresh" | "setPaused">;
  className?: string;
}) {
  const id = useId();
  return (
    <div
      data-name="pause-updates"
      data-key="pause-updates"
      className={`flex min-h-7 items-center gap-2 ${className}`}
    >
      <Switch id={id} label="Pause updates" on={isPaused} onChange={setPaused} />
      <label htmlFor={id} className="text-note">
        Pause updates
      </label>
      {isPaused && fresh > 0 ? (
        <span data-name="new-count" className="text-note font-semibold tone-info tone-word">
          {count(fresh)} new
        </span>
      ) : null}
    </div>
  );
}
