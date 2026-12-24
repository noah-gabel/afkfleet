// What happened, as a timeline: grouped by day, an icon for each kind, one plain sentence for each
// event. The audit log and the board's activity are the same list with other events, and the filters
// are the audit log's.
import {
  BotIcon,
  CodeXmlIcon,
  CoinsIcon,
  CpuIcon,
  KeyRoundIcon,
  LogInIcon,
  type LucideIcon,
  PackageIcon,
  PlugZapIcon,
  ServerIcon,
  Share2Icon,
  UsersRoundIcon,
  WalletIcon,
  WorkflowIcon,
} from "lucide-react";
import { useActivity } from "../activity";
import { useEventWords } from "../bot/wording";
import { plural } from "../format";
import { Moves } from "../motion/Moves";
import { PauseUpdates, useUpdates } from "../pause";
import { useKept, useShell } from "../shell";
import { Button, Select } from "../ui";
import { dayName } from "../world/events";
import type { EventKind, FleetEvent } from "../world/types";
import { useWorld } from "../world/world";

const KINDS: Record<EventKind, { name: string; icon: LucideIcon }> = {
  bot: { name: "Bots", icon: BotIcon },
  job: { name: "Jobs", icon: WorkflowIcon },
  sale: { name: "Sales", icon: CoinsIcon },
  payout: { name: "Payouts", icon: WalletIcon },
  connection: { name: "Connections", icon: PlugZapIcon },
  account: { name: "Accounts", icon: KeyRoundIcon },
  access: { name: "Sharing", icon: Share2Icon },
  people: { name: "People", icon: UsersRoundIcon },
  server: { name: "Servers", icon: ServerIcon },
  preset: { name: "Presets", icon: PackageIcon },
  agent: { name: "Agents", icon: CpuIcon },
  script: { name: "Scripts", icon: CodeXmlIcon },
  "sign-in": { name: "Sign-ins", icon: LogInIcon },
};

/** An event's kind as its icon. The sentence beside it says the same, so it's decorative. */
export function EventIcon({ kind }: { kind: EventKind }) {
  const Icon = KINDS[kind].icon;
  return <Icon aria-hidden className="mt-0.5 size-4 shrink-0 text-muted-foreground" />;
}

/** What `event` says, its bot's name as the way to that bot where the person has it. */
function Sentence({ event }: { event: FleetEvent }) {
  const { world } = useWorld();
  const { openBot } = useShell();
  const phrase = useEventWords()(event);
  const { bot, subject } = event;
  const open = (name: string) => (
    <button
      type="button"
      onClick={() => openBot(name)}
      className="rounded-sm font-semibold text-primary underline-offset-4 hover:underline"
    >
      {name}
    </button>
  );
  const link = world.bots.some((one) => one.name === bot) ? bot : null;
  // The name stands in the phrase, unless the bot is the subject itself.
  const [before = "", ...after] = link === null ? [phrase] : phrase.split(link);
  return (
    <span className="min-w-0 flex-1 break-words">
      {subject === link ? open(link) : <span className="font-semibold">{subject}</span>} {before}
      {link !== null && after.length > 0 ? open(link) : null}
      {after.join(link ?? "")}
    </span>
  );
}

/** `events`, the latest first, under their days. */
export function EventTimeline({ events }: { events: readonly FleetEvent[] }) {
  const { world } = useWorld();
  const days = [...new Set(events.map((event) => event.day))];
  return (
    <div className="flex flex-col gap-4">
      {days.map((day) => (
        <section key={day} aria-label={dayName(day, world.clock)}>
          <h2 className="mb-1.5 text-note font-semibold text-muted-foreground">
            {dayName(day, world.clock)}
          </h2>
          <Moves as="ol" className="overflow-hidden rule-y surface-list">
            {events
              .filter((event) => event.day === day)
              .map((event) => {
                return (
                  <li
                    data-name="event"
                    key={event.id}
                    data-key={event.id}
                    className="flex min-h-9 items-start gap-2.5 px-3 py-2"
                  >
                    <EventIcon kind={event.kind} />
                    <Sentence event={event} />
                    <time className="shrink-0 font-mono text-xs leading-5 text-muted-foreground">
                      {event.time}
                    </time>
                  </li>
                );
              })}
          </Moves>
        </section>
      ))}
    </div>
  );
}

const ANY = "";

/** The events `isShown` lets through, with filters for the person, the bot and the kind. */
export function FilteredEvents({ isShown }: { isShown: (event: FleetEvent) => boolean }) {
  const updates = useUpdates(null, isShown);
  const { events } = updates;
  const [who, setWho] = useKept("who", ANY);
  const [bot, setBot] = useKept("bot", ANY);
  const [kind, setKind] = useKept("kind", ANY);
  const inD1 = useActivity() === null;
  const people = [...new Set(events.flatMap((event) => event.who ?? []))].toSorted();
  const bots = [...new Set(events.flatMap((event) => event.bot ?? []))].toSorted();
  const kinds = [...new Set(events.map((event) => event.kind))].toSorted((one, other) =>
    KINDS[one].name.localeCompare(KINDS[other].name),
  );
  const shown = events.filter(
    (event) =>
      (who === ANY || event.who === who) &&
      (bot === ANY || event.bot === bot) &&
      (kind === ANY || event.kind === kind),
  );
  const filtered = who !== ANY || bot !== ANY || kind !== ANY;
  const clear = () => {
    setWho(ANY);
    setBot(ANY);
    setKind(ANY);
  };
  return (
    <div className="flex flex-col gap-3">
      <div data-name="filters" className="flex flex-wrap items-center gap-x-3 gap-y-2">
        <Select label="Person" value={who} onChange={(event) => setWho(event.target.value)}>
          <option value={ANY}>Everyone</option>
          {people.map((name) => (
            <option key={name}>{name}</option>
          ))}
        </Select>
        <Select label="Bot" value={bot} onChange={(event) => setBot(event.target.value)}>
          <option value={ANY}>Any</option>
          {bots.map((name) => (
            <option key={name}>{name}</option>
          ))}
        </Select>
        <Select label="Kind" value={kind} onChange={(event) => setKind(event.target.value)}>
          <option value={ANY}>Everything</option>
          {kinds.map((one) => (
            <option key={one} value={one}>
              {one === "job" && !inD1 ? "What bots do" : KINDS[one].name}
            </option>
          ))}
        </Select>
        <output className="text-note text-muted-foreground">
          {filtered ? `${shown.length} of ${events.length} events` : plural(events.length, "event")}
        </output>
        {filtered ? (
          <Button variant="ghost" size="sm" onClick={clear}>
            Clear filters
          </Button>
        ) : null}
        <PauseUpdates paused={updates} className="ml-auto" />
      </div>
      {shown.length === 0 ? (
        <p className="rounded-xl border border-dashed border-input px-4 py-8 text-center text-muted-foreground">
          Nothing matches these filters.
        </p>
      ) : (
        <EventTimeline events={shown} />
      )}
    </div>
  );
}
