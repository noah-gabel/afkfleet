// Option A's words: what a job is set to, how it says that it runs, and its counters of today. What there
// is to say about a setting comes from its control, so a job somebody else writes reads the same.

import { madeCounters, madeStatus } from "../../d10/running";
import {
  amount,
  capital,
  count,
  countdown,
  interval,
  listed,
  money,
  span,
} from "../../shared/format";
import { countOf } from "../../shared/world/items";
import { cityOf, type Schedule, scheduleWords, type TimeOfDay } from "../../shared/world/schedule";
import type { BotTurns } from "../../shared/world/turnTypes";
import type { Bot, World } from "../../shared/world/types";
import type { JobSetup } from "../own";
import { setupOf } from "../shared/useSetup";
import {
  doingLine,
  everyMs,
  lower,
  mainWords,
  nextWords,
  notOnline,
  online,
  tallyOf,
} from "../shared/words";
import {
  type AnyTaskId,
  type Control,
  type Group,
  isTaskOn,
  jobInfo,
  settingOf,
  settingsOf,
  shownOf,
  taskInfo,
} from "./declared";

const withZone = (words: string, { zone }: TimeOfDay) => `${words} (${cityOf(zone)})`;

/** The setting `control` with the value it has, in the middle of a line; null if it says nothing. */
function settingWords(control: Control, value: unknown): string | null {
  switch (control.kind) {
    case "switch":
      return value === true ? control.says : null;
    case "number":
      return `${lower(control.label)} ${value} ${control.unit}`;
    case "amount":
      return `${lower(control.label)} ${amount(value as number)}`;
    case "item": {
      const names = Array.isArray(value) ? (value as string[]) : value === null ? [] : [`${value}`];
      const none = control.needed ? `no ${control.blocks ? "block" : "items"} yet` : "any block";
      return names.length === 0 ? none : listed(names, control.blocks ? "blocks" : undefined);
    }
    case "price": {
      const names = Object.keys(value as object);
      return names.length === 0 ? "no items yet" : listed(names);
    }
    case "time":
      return control.days
        ? withZone(scheduleWords(value as Schedule), (value as Schedule).at)
        : withZone(
            scheduleWords({
              days: "every",
              apart: 1,
              since: 0,
              chosen: [],
              at: value as TimeOfDay,
            }),
            value as TimeOfDay,
          );
    case "duration":
      return `every ${durationWords(control.unit, value as number)}`;
    case "choice": {
      const option = control.options.find((one) => one.value === value);
      return option === undefined ? null : (option.says ?? lower(option.label));
    }
    case "player":
      return value === "" ? "to nobody yet" : `to ${value}`;
    case "spot":
      return null;
  }
}

function durationWords(unit: "minutes" | "seconds" | "ms", value: number): string {
  switch (unit) {
    case "minutes":
      return interval(value);
    case "seconds":
      return `${value} s`;
    case "ms":
      return everyMs(value);
  }
}

/** What's set for the job or the task `group`, in one line. */
export function settingsLine(setup: JobSetup, group: Group): string {
  const shown = shownOf(setup, group);
  return shown
    .filter((control) => !shown.some((other) => other.while?.key === control.key))
    .map((control) => settingWords(control, settingOf(setup, group, control.key)))
    .filter((words) => words !== null)
    .join(", ");
}

/** What a payout that's on still wants to know; null when it's all there. */
export function payoutWants({ to, by }: JobSetup["payout"]): string | null {
  if (to === "") {
    return `Say who gets the money${by === null ? " and when" : ""}, then it begins.`;
  }
  return by === null ? "Say when it pays out, then it begins." : null;
}

/** What a sale brings in an hour, by the last hour's sales; null before there are two. */
export function anHour({ sales }: BotTurns, clock: number): number | null {
  const recent = sales.filter((one) => clock - one.at <= 3_600);
  const [first, last] = [recent[0], recent.at(-1)];
  if (first === undefined || last === undefined || last.at === first.at) {
    return null;
  }
  const usual = (last.at - first.at) / (recent.length - 1);
  // A sale that's overdue counts against it, one that simply hasn't come yet doesn't.
  const until = clock - last.at > 2 * usual ? clock : last.at;
  const earned = recent.reduce((sum, one) => sum + one.money, 0) - first.money;
  return (earned * 3_600) / (until - first.at);
}

/** `Farming sweet berries · 1,2M per hour · last sale 6 s ago`. */
function sellLine({ turns }: Bot, setup: JobSetup, clock: number): string {
  if (turns === null) {
    return "";
  }
  const items = setup.sell.items;
  const what =
    items.length === 1 ? (items[0]?.toLowerCase() ?? "") : `${count(items.length)} kinds of items`;
  const rate = anHour(turns, clock);
  const due = turns.due.sell;
  const last = turns.soldAt === null ? null : span(Math.max(1, clock - turns.soldAt));
  return [
    items.length === 0 ? "Nothing to sell yet: pick its items" : `Farming ${what}`,
    rate === null ? null : `${money(rate, 1)} per hour`,
    setup.sell.when === "every" && due !== undefined
      ? `next sale in ${countdown(due - clock)}`
      : last === null
        ? "no sale yet"
        : `last sale ${last} ago`,
  ]
    .filter((part) => part !== null)
    .join(" · ");
}

function auctionLine({ turns }: Bot, setup: JobSetup, clock: number): string {
  const due = turns?.due.auction;
  const { nothing } = turns ?? {};
  if (due === undefined) {
    return "Nothing to list yet: pick its items";
  }
  const next =
    setup.auction.when === "every"
      ? `lists again in ${countdown(due - clock)}`
      : `lists next ${nextWords(due, clock, setup.auction.at.zone)}`;
  return nothing?.auction === undefined
    ? capital(next)
    : `${capital(nothing.auction)}, ${next.replace("lists", "looks")}`;
}

/** What `bot`'s spot has to say right now: why its job rests; null while it doesn't. */
export function restLine({ turns }: Bot, clock: number, speed: number): string | null {
  if (turns !== null && turns.offAt === null && turns.lacks !== undefined) {
    return `Its first slot has no ${turns.lacks.toLowerCase()}`;
  }
  if (turns === null || (turns.offAt === null && turns.held === null)) {
    return null;
  }
  if (turns.offAt === null) {
    return turns.held?.misfit.none ? "Waits for a preset" : "Waits: its server has changed";
  }
  return turns.goesOnAt === null
    ? "Paused, not on its spot"
    : `${turns.isNewSpot ? "On its new spot" : "Back on its spot"}, goes on in ${Math.max(1, Math.ceil((turns.goesOnAt - clock) / speed))} s`;
}

/** How the job of `bot` is going, in one line. */
export function jobStatus(bot: Bot, clock: number, speed: number): string {
  const setup = setupOf(bot);
  const { turns } = bot;
  if (turns === null || notOnline(bot) !== null) {
    return doingLine(bot);
  }
  if (turns.fault !== null) {
    return "Stopped";
  }
  const hasTurn = turns.turn !== null && turns.turn.quiet !== true;
  const rest = restLine(bot, clock, speed);
  if (rest !== null && !hasTurn) {
    return rest;
  }
  if (hasTurn) {
    return doingLine(bot);
  }
  switch (setup.job) {
    case "sell":
      return sellLine(bot, setup, clock);
    case "auction":
      return auctionLine(bot, setup, clock);
    case "click":
      return mainWords(turns.plan.main, turns);
    default:
      return madeStatus(bot, setup, clock) ?? doingLine(bot);
  }
}

/** How often `bot` came back today, by its timeline. */
function reconnects(bot: Bot, { events }: World): number {
  return events.filter(
    ({ day, bot: whose, phrase }) =>
      day === 0 && whose === bot.name && phrase.startsWith("is back online"),
  ).length;
}

/** The job's own two or three numbers of today. */
export function jobCounters(bot: Bot, world: World): { label: string; value: string }[] {
  const setup = setupOf(bot);
  const { job } = setup;
  const { turns } = bot;
  switch (job) {
    case "afk":
      return [
        { label: "Online in a row", value: online(bot, world.clock) },
        { label: "Reconnects today", value: count(reconnects(bot, world)) },
      ];
    case "sell": {
      const { count: many, money: sum } = tallyOf(bot, "sell");
      return [
        { label: "Sold today", value: count(many) },
        { label: "Earned today", value: money(sum) },
      ];
    }
    case "auction": {
      const { count: many, money: sum } = tallyOf(bot, "auction");
      return [
        { label: "Listed today", value: count(many) },
        { label: "Open now", value: count(turns?.listings.length ?? 0) },
        { label: "Earned today", value: money(sum) },
      ];
    }
    case "click": {
      const { count: many, times } = tallyOf(bot, "click");
      const { button, how } = setup.click;
      const farms = button === "right" && turns?.front.use != null;
      return [
        ...(how === "held" ? [] : [{ label: "Clicks today", value: count(times) }]),
        ...(farms ? [{ label: "Collected today", value: count(many) }] : []),
        ...(how === "held" && !farms
          ? [{ label: "Holding for", value: online(bot, world.clock) }]
          : []),
      ];
    }
    case "mine":
      return [
        { label: "Mined today", value: count(tallyOf(bot, "mine").count) },
        { label: "Pickaxe left", value: `${Math.round(turns?.tool ?? 0)} %` },
      ];
    case "place":
      return [
        { label: "Placed today", value: count(tallyOf(bot, "place").count) },
        {
          label: "Left to place",
          value: count(countOf(bot.slots, setup.place.block ?? "Stone")),
        },
      ];
    default:
      return madeCounters(bot, setup, world.clock);
  }
}

/** The background tasks that are on and that the job can have. */
export const besideOf = (setup: JobSetup): readonly AnyTaskId[] =>
  jobInfo(setup.job).tasks.filter((id) => isTaskOn(setup, id));

/** Those that are on, in words: `pays out to AfkMain, every 2 days at 18:00 (Berlin)`. */
export function besideWords(setup: JobSetup, manages = true): string {
  return besideOf(setup)
    .map((id) => {
      const { name } = taskInfo(id);
      const hides = !manages && settingsOf(id).some((control) => control.kind === "player");
      return hides ? name : `${name} ${settingsLine(setup, id)}`;
    })
    .join("; ");
}

/** Everything `setup` makes a bot do, in one line, for "Set up like …". */
export function wholeSetup(setup: JobSetup): string {
  const job = settingsLine(setup, setup.job);
  const own = job === "" ? jobInfo(setup.job).line.replace(/\.$/, "") : capital(job);
  return [own, besideWords(setup)].filter(Boolean).join("; ");
}

/** Whether anything `setup` does needs a preset. */
export function needsPreset(setup: JobSetup): boolean {
  return jobInfo(setup.job).needsPreset || besideOf(setup).some((id) => taskInfo(id).needsPreset);
}
