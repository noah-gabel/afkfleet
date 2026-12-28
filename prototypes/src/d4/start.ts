// The fake fleet D4 starts with: D6's, past its first run, with a person whose Minecraft and pictures are set
// up. BerryBot is online and selling, its bread lies in the main rows and its offhand is empty: that's where
// the task begins, in all three options alike. One bot was linked just now and never was online.
import { PLAIN_JOBS } from "../d3/a/plan";
import { planOf } from "../d3/start";
import { startSetup } from "../d6/start";
import type { NewRole } from "../frame/choices";
import { type BotFacts, factsAtStart } from "../shared/world/facts";
import { made } from "../shared/world/items";
import { newBot } from "../shared/world/seed";
import { freshTurns } from "../shared/world/turns";
import type { Account, Bot, FleetEvent, Item, Persona, World } from "../shared/world/types";

/** The bot whose page the topic opens. */
export const OPENS = "BerryBot";
/** The one that was never online. */
const NEVER = "SproutBot";

/** How many uses a new one has, as the game has it. */
const USES: Readonly<Record<string, number>> = {
  "Diamond pickaxe": 1_561,
  "Iron axe": 250,
  "Iron helmet": 165,
  "Iron chestplate": 240,
  "Iron leggings": 225,
  "Iron boots": 195,
};

const ENCHANTED: Readonly<Record<string, readonly string[]>> = {
  "Diamond pickaxe": ["Efficiency V", "Unbreaking III", "Mending"],
  "Iron chestplate": ["Protection II"],
  "Iron boots": ["Feather Falling III", "Unbreaking I"],
};

/** `40 % left`, which D1's items say, as the uses the bot tells. */
function worn(item: Item | null): Item | null {
  if (item === null) {
    return null;
  }
  const most = USES[item.name];
  const share = Number.parseInt(item.about, 10) / 100;
  const enchantments = ENCHANTED[item.name];
  return {
    ...item,
    ...(most === undefined ? {} : { stack: 1, uses: { left: Math.round(most * share), most } }),
    ...(enchantments === undefined ? {} : { enchantments }),
  };
}

const berries = (many: number) => made("Sweet berries", many);
const PICKAXE: Item = {
  ...made("Diamond pickaxe", 1),
  title: "Bush Whacker",
  about: "41 % left",
};
const POTION: Item = {
  ...made("Potion of Strength", 1),
  icon: "potion",
  stack: 1,
  lore: ["Strength (3:00)", "+3 attack damage"],
};
const VOUCHER: Item = {
  ...made("Shop voucher", 3),
  title: "Voucher: one free sale",
  lore: ["Hold it and type /sell.", "Not for sale, not to be traded."],
};

/** What BerryBot carries: six kinds it keeps, so its farm fills the bag as often as in D3. */
const HOTBAR: readonly (Item | null)[] = [
  berries(64),
  berries(64),
  berries(64),
  berries(23),
  null,
  null,
  POTION,
  worn(PICKAXE),
  VOUCHER,
];
const BAG: readonly (Item | null)[] = Array.from({ length: 27 }, (_, at) =>
  at < 12
    ? berries(64)
    : at === 16
      ? made("Wheat seeds", 48)
      : at === 21
        ? made("Bread", 12)
        : at === 26
          ? made("Apple", 5)
          : null,
);

/**
 * The one with two stacks of the same that both have room: put onto each other, they change places. The
 * second lies where its iron was, so its quarry fills as many slots as before.
 */
const TWO_STACKS = "Miner_2";
const inTwoStacks = (slots: Bot["slots"]): Bot["slots"] =>
  slots.map((slot) =>
    slot?.name === "Coal"
      ? { ...slot, count: 20 }
      : slot?.name === "Iron ingot"
        ? made("Coal", 38)
        : slot,
  );

const equipped = (bot: Bot): Bot =>
  bot.name === OPENS
    ? {
        ...bot,
        slots: [...HOTBAR, ...BAG],
        worn: [...bot.worn.slice(0, 4).map(worn), null],
      }
    : {
        ...bot,
        slots: (bot.name === TWO_STACKS ? inTwoStacks(bot.slots) : bot.slots).map(worn),
        worn: bot.worn.map(worn),
      };

/** What each bot's sidebar says besides its money and its stars. */
const SIDEBARS: Readonly<Record<string, BotFacts["sidebar"]>> = {
  BerryBot: {
    gems: 1_204,
    kills: 3,
    deaths: 17,
    clan: "Berries",
    ping: 43,
    keyall: 728,
    played: 14 * 1_440 + 6 * 60 + 12,
  },
  Miner_2: {
    gems: 310,
    kills: 0,
    deaths: 4,
    clan: "Diggers",
    ping: 41,
    keyall: 728,
    played: 6 * 1_440 + 19 * 60,
  },
};

/** The first chest BerryBot opens by itself, in real seconds: nobody has to hurry before it. */
const FIRST_CHEST = 45;

function neverOnline(clock: number, at: number): Bot {
  const own = { ...PLAIN_JOBS, job: "afk", known: ["afk"] } as const;
  return {
    ...newBot(NEVER, "hugo", clock - 12 * 60, at),
    turns: freshTurns({ own, plan: planOf(own) }, clock),
  };
}

/** The world `persona` starts D4 in. */
export function startPage(persona: Persona, newRole: NewRole): World {
  const world = startSetup(persona, newRole);
  const { setup, clock } = world;
  if (setup === null || persona === "new") {
    return { ...world, facts: { bots: {}, lostSince: null, dice: 11 } };
  }
  const fresh = neverOnline(clock, world.bots.length);
  const bots = [...world.bots.map(equipped), fresh];
  const account: Account = {
    name: fresh.name,
    edition: fresh.edition,
    tile: fresh.tile,
    state: "linked",
    sharedBy: null,
    sharedWith: [],
  };
  const linked: FleetEvent = {
    id: 0,
    day: 0,
    time: "14:20",
    kind: "account",
    subject: world.me,
    phrase: `linked the account ${fresh.name}`,
    who: world.me,
    bot: fresh.name,
  };
  return {
    ...world,
    bots,
    accounts: [...world.accounts, account],
    events: [...world.events, linked]
      .toSorted((one, other) => one.day - other.day || other.time.localeCompare(one.time))
      .map((event, at) => ({ ...event, id: at + 1 })),
    setup: {
      ...setup,
      pictures: "found",
      picturesVersion: setup.version,
      minecraft: {
        launcher: "prism",
        instance: null,
        version: setup.version,
        workedAt: clock - 26 * 3_600,
      },
      guide: { ...setup.guide, later: [] },
    },
    facts: {
      bots: Object.fromEntries(
        bots.map((bot) => [
          bot.name,
          factsAtStart(bot, {
            ...(SIDEBARS[bot.name] === undefined ? {} : { sidebar: SIDEBARS[bot.name] }),
            ...(bot.name === OPENS ? { chestAt: FIRST_CHEST } : {}),
          }),
        ]),
      ),
      lostSince: null,
      dice: 11,
    },
  };
}
