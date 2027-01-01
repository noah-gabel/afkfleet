// The fake fleet each person starts with: no bot for the new friend, three for the normal user, five
// for the admin. Every name, number and address is made up.
import { pastEvents } from "./events";
import { LIFE } from "./life";
import type {
  Account,
  Bot,
  ChatLine,
  Item,
  Person,
  Persona,
  ServerId,
  TileColour,
  World,
} from "./types";

/** Today at 14:32. */
const NOW = 14 * 3600 + 32 * 60;
const at = (hours: number, minutes: number) => hours * 3600 + minutes * 60;

const NAMES: Record<Persona, string> = { new: "robin", user: "kim", admin: "alex" };

const item = (icon: Item["icon"], name: string, count: number, about: string): Item => ({
  icon,
  name,
  count,
  about,
});

const berries = (many: number) =>
  item("berry", "Sweet berries", many, "Sells for 650 each at the shop");
const bread = (many: number) => item("bread", "Bread", many, "Eaten when hunger is low");
const stone = (many: number) => item("stone", "Stone", many, "Sells for 150 each at the shop");
const coal = (many: number) => item("coal", "Coal", many, "Not sold by any job");
const pickaxe = (wear: number) => item("pickaxe", "Diamond pickaxe", 1, `${wear} % left`);

/** A hotbar and the 27 slots above it, filled in order; what's left stays empty. */
function slots(hotbar: readonly (Item | null)[], rest: readonly (Item | null)[]): (Item | null)[] {
  const fill = (given: readonly (Item | null)[], size: number) =>
    Array.from({ length: size }, (_, index) => given[index] ?? null);
  return [...fill(hotbar, 9), ...fill(rest, 27)];
}

const ARMOR: readonly (Item | null)[] = [
  item("helmet", "Iron helmet", 1, "88 % left"),
  item("chest", "Iron chestplate", 1, "91 % left"),
  item("legs", "Iron leggings", 1, "90 % left"),
  item("boots", "Iron boots", 1, "74 % left"),
  item("torch", "Torch", 16, "In the offhand"),
];
const BARE: readonly (Item | null)[] = [null, null, null, null, null];

/** Chat lines, numbered from 1. */
function chat(lines: readonly [time: string, from: string | null, text: string][]): ChatLine[] {
  return lines.map(([time, from, text], index) => ({ id: index + 1, time, from, text }));
}

const BUSY_CHAT: readonly [string, string | null, string][] = [
  ["14:02", null, "Welcome back, BerryBot!"],
  ["14:05", "Player_7", "anyone selling oak logs?"],
  ["14:06", "Trader22", "check the auction house, page 2"],
  ["14:06", "Player_7", "ty"],
  ["14:11", null, "The shop changed its prices: sweet berries 650"],
  ["14:14", "NightOwl", "nice, berries went up"],
  ["14:19", "Player_7", "how long until the restart?"],
  ["14:20", null, "The next restart is at 23:20"],
  ["14:24", "Trader22", "selling 3 stacks of iron, message me"],
  ["14:27", "NightOwl", "gg"],
  ["14:30", null, "You sold 64 sweet berries for 41,6K"],
  ["14:31", null, "You sold 64 sweet berries for 41,6K"],
];

const QUIET_CHAT: readonly [string, string | null, string][] = [
  ["11:20", null, "Welcome back, AfkBot1!"],
  ["11:41", "NightOwl", "is AfkBot1 a person"],
  ["11:42", "Player_7", "it stands there every day"],
  ["11:58", null, "The next restart is at 23:20"],
  ["12:15", "Trader22", "buying bread"],
  ["12:33", "Player_7", "my farm has some"],
  ["12:34", "Trader22", "coming"],
  ["13:02", null, "NightOwl found a rare star"],
  ["13:03", "Player_7", "wow"],
  ["13:40", "NightOwl", "luck"],
  ["14:11", null, "The shop changed its prices: sweet berries 650"],
  ["14:20", null, "The next restart is at 23:20"],
];

const OLD_CHAT: readonly [string, string | null, string][] = [
  ["21:02", null, "Welcome back, SpareAlt!"],
  ["21:05", "Player_7", "hi SpareAlt"],
  ["21:09", "Trader22", "selling stone bricks"],
  ["21:15", null, "The next restart is at 23:20"],
  ["21:22", "NightOwl", "good night"],
  ["21:23", "Player_7", "night"],
  ["21:30", null, "You sold 640 stone for 96,0K"],
  ["21:41", "Trader22", "last call for stone bricks"],
  ["21:50", null, "The auction for 64 stone bricks has ended"],
  ["22:01", "Player_7", "see you tomorrow"],
  ["22:10", null, "The next restart is at 23:20"],
  ["22:13", "Trader22", "bye"],
];

const MINE_CHAT: readonly [string, string | null, string][] = [
  ["12:10", null, "Miner_2 joined the game"],
  ["12:18", "Pebble", "hey sam"],
  ["12:19", "Pebble", "ah, the bot"],
  ["12:40", "Fern", "who dug the big hole by the lake"],
  ["12:41", "Pebble", "guess"],
  ["12:42", "Fern", "please leave the lake"],
  ["13:05", null, "Fern went to sleep. Sweet dreams!"],
  ["13:20", "Pebble", "new bridge is done"],
  ["13:21", "Fern", "it looks great"],
  ["13:58", "Pebble", "off to dinner"],
  ["13:58", null, "Pebble left the game"],
  ["14:22", "Fern", "it's so quiet"],
];

/** What every bot starts from. */
const PLAIN = {
  edition: "java",
  server: "hugo",
  agent: "machine-1",
  sharedBy: null,
  state: "stopped",
  settlesAt: 0,
  since: NOW,
  job: "afk",
  nextSale: 0,
  done: 0,
  part: 0,
  earned: 0,
  balance: 0,
  askedAt: null,
  stars: 0,
  health: 20,
  hunger: 20,
  problem: null,
  held: 0,
  slots: slots([], []),
  worn: BARE,
  chat: [],
  turns: null,
} as const satisfies Omit<Bot, "name" | "tile">;

const BERRY_BOT: Bot = {
  ...PLAIN,
  name: "BerryBot",
  tile: 2,
  state: "online",
  since: at(11, 20),
  job: "sell",
  nextSale: NOW + 40,
  done: 18_432,
  earned: 11_980_000,
  balance: 120_500_000,
  stars: 1_284,
  health: 18,
  hunger: 15,
  slots: slots(
    [
      berries(64),
      berries(64),
      berries(64),
      berries(23),
      bread(12),
      null,
      null,
      pickaxe(41),
      item("paper", "Shop voucher", 3, "Worth one free sale each"),
    ],
    [
      ...Array.from({ length: 14 }, () => berries(64)),
      null,
      item("seeds", "Wheat seeds", 48, "Not sold by any job"),
      null,
      null,
      item("star", "Star shard", 5, "Ten make one star"),
      coal(17),
    ],
  ),
  worn: ARMOR,
  chat: chat(BUSY_CHAT),
};

const AFK_BOT: Bot = {
  ...PLAIN,
  name: "AfkBot1",
  tile: 1,
  state: "online",
  since: at(11, 20),
  job: "afk",
  done: 2,
  balance: 12_840_000,
  stars: 312,
  health: 20,
  hunger: 9,
  problem: "Kicked at 03:12 for being idle too long. It was back after 40 s.",
  held: 4,
  slots: slots(
    [null, null, null, null, bread(31), null, null, null, item("axe", "Iron axe", 1, "77 % left")],
    [stone(64), stone(64), stone(12), null, item("star", "Star shard", 8, "Ten make one star")],
  ),
  worn: [ARMOR[0] ?? null, null, null, ARMOR[3] ?? null, null],
  chat: chat(QUIET_CHAT),
};

const SPARE_ALT: Bot = {
  ...PLAIN,
  name: "SpareAlt",
  tile: 3,
  since: at(22, 14) - 24 * 3600,
  job: "place",
  balance: 3_415_000,
  stars: 57,
  health: 20,
  hunger: 17,
  slots: slots(
    [stone(64), stone(64), stone(64), null, bread(6)],
    [
      ...Array.from({ length: 5 }, () => stone(64)),
      item("bar", "Iron ingot", 22, "Not sold by any job"),
    ],
  ),
  chat: chat(OLD_CHAT),
};

const MINER: Bot = {
  ...PLAIN,
  name: "Miner_2",
  tile: 4,
  server: "example",
  sharedBy: "sam",
  state: "online",
  since: at(12, 10),
  job: "mine",
  done: 24_310,
  health: 14,
  // It eats below 14 and has bread, so it's never hungrier than that for long.
  hunger: 16,
  problem: "Lost the connection at 12:09. It was back after 44 s.",
  slots: slots(
    [
      pickaxe(62),
      pickaxe(100),
      item("axe", "Iron axe", 1, "35 % left"),
      null,
      null,
      null,
      null,
      bread(20),
      coal(64),
    ],
    [
      ...Array.from({ length: 11 }, () => stone(64)),
      coal(64),
      coal(38),
      null,
      item("bar", "Iron ingot", 41, "Not sold by any job"),
    ],
  ),
  worn: ARMOR,
  chat: chat(MINE_CHAT),
};

const STAR_COLLECTOR: Bot = {
  ...PLAIN,
  name: "StarCollector",
  tile: 5,
  agent: "machine-2",
  state: "waiting",
  since: at(9, 41),
  job: "click",
  done: 4_020,
  balance: 41_750_000,
  stars: 6_903,
  health: 19,
  hunger: 11,
  problem:
    "Its machine, machine-2, went offline at 09:41. The bot goes on by itself when it's back.",
  slots: slots(
    [
      null,
      item("star", "Star shard", 64, "Ten make one star"),
      item("star", "Star shard", 30, "Ten make one star"),
      bread(9),
    ],
    [],
  ),
  worn: [null, ARMOR[1] ?? null, null, null, null],
  chat: chat([
    ["08:00", null, "Welcome back, StarCollector!"],
    ["08:04", "NightOwl", "good morning"],
    ["08:12", null, "NightOwl found a rare star"],
    ["08:30", "Trader22", "selling star shards"],
    ["08:31", "Player_7", "how much"],
    ["08:32", "Trader22", "20K each"],
    ["08:32", "Player_7", "too much"],
    ["08:55", null, "You collected 51 stars in an hour"],
    ["09:11", "NightOwl", "gg"],
    ["09:20", null, "The next restart is at 11:19"],
    ["09:33", "Player_7", "brb"],
    ["09:40", null, "You collected 48 stars in an hour"],
  ]),
};

const PEOPLE: readonly Person[] = [
  { name: "alex", role: "Owner", seenAt: null, joined: "18 December" },
  { name: "sam", role: "Admin", seenAt: at(14, 12), joined: "18 December", invitedBy: "alex" },
  {
    name: "kim",
    role: "Member",
    seenAt: at(21, 48) - 24 * 3600,
    joined: "18 December",
    invitedBy: "sam",
  },
  {
    name: "robin",
    role: "Member",
    seenAt: at(14, 14),
    joined: "23 December",
    invitedBy: "alex",
  },
  // They made a password and never came back for the six digits.
  {
    name: "mia",
    role: "Member",
    seenAt: at(19, 10) - 24 * 3600,
    joined: "22 December",
    invitedBy: "sam",
    hasNoCodes: true,
  },
];

/** The account of `bot`, linked. */
function accountOf(bot: Bot, more: Partial<Account> = {}): Account {
  return {
    name: bot.name,
    edition: bot.edition,
    tile: bot.tile,
    state: "linked",
    sharedBy: bot.sharedBy,
    sharedWith: [],
    ...more,
  };
}

/** The world `persona` starts in. */
export function seed(persona: Persona): World {
  const me = NAMES[persona];
  const mine = persona === "new" ? [] : [BERRY_BOT, AFK_BOT, SPARE_ALT];
  const bots = persona === "admin" ? [...mine, MINER, STAR_COLLECTOR] : mine;
  const waits: Account = {
    name: "AfkBot2",
    edition: "java",
    tile: 6,
    state: "approval",
    sharedBy: null,
    sharedWith: [],
  };
  const accounts: readonly Account[] =
    persona === "new"
      ? []
      : [
          accountOf(BERRY_BOT, {
            sharedWith: [{ who: "robin", may: "control", on: "23 December" }],
          }),
          // It stays online until it has to sign in again: the one thing here that needs its person.
          accountOf(AFK_BOT, { state: "sign-in" }),
          accountOf(SPARE_ALT),
          ...(persona === "admin"
            ? [
                accountOf(MINER),
                accountOf(STAR_COLLECTOR, {
                  sharedWith: [
                    { who: "kim", may: "view", on: "21 December" },
                    { who: "sam", may: "manage", on: "21 December" },
                  ],
                }),
              ]
            : [waits]),
        ];
  return {
    persona,
    me,
    clock: NOW,
    speed: 1,
    life: LIFE,
    nextId: 1000,
    bots,
    accounts,
    approvals: [{ name: "AfkBot4", edition: "java", by: "robin", at: at(14, 12) }],
    people: PEOPLE,
    invites: [{ id: "invite-1", role: "Member", by: "alex", expiresAt: NOW + 2 * 24 * 3600 }],
    events: persona === "new" ? [] : pastEvents(me, persona === "admin"),
    running: {},
    open: null,
    faults: [],
    presets: null,
    setup: null,
    facts: null,
    chat: null,
    view: null,
    bedrock: null,
    ready: persona !== "new",
    playsOn: "hugo",
    fresh: null,
  };
}

/** The names a newly linked account gets, the first free one that's none of `not`. */
export function nextName(world: World, not: readonly string[] = []): string {
  const taken = new Set([
    ...not,
    ...world.accounts.map((account) => account.name),
    ...world.approvals.map((approval) => approval.name),
  ]);
  let number = 1;
  while (taken.has(`AfkBot${number}`)) {
    number += 1;
  }
  return `AfkBot${number}`;
}

/**
 * The bot a newly linked account becomes: stopped, with nothing done yet. What it has shows once it was
 * online: until then nobody knows it.
 */
export function newBot(name: string, server: ServerId, clock: number, at: number): Bot {
  return {
    ...PLAIN,
    name,
    server,
    since: clock,
    tile: tileFor(at),
    balance: 1_000,
    slots: slots([bread(8)], []),
    unseen: true,
  };
}

/** The colours in turn, so two neighbours never share one. */
export function tileFor(at: number): TileColour {
  const colours: readonly TileColour[] = [1, 3, 5, 2, 4, 6];
  return colours[at % colours.length] ?? 1;
}
