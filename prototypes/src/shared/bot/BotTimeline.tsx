// What happened to a bot and what it did, the newest first, on its own page.
import { useActivity } from "../activity";
import { capital } from "../format";
import { Moves } from "../motion/Moves";
import { EventIcon } from "../screens/EventTimeline";
import { Panel } from "../ui";
import { dayName, sentence } from "../world/events";
import type { Bot, FleetEvent } from "../world/types";
import { useWorld } from "../world/world";
import { useEventWords } from "./wording";

/** How many of its events a bot's page has. */
export const SHOWN = 10;

/** What a bot did by itself, on its own page: `is back online` reads `Back online`. */
function ownPhrase(phrase: string): string {
  return capital(phrase.replace(/^(?:is|was) /, ""));
}

export function BotTimeline({ bot, events }: { bot: Bot; events: readonly FleetEvent[] }) {
  const { More } = useActivity();
  return (
    <Panel name="timeline" title="Timeline" aside={<More bot={bot} />}>
      <EventList events={events} />
    </Panel>
  );
}

/** The timeline's lines alone. */
export function EventList({ events }: { events: readonly FleetEvent[] }) {
  const { world } = useWorld();
  const words = useEventWords();
  return (
    <>
      {events.length === 0 ? <p className="text-muted-foreground">Nothing happened yet.</p> : null}
      <Moves as="ol" className="flex flex-col gap-1.5">
        {events.map((event) => (
          <li
            data-name="event"
            key={event.id}
            data-key={event.id}
            className="flex items-start gap-2"
          >
            <EventIcon kind={event.kind} />
            <span className="min-w-0 flex-1">
              {event.who === null ? ownPhrase(words(event)) : sentence(event)}
            </span>
            <span className="shrink-0 font-mono text-xs leading-5 text-muted-foreground">
              {event.day === 0 ? event.time : `${dayName(event.day, world.clock)}, ${event.time}`}
            </span>
          </li>
        ))}
      </Moves>
    </>
  );
}
