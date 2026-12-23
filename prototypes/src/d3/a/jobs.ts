// Option A's six jobs: what each is called, what it needs, how it says that it runs, and its counters.
import { amount, count, interval, listed, money } from "../../shared/format";
import { countOf } from "../../shared/world/items";
import type { Bot, JobId, World } from "../../shared/world/types";
import type { JobSetup } from "../own";
import { setupOf } from "../shared/useSetup";
import {
  doingLine,
  everyMs,
  lower,
  mainWords,
  notOnline,
  online,
  tallyOf,
  taskState,
} from "../shared/words";

export type StepId =
  | "spot"
  | "sell-items"
  | "sell-pace"
  | "auction-items"
  | "auction-pace"
  | "click"
  | "holds"
  | "blocks"
  | "tool"
  | "block"
  | "place-pace"
  | "moves";

interface JobInfo {
  id: JobId;
  name: string;
  about: string;
  /** Whether it needs the server's own commands and menus. */
  needsPreset: boolean;
  steps: readonly StepId[];
}

export const JOBS: readonly JobInfo[] = [
  {
    id: "afk",
    name: "AFK",
    about: "Stays online and does nothing else.",
    needsPreset: false,
    steps: ["moves"],
  },
  {
    id: "sell",
    name: "Sell",
    about: "Sells your items at the shop, again and again.",
    needsPreset: true,
    steps: ["spot", "sell-items", "sell-pace"],
  },
  {
    id: "auction",
    name: "Auction",
    about: "Puts your items up for auction at your prices.",
    needsPreset: true,
    steps: ["auction-items", "auction-pace"],
  },
  {
    id: "click",
    name: "Click-farm",
    about: "Clicks what's in front of it: a farm, a button, mobs.",
    needsPreset: false,
    steps: ["spot", "click", "holds"],
  },
  {
    id: "mine",
    name: "Mine",
    about: "Mines what's in front of it.",
    needsPreset: false,
    steps: ["spot", "blocks", "tool"],
  },
  {
    id: "place",
    name: "Place",
    about: "Places blocks in front of it until it has none left.",
    needsPreset: false,
    steps: ["spot", "block", "place-pace"],
  },
];

/** The job `id`. */
export function jobInfo(id: JobId): JobInfo {
  const found = JOBS.find((job) => job.id === id);
  if (found === undefined) {
    throw new Error(`no job ${id}`);
  }
  return found;
}

const clickWords = ({ button, everyMs: ms }: JobSetup["click"]) =>
  ms === null ? `${button}-click, held` : `${button}-click every ${everyMs(ms)}`;

/** When a payout goes out: `above 10M`, `every 2 days`, or that nobody chose. */
export function payoutWhen({ by, above, every }: JobSetup["payout"]): string {
  switch (by) {
    case "above":
      return `above ${amount(above)}`;
    case "every":
      return `every ${interval(every)}`;
    case null:
      return "nobody said when";
  }
}

/** What a payout that's on still wants to know; null when it's all there. */
export function payoutWants({ to, by }: JobSetup["payout"]): string | null {
  if (to === "") {
    return `Say who gets the money${by === null ? " and when" : ""}, then it begins.`;
  }
  return by === null ? "Say when it pays out, then it begins." : null;
}

/** What's set for `job`, in one line. */
export function settingsLine(setup: JobSetup, job: JobId): string {
  switch (job) {
    case "afk":
      return setup.afk.moves ? "Moves a little every 45 s" : "Stands still";
    case "sell": {
      const { items, every, meanwhile } = setup.sell;
      const what = items.length === 0 ? "no items yet" : listed(items);
      return `${what}, every ${interval(every)}, ${meanwhile === "right" ? "holds right-click meanwhile" : "stands still meanwhile"}`;
    }
    case "auction": {
      const names = Object.keys(setup.auction.prices);
      return `${names.length === 0 ? "no items yet" : listed(names)}, every ${interval(setup.auction.every)}`;
    }
    case "click":
      return `${clickWords(setup.click)}, with ${setup.click.holds?.toLowerCase() ?? "what's in its hand"}`;
    case "mine":
      return `${setup.mine.blocks.length === 0 ? "any block" : listed(setup.mine.blocks, "blocks")}${setup.mine.sparesTool ? ", stops before the tool breaks" : ""}`;
    case "place":
      return `${setup.place.block?.toLowerCase() ?? "no block yet"}, every ${setup.place.everyS} s`;
  }
}

/** How the job of `bot` is going, in one line. */
export function jobStatus(bot: Bot, clock: number): string {
  const { job } = setupOf(bot, "a");
  const { turns } = bot;
  if (turns === null || notOnline(bot) !== null || turns.turn !== null) {
    return doingLine(bot);
  }
  if (job !== "sell" && job !== "auction") {
    return doingLine(bot);
  }
  const { text } = taskState(bot, job, clock);
  const main = turns.plan.main.kind === "stand" ? null : mainWords(turns.plan.main, turns);
  const next = text.replace(/^next in/, job === "sell" ? "next sale in" : "lists again in");
  return main === null
    ? `${next.charAt(0).toUpperCase()}${next.slice(1)}`
    : `${main}, ${lower(next)}`;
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
  const setup = setupOf(bot, "a");
  const { job } = setup;
  const { turns } = bot;
  switch (job) {
    case "afk":
      return [
        { label: "Online in a row", value: online(bot, world.clock) },
        { label: "Reconnects today", value: count(reconnects(bot, world)) },
      ];
    case "sell": {
      const { count: many, money: sum, times } = tallyOf(bot, "sell");
      return [
        { label: "Sold today", value: count(many) },
        { label: "Earned today", value: money(sum) },
        { label: "Sales", value: count(times) },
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
      const farms = setup.click.button === "right" && turns?.front.use != null;
      return [
        ...(setup.click.everyMs === null ? [] : [{ label: "Clicks today", value: count(times) }]),
        ...(farms ? [{ label: "Collected today", value: count(many) }] : []),
        ...(setup.click.everyMs === null && !farms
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
  }
}

/** Everything `setup` makes a bot do, in one line, for "Set up like …". */
export function wholeSetup(setup: JobSetup): string {
  const others = [
    setup.payout.on ? `pays out ${payoutWhen(setup.payout)}` : null,
    setup.eat.on ? "eats" : null,
    setup.stars.on ? "turns stars into spawners" : null,
  ].filter((one) => one !== null);
  const job = settingsLine(setup, setup.job);
  return [`${job.charAt(0).toUpperCase()}${job.slice(1)}`, ...others].join("; ");
}

/** Whether anything `setup` does needs a preset. */
export function needsPreset(setup: JobSetup): boolean {
  return jobInfo(setup.job).needsPreset || setup.payout.on || setup.stars.on;
}
