// The fake fleet D9 starts with: D3's option A as it was decided, and what the fleet knows of each server.
// HugoSMP has a preset that ships, with one value an admin corrected days ago. Example Survival has none, but
// kim made one and shared it, which AfkBot1 goes by. sam shared another for HugoSMP, and kim has a copy of
// her own on SpareAlt; Miner_2 is sam's, who shared it with her. alex, the Admin, also sees KelpBot, which is
// kim's: he manages it by his role, as he doesn't sam's, who is the Owner (D9-8).
import { FARM_PACE } from "../d3/a/past";
import { PLAIN_JOBS } from "../d3/a/plan";
import { planOf, startActivity } from "../d3/start";
import { made, withMore } from "../shared/world/items";
import { FARM_WORLD } from "../shared/world/post";
import {
  type Details,
  FIRST_VERSION,
  type OwnPreset,
  type PresetWorld,
  REAL,
} from "../shared/world/presets";
import { newBot } from "../shared/world/seed";
import { FIRST_SHIPPED, pickOf } from "../shared/world/servers";
import { freshTurns } from "../shared/world/turns";
import type { Account, Bot, ChatLine, FleetEvent, Persona, World } from "../shared/world/types";

/** HugoSMP's preset as it ships: the button's name isn't the one the server has. */
const SHIPPED: Details = { ...REAL.hugo, button: "Sell" };

/** Four days ago at 21:12. */
const CORRECTED = { text: REAL.hugo.button, who: "sam", at: (21.2 - 4 * 24) * 3_600 };

/** The copy only its owner sees. */
const KIMS_COPY: OwnPreset = {
  id: "own-kim-1",
  name: "My HugoSMP",
  owner: "kim",
  server: "hugo",
  version: 2,
  details: { ...REAL.hugo, balance: "/bal" },
  shared: false,
  copied: { version: FIRST_VERSION, details: REAL.hugo },
};

const SHARED: readonly OwnPreset[] = [
  {
    id: "own-kim-2",
    name: "Example Survival",
    owner: "kim",
    server: "example",
    version: 1,
    details: REAL.example,
    shared: true,
    copied: null,
  },
  {
    id: "own-sam-1",
    name: "HugoSMP, second commands",
    owner: "sam",
    server: "hugo",
    version: 1,
    details: { ...REAL.hugo, sell: "/sellmenu", balance: "/bal", auction: "/auction" },
    shared: true,
    copied: { version: FIRST_VERSION, details: REAL.hugo },
  },
];

function presetsOf(persona: Persona, me: string, bots: readonly Bot[]): PresetWorld {
  const own = persona === "user" ? [KIMS_COPY, ...SHARED] : SHARED;
  const goesBy: Readonly<Record<string, string>> = {
    AfkBot1: "own-kim-2",
    ...(persona === "user" ? { SpareAlt: "own-kim-1" } : {}),
  };
  return {
    real: REAL,
    shipped: { hugo: FIRST_SHIPPED(SHIPPED, { button: CORRECTED }) },
    own,
    picks: Object.fromEntries(
      bots.flatMap(({ name }) => {
        const preset = own.find((one) => one.id === goesBy[name]);
        return preset === undefined ? [] : [[name, pickOf(preset, me)]];
      }),
    ),
    takes: {},
    replies: [],
    declined: [],
    look: null,
    looked: [],
    payoutFirst: false,
  };
}

const EXAMPLE_CHAT: readonly [string, string | null, string][] = [
  ["11:20", null, "AfkBot1 joined the game"],
  ["11:41", "Pebble", "is AfkBot1 a person"],
  ["11:42", "Fern", "it stands there every day"],
  ["12:40", "Fern", "who dug the big hole by the lake"],
  ["12:41", "Pebble", "guess"],
  ["12:42", "Fern", "please leave the lake"],
  ["13:05", null, "Fern went to sleep. Sweet dreams!"],
  ["13:20", "Pebble", "new bridge is done"],
  ["13:21", "Fern", "it looks great"],
  ["14:22", "Fern", "it's so quiet"],
];

const KELP_CHAT: readonly [string, string | null, string][] = [
  ["13:05", null, "Welcome back, KelpBot!"],
  ["13:20", "Trader22", "who sells kelp"],
  ["13:21", "Player_7", "the shop buys it, it doesn't sell it"],
  ["14:20", null, "The next restart is at 23:20"],
];

const chat = (lines: typeof EXAMPLE_CHAT): readonly ChatLine[] =>
  lines.map(([time, from, text], at) => ({ id: at + 1, time, from, text }));

/** A Member's bot, as an Admin has it: kim never shared it, and alex manages it by his role. */
function membersBot(clock: number): Bot {
  const at = { x: 74.5, y: 63, z: 41.5 };
  const spot = { world: FARM_WORLD, spot: at, block: false, room: 1, waitS: 10 };
  const own = {
    ...PLAIN_JOBS,
    job: "sell",
    known: ["afk", "sell"],
    sell: { ...PLAIN_JOBS.sell, spot, items: ["Kelp"] },
  } as const;
  const { unseen: _never, ...bot } = newBot("KelpBot", "hugo", clock, 0);
  const { slots } = bot;
  return {
    ...bot,
    tile: 6,
    sharedBy: "kim",
    byRole: true,
    state: "online",
    since: 13 * 3_600 + 5 * 60,
    job: "sell",
    balance: 2_310_000,
    stars: 44,
    hunger: 16,
    slots: withMore(slots, "Kelp", 640).slots.with(8, made("Kelp", 12)),
    chat: chat(KELP_CHAT),
    turns: freshTurns(
      {
        own,
        plan: planOf(own),
        at,
        front: { use: "Kelp", block: "Stone", falls: "Kelp", pace: FARM_PACE },
      },
      clock,
    ),
  };
}

/** What sam shared with kim: a bot whose preset kim sees, whatever kim's right on it is. */
function sharedWithKim(persona: Persona) {
  if (persona !== "user") {
    return { bots: [], accounts: [], events: [] };
  }
  const { bots, accounts, events } = startActivity("admin", "a");
  const isIt = (name: string | null) => name === "Miner_2";
  return {
    bots: bots.filter((one) => isIt(one.name)),
    accounts: accounts.filter((one) => isIt(one.name)),
    events: events.filter((one) => isIt(one.bot)),
  };
}

/** AfkBot1 as D9 has it: on the server no preset ships for, and with nothing wrong with its account. */
const moved = (bot: Bot): Bot =>
  bot.name === "AfkBot1" ? { ...bot, server: "example", stars: 0, chat: chat(EXAMPLE_CHAT) } : bot;

/** What came with version 3, what was corrected in it, and what else happened to the presets. */
function versions(persona: Persona): readonly FleetEvent[] {
  const now = `goes by version ${FIRST_VERSION} of the HugoSMP preset now`;
  const event = (day: number, time: string, subject: string, phrase: string): FleetEvent => ({
    id: 0,
    day,
    time,
    kind: "preset",
    subject,
    phrase,
    who: null,
    bot: subject === "afkfleet" ? null : subject,
  });
  const by = (
    day: number,
    time: string,
    who: string,
    phrase: string,
    bot: string | null = null,
  ) => ({
    ...event(day, time, who, phrase),
    who,
    bot,
  });
  const isKim = persona === "user";
  const ofKelpBot = (day: number, time: string, kind: FleetEvent["kind"], phrase: string) => ({
    ...by(day, time, "kim", phrase, "KelpBot"),
    kind,
  });
  return [
    event(
      5,
      "06:14",
      "afkfleet",
      `was updated and brought version ${FIRST_VERSION} of the HugoSMP preset`,
    ),
    event(5, "06:14", "BerryBot", now),
    by(
      4,
      "21:12",
      "sam",
      "corrected the button that sells in the HugoSMP preset for the fleet, from “Sell” to “Sell all”",
    ),
    by(3, "19:20", "sam", "shared the preset “HugoSMP, second commands” with the fleet"),
    by(2, "18:40", "kim", "shared the preset “Example Survival” with the fleet"),
    by(
      1,
      "09:10",
      isKim ? "kim" : "alex",
      `changed what AfkBot1 goes by to ${isKim ? "their own" : "kim's"} preset “Example Survival”`,
      "AfkBot1",
    ),
    ...(isKim
      ? [
          by(1, "17:12", "kim", "changed the balance's command in the preset “My HugoSMP”"),
          by(
            1,
            "17:14",
            "kim",
            "changed what SpareAlt goes by to their own preset “My HugoSMP”",
            "SpareAlt",
          ),
        ]
      : [
          ofKelpBot(0, "13:05", "bot", "started KelpBot"),
          ofKelpBot(1, "21:55", "job", "changed KelpBot's job from AFK to Sell"),
          ofKelpBot(1, "21:50", "account", "linked the account KelpBot"),
        ]),
  ];
}

/** The world `persona` starts D9 in. */
export function startPresets(persona: Persona): World {
  const world = startActivity(persona, "a");
  const shared = sharedWithKim(persona);
  const bots = [
    ...world.bots.map(moved),
    ...shared.bots,
    ...(persona === "admin" ? [membersBot(world.clock)] : []),
  ];
  const events = [
    ...world.events.filter((one) => one.bot !== "AfkBot1" || one.kind !== "sale"),
    ...shared.events,
    ...(persona === "new" ? [] : versions(persona)),
  ];
  return {
    ...world,
    bots,
    people: world.people.map((one) =>
      one.name === "kim" ? { ...one, bots: "Owns KelpBot, may see StarCollector" } : one,
    ),
    accounts: [
      ...world.accounts.map(
        (one): Account => (one.name === "AfkBot1" ? { ...one, state: "linked" } : one),
      ),
      ...shared.accounts,
    ],
    events: events
      .toSorted((one, other) => one.day - other.day || other.time.localeCompare(one.time))
      .map((event, at) => ({ ...event, id: at + 1 })),
    presets: presetsOf(persona, world.me, bots),
  };
}
