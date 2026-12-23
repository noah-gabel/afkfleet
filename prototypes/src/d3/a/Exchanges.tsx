// "What it sent and read" (D3-12): each command the job sent and each line of the server it did something
// with, as plain lines with their time. What repeats is one line for its hour, which opens to the single
// ones. A command is only its name; who got a payout and how much is for who manages the bot.
import { ArrowDownLeftIcon, ArrowUpRightIcon, ChevronDownIcon } from "lucide-react";
import { useState } from "react";
import { useManages } from "../../frame/rights";
import { count, plural, timeOfDay } from "../../shared/format";
import { Moves } from "../../shared/motion/Moves";
import { Sheet } from "../../shared/Sheet";
import { Button, cx } from "../../shared/ui";
import { hourOf } from "../../shared/world/change";
import { dateOf } from "../../shared/world/events";
import type { Exchange } from "../../shared/world/turnTypes";
import type { Bot } from "../../shared/world/types";
import { useWorld } from "../../shared/world/world";

interface Group {
  key: string;
  hour: number;
  /** The newest first. */
  all: readonly Exchange[];
}

/** What's alike in one hour is one group; the groups stand by their latest line. */
function grouped(exchanges: readonly Exchange[]): readonly Group[] {
  const groups = new Map<string, Exchange[]>();
  for (const one of exchanges) {
    const key = `${hourOf(one.at)} ${one.sent} ${one.kind}`;
    const group = groups.get(key);
    if (group === undefined) {
      groups.set(key, [one]);
    } else {
      group.push(one);
    }
  }
  return [...groups].map(([key, all]) => ({ key, hour: hourOf(all[0]?.at ?? 0), all }));
}

/** How many groups are shown at first, and with each press for more. */
const SHOWN = 14;

export function ExchangesLink({ bot }: { bot: Bot }) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <Button
        data-name="exchanges-link"
        variant="link"
        size="sm"
        className="h-auto px-0! font-normal"
        onClick={() => setOpen(true)}
      >
        What it sent and read
      </Button>
      {open ? <Exchanges bot={bot} onClose={() => setOpen(false)} /> : null}
    </>
  );
}

function Exchanges({ bot, onClose }: { bot: Bot; onClose: () => void }) {
  const { world } = useWorld();
  const [shown, setShown] = useState(SHOWN);
  const groups = grouped(bot.turns?.exchanges ?? []);
  const day = Math.floor(world.clock / DAY);
  return (
    <Sheet name="exchanges" title={`What ${bot.name} sent and read`} wide onClose={onClose}>
      <p className="text-muted-foreground">
        Each command its job sent, and each line of the server it did something with.
      </p>
      {groups.length === 0 ? (
        <p className="surface-quiet p-4 text-center text-muted-foreground">
          Nothing yet. Not every job sends commands: some only click, mine or place.
        </p>
      ) : (
        <Moves as="ul" className="rule-y surface-nest">
          {groups.slice(0, shown).map((group) => (
            <GroupRow key={group.key} group={group} bot={bot} isToday={hourDay(group) === day} />
          ))}
        </Moves>
      )}
      {groups.length > shown ? (
        <Button
          variant="outline"
          className="self-start"
          onClick={() => setShown((now) => now + SHOWN)}
        >
          Show earlier ones
        </Button>
      ) : null}
    </Sheet>
  );
}

const DAY = 24 * 3_600;
const hourDay = ({ hour }: Group) => Math.floor(hour / DAY);

function GroupRow({ group, bot, isToday }: { group: Group; bot: Bot; isToday: boolean }) {
  const { world } = useWorld();
  const manages = useManages()(bot);
  const [open, setOpen] = useState(false);
  const { all, hour } = group;
  const [latest] = all;
  if (latest === undefined) {
    return null;
  }
  const words = (one: Exchange) => (manages && one.detail !== null ? one.detail : one.text);
  const isNow = hourOf(world.clock) === hour;
  const date = isToday ? "" : `${dateOf(hour, 0, true)}, `;
  const times = `${count(all.length)} times ${
    isNow ? "this hour" : `${date}${timeOfDay(hour)} to ${timeOfDay(hour + 3_600)}`
  }`;
  const Icon = latest.sent ? ArrowUpRightIcon : ArrowDownLeftIcon;
  const line = (
    <>
      <Icon
        aria-hidden
        className={cx("mt-0.5 size-4 shrink-0", latest.sent ? "text-primary" : "text-success")}
      />
      <span className="sr-only">{latest.sent ? "Sent" : "Read"}: </span>
      <span className={cx("min-w-0 flex-1", latest.sent && "font-mono")}>{words(latest)}</span>
    </>
  );
  if (all.length === 1) {
    return (
      <li data-name="exchange" data-key={group.key} className="flex items-start gap-2 px-3 py-2">
        {line}
        <span className="shrink-0 font-mono text-xs leading-5 text-muted-foreground">
          {date}
          {timeOfDay(latest.at)}
        </span>
      </li>
    );
  }
  return (
    <li data-name="exchange" data-key={group.key} className="flex flex-col">
      <button
        type="button"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        className="flex w-full items-start gap-2 px-3 py-2 text-left -outline-offset-2 hover:bg-accent"
      >
        {line}
        <span className="shrink-0 text-note leading-5 text-muted-foreground">{times}</span>
        <ChevronDownIcon
          aria-hidden
          className={cx("mt-0.5 size-4 shrink-0 motion-turn", open && "rotate-180")}
        />
      </button>
      {open ? (
        <ul
          aria-label={`All ${plural(all.length, "time")}`}
          className="flex max-h-56 flex-col gap-0.5 overflow-y-auto px-3 pb-2.5 pl-9 text-note text-muted-foreground"
        >
          {all.map((one) => (
            <li key={one.id} className="flex gap-3">
              <span className="font-mono">{timeOfDay(one.at)}</span>
              <span className={cx("min-w-0 flex-1", one.sent && "font-mono")}>{words(one)}</span>
            </li>
          ))}
        </ul>
      ) : null}
    </li>
  );
}
