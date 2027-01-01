// The jobs, the quick actions and the servers: what every person's fake fleet shares. The jobs'
// list is a placeholder until D3 decides what a job is and how one is set up.

import { whenHandedBack } from "../bot/state";
import { count, money, span } from "../format";
import { countOf } from "./items";
import { knownAt, madeUpOf } from "./madeUp";
import type { ActionId, Bot, JobId, Server, ServerId, World } from "./types";

export interface Counter {
  label: string;
  value: string;
}

interface Job {
  id: JobId;
  name: string;
  /** What it does, in one line. */
  about: string;
  /** What it's doing right now, while the bot is online. */
  now: (bot: Bot, clock: number) => string;
  counters: (bot: Bot, clock: number) => readonly Counter[];
}

const earnedToday = (bot: Bot): Counter => ({ label: "Earned today", value: money(bot.earned) });

const JOB_LIST: readonly Job[] = [
  {
    id: "afk",
    name: "AFK",
    about: "Stays online and does nothing else.",
    now: () => "Standing still and staying online",
    counters: (bot, clock) => [
      { label: "In a row", value: bot.state === "online" ? span(clock - bot.since) : "0 s" },
      { label: "Reconnects today", value: count(bot.done) },
    ],
  },
  {
    id: "sell",
    name: "Sell",
    about: "Sells what it carries at the shop, again and again.",
    now: (bot, clock) =>
      `Selling sweet berries, next sale in ${span(Math.max(1, bot.nextSale - clock))}`,
    counters: (bot) => [{ label: "Sold today", value: count(bot.done) }, earnedToday(bot)],
  },
  {
    id: "auction",
    name: "Auction",
    about: "Puts items up for auction and lists them again when they run out.",
    now: () => "5 of 9 listings open, looks again in 4 min",
    counters: (bot) => [
      { label: "Listed today", value: count(bot.done) },
      { label: "Open now", value: "5 of 9" },
      earnedToday(bot),
    ],
  },
  {
    id: "click",
    name: "Click-farm",
    about: "Clicks at an even pace, to hit or to use what's in front of it.",
    now: () => "Hitting every 1,5 s",
    counters: (bot) => [
      { label: "Clicks today", value: count(bot.done) },
      { label: "Pace", value: "40 a minute" },
    ],
  },
  {
    id: "mine",
    name: "Mine",
    about: "Mines what's in front of it and changes a worn tool.",
    now: () => "Mining stone, its pickaxe is at 62 %",
    counters: (bot) => [
      { label: "Mined today", value: count(bot.done) },
      { label: "Tools worn out", value: bot.done === 0 ? "0" : "3" },
    ],
  },
  {
    id: "place",
    name: "Place",
    about: "Places what it holds in front of it, until it has none left.",
    now: (bot) => `Placing stone, ${count(countOf(bot.slots, "Stone"))} left`,
    counters: (bot) => [
      { label: "Placed today", value: count(bot.done) },
      { label: "Left to place", value: count(countOf(bot.slots, "Stone")) },
    ],
  },
];

/** Every job, in the order the list shows them. */
export const JOBS = JOB_LIST;

/** The job `id`. */
export function jobOf(id: JobId): Job {
  const found = JOB_LIST.find((job) => job.id === id);
  if (found === undefined) {
    throw new Error(`no job ${id}`);
  }
  return found;
}

/** What `bot` is doing, in one line, whatever its state. */
export function jobLine(bot: Bot, clock: number): string {
  switch (bot.state) {
    case "online":
      return jobOf(bot.job).now(bot, clock);
    case "reconnecting":
      return "Goes on as soon as it's back";
    case "waiting":
      return "Goes on when its machine is back";
    case "starting":
      return "Begins when the bot is online";
    case "stopping":
    case "stopped":
      return bot.endedBy === undefined
        ? "Begins when you start the bot"
        : "Goes on when somebody starts it again";
    case "approval":
      return "An admin approves its account first";
    case "refused":
      return "An admin refused its account";
    case "unset":
      return "Nobody has said yet where it plays and what it does";
    case "taken":
      return whenHandedBack(bot);
  }
}

/** What each quick action says before and while it runs. */
export const ACTIONS: Record<ActionId, { name: string; busy: string }> = {
  sell: { name: "Sell now", busy: "Selling…" },
  payout: { name: "Pay out now", busy: "Paying out…" },
  balance: { name: "Check balance", busy: "Checking…" },
};

export const ACTION_IDS: readonly ActionId[] = ["sell", "payout", "balance"];

/** The Minecraft version the bots speak. */
export const BOTS_VERSION = "26.4.1";

/** The same now: in D6 the bots can move to a newer one. */
export const botsVersion = ({ setup }: World): string => setup?.version ?? BOTS_VERSION;

/** What `server` runs now: one that ran the bots' version moved with them. */
export const versionOf = (server: Pick<Server, "version">, world: World): string =>
  server.version === BOTS_VERSION ? botsVersion(world) : server.version;

export const SERVERS: readonly Server[] = [
  {
    id: "hugo",
    name: "HugoSMP",
    address: null,
    motd: "Survival with a shop, an auction house and stars",
    version: "26.4.1",
    preset: true,
  },
  {
    id: "example",
    name: "Example Survival",
    address: "play.example.com",
    motd: "A quiet survival world. Be kind.",
    version: "26.4.1",
    preset: false,
  },
  {
    id: "creative",
    name: "Example Creative",
    address: "play.example.com:25570",
    motd: "Plots for everyone, new season soon",
    version: "26.3",
    preset: false,
  },
];

/** D6: a server that only its address tells, which stands on the bot. */
const OTHER: Server = {
  id: "other",
  name: "This server",
  address: null,
  motd: "",
  version: "26.4.1",
  preset: false,
};

/** What the server `bot` plays on is called: its name, or the address somebody typed. */
export const serverNameOf = (bot: Pick<Bot, "server" | "address">): string =>
  knownAt(bot.address)?.name ?? bot.address ?? serverOf(bot.server).name;

/** What the server `id` is called for `bots`: one that only its address tells has its name from who plays there. */
export function nameAt(id: ServerId, bots: readonly Pick<Bot, "server" | "address">[]): string {
  const there = id === "other" ? bots.find((bot) => bot.server === id) : undefined;
  return there === undefined ? serverOf(id).name : serverNameOf(there);
}

/** The server somebody's own preset is for. */
export function serverOfPreset({ id, server }: { id: string; server: ServerId }): Server {
  const made = madeUpOf(id);
  return made === undefined
    ? serverOf(server)
    : { ...serverOf(server), name: made.name, address: made.address };
}

/** Whether `bot` plays where `preset` is for. */
export const playsThere = (
  preset: { id: string; server: ServerId },
  bot: Pick<Bot, "server" | "address">,
): boolean => {
  const made = madeUpOf(preset.id);
  return bot.server === preset.server && (made === undefined || bot.address === made.address);
};

/** The server `id`. */
export function serverOf(id: ServerId): Server {
  const found = id === "other" ? OTHER : SERVERS.find((server) => server.id === id);
  if (found === undefined) {
    throw new Error(`no server ${id}`);
  }
  return found;
}
