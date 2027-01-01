// "Pause updates": while it's on, a list that goes on by itself stands still, so a person can read it,
// and what comes meanwhile is only counted. Switched off, all of it comes in at once (D2-7).
import { useId, useState } from "react";
import { count } from "./format";
import { Switch } from "./ui";
import type { FleetEvent, World } from "./world/types";
import { useWorld } from "./world/world";

const DAY = 24 * 3_600;

/** What was there when the updates were paused. */
type Held = Pick<World, "clock" | "nextId" | "events">;

/** The events `isShown` lets through: as they are, or as they were when the person paused them. */
export function useUpdates(isShown: (event: FleetEvent) => boolean) {
  const { world } = useWorld();
  const [held, setHeld] = useState<Held | null>(null);
  const setPaused = (on: boolean) =>
    setHeld(on ? { clock: world.clock, nextId: world.nextId, events: world.events } : null);
  if (held === null) {
    return {
      events: world.events.filter(isShown),
      isPaused: false,
      fresh: 0,
      setPaused,
    };
  }
  // Yesterday's stay yesterday's when a day goes by meanwhile.
  const days = Math.floor(world.clock / DAY) - Math.floor(held.clock / DAY);
  return {
    events: held.events.filter(isShown).map((event) => ({ ...event, day: event.day + days })),
    isPaused: true,
    fresh: world.events.filter((event) => event.id >= held.nextId && isShown(event)).length,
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
