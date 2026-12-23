// The fake fleets D3 starts with: D1's bots, each with the same doings said in an option's own way. The
// setups of the three options can't be turned into each other, so switching the option starts over: all
// three are played from the same balances, inventories, counters and clock.
import type { ActivityOption } from "../frame/choices";
import { made } from "../shared/world/items";
import { seed } from "../shared/world/seed";
import { freshTurns, PRESSED } from "../shared/world/turns";
import type { BotTurns, Plan, Tally } from "../shared/world/turnTypes";
import type { Bot, FleetEvent, Item, Persona, World } from "../shared/world/types";
import { PLAIN_JOBS, planOfJobs } from "./a/plan";
import { PLAIN_TEMPLATES, planOfTemplates } from "./b/templates";
import { newLine, PLAIN_ROUTINE, planOfRoutine } from "./c/lines";
import type { JobSetup, Own, RoutineSetup, TemplateSetup } from "./own";

const BERRIES = ["Sweet berries"];
const MAIN = "AfkMain";

/** What `own` makes a bot do. */
export function planOf(own: Own): Plan {
  switch (own.face) {
    case "a":
      return planOfJobs(own);
    case "b":
      return planOfTemplates(own);
    case "c":
      return planOfRoutine(own);
  }
}

const JOBS: Record<string, Partial<JobSetup>> = {
  BerryBot: {
    job: "sell",
    known: ["afk", "sell"],
    spots: { sell: { x: 131, y: 64, z: -298 } },
    sell: { items: BERRIES, every: 5, meanwhile: "right" },
    payout: { ...PLAIN_JOBS.payout, on: true, to: MAIN, by: "above", above: 300_000_000 },
    eat: { on: true, below: 14 },
  },
  SpareAlt: {
    job: "place",
    known: ["afk", "place"],
    spots: { place: { x: -40, y: 71, z: 220 } },
    place: { block: "Stone", everyS: 2 },
    payout: { ...PLAIN_JOBS.payout, on: true, to: MAIN, by: "above", above: 2_000_000 },
  },
  Miner_2: {
    job: "mine",
    known: ["afk", "mine"],
    spots: { mine: { x: 512, y: 12, z: 77 } },
    mine: { blocks: ["Stone", "Coal ore"], sparesTool: true },
    eat: { on: true, below: 14 },
  },
  StarCollector: {
    job: "click",
    known: ["afk", "click"],
    click: { button: "left", everyMs: 1_500, holds: null },
    stars: { on: true, from: 6_400 },
  },
};

const TEMPLATE_SETUPS: Record<string, Partial<TemplateSetup>> = {
  BerryBot: {
    template: "farm-and-sell",
    background: [{ template: "eat", on: true }],
    quick: ["sell-now", "pay-out-now", "check-balance"],
    values: {
      "farm-and-sell": {
        items: BERRIES,
        payout: "above",
        to: MAIN,
        above: 300_000_000,
        position: { x: 131, y: 64, z: -298 },
      },
      "sell-now": { items: BERRIES },
      "pay-out-now": { to: MAIN },
    },
  },
  SpareAlt: {
    background: [{ template: "pay-out", on: true }],
    values: { "pay-out": { to: MAIN, when: "above", above: 2_000_000 } },
  },
  Miner_2: {
    template: "cobble-gen",
    background: [{ template: "eat", on: true }],
    quick: [],
    values: { "cobble-gen": { position: { x: 512, y: 12, z: 77 } } },
  },
  StarCollector: {
    template: "mob-grinder",
    background: [{ template: "stars-to-spawners", on: true }],
    values: { "stars-to-spawners": { from: 6_400 } },
  },
};

const ROUTINES: Record<string, Partial<RoutineSetup>> = {
  BerryBot: {
    first: "hold",
    spot: { x: 131, y: 64, z: -298 },
    lines: [
      newLine("sell", "sell-1", { items: BERRIES }),
      newLine("payout", "payout-1", { to: MAIN, by: "level", level: 300_000_000 }),
      newLine("eat", "eat-1"),
    ],
  },
  SpareAlt: {
    first: "place",
    spot: { x: -40, y: 71, z: 220 },
    block: "Stone",
    lines: [newLine("payout", "payout-1", { to: MAIN, by: "level", level: 2_000_000 })],
  },
  Miner_2: {
    first: "mine",
    spot: { x: 512, y: 12, z: 77 },
    blocks: ["Stone", "Coal ore"],
    lines: [newLine("eat", "eat-1")],
  },
  StarCollector: {
    first: "hit",
    lines: [newLine("vendor", "vendor-1"), newLine("stars", "stars-1", { level: 6_400 })],
  },
};

/** What the bot `name` does at first, in `option`'s way. */
function ownOf(option: ActivityOption, name: string): Own {
  switch (option) {
    case "a":
      return { ...PLAIN_JOBS, ...JOBS[name] };
    case "b":
      return { ...PLAIN_TEMPLATES, ...TEMPLATE_SETUPS[name] };
    case "c":
      return { ...PLAIN_ROUTINE, ...ROUTINES[name] };
  }
}

const tally = (count: number, money: number, times: number): Tally => ({ count, money, times });

/** What the busy bots did before the prototype opened, under every option's keys. */
const DONE: Record<string, Partial<BotTurns>> = {
  BerryBot: {
    tally: {
      ...Object.fromEntries(
        ["sell", "farm-and-sell", "sell-1"].map((key) => [key, tally(18_432, 11_980_000, 62)]),
      ),
      "first:hold": tally(18_890, 0, 0),
    },
    at: { x: 131, y: 64, z: -298 },
  },
  SpareAlt: {
    front: { use: null, block: "Stone", falls: null },
    at: { x: -40, y: 71, z: 220 },
    willHang: true,
  },
  Miner_2: {
    tally: Object.fromEntries(
      ["mine", "cobble-gen", "first:mine"].map((key) => [key, tally(24_310, 0, 0)]),
    ),
    front: { use: null, block: "Stone", falls: null },
    at: { x: 512, y: 12, z: 77 },
  },
  StarCollector: {
    tally: Object.fromEntries(
      ["click", "mob-grinder", "first:hit"].map((key) => [key, tally(0, 0, 4_020)]),
    ),
    front: { use: null, block: "Stone", falls: null },
    at: { x: 9, y: 80, z: 14 },
  },
};

/**
 * What AfkBot1 has in D3: far below the 10M a payout by amount begins with, so whoever sets up one by
 * time sees that one, and no other.
 */
const LITTLE = 1_240_000;

const berries = (many: number): Item => made("Sweet berries", many);

/** AfkBot1 has berries to sell in D3, the first task somebody tries. */
function carried(bot: Bot): readonly (Item | null)[] {
  const slots = bot.slots.map((slot) =>
    slot?.about === "Not sold by any job" ? made(slot.name, slot.count) : slot,
  );
  if (bot.name !== "AfkBot1") {
    return slots;
  }
  const [, , , , ...rest] = slots;
  return [berries(64), berries(64), berries(64), berries(40), ...rest];
}

/**
 * An event in words that fit every option: only A calls what a bot does its job, and a payout says who
 * got it and why. BerryBot's old payouts are left out: here one sends everything, above 300M.
 */
function reworded(event: FleetEvent, option: ActivityOption): readonly FleetEvent[] {
  if (event.kind === "payout") {
    const phrase = `${event.phrase} to ${MAIN}: ${PRESSED}`;
    return event.bot === "BerryBot" ? [] : [{ ...event, phrase }];
  }
  return [inOwnWords(event, option)];
}

function inOwnWords(event: FleetEvent, option: ActivityOption): FleetEvent {
  return event.kind === "job" && option !== "a" && event.bot !== null
    ? { ...event, phrase: `changed what ${event.bot} does` }
    : event;
}

/** The world `persona` starts D3's `option` in. */
export function startActivity(persona: Persona, option: ActivityOption): World {
  const world = seed(persona);
  const turnsOf = (name: string): BotTurns => {
    const own = ownOf(option, name);
    return freshTurns({ own, plan: planOf(own), ...DONE[name] }, world.clock);
  };
  const emptySlots = Array.from({ length: 31 }, () => null);
  return {
    ...world,
    bots: world.bots.map((bot) => ({
      ...bot,
      balance: bot.name === "AfkBot1" ? LITTLE : bot.balance,
      slots: carried(bot),
      turns: turnsOf(bot.name),
    })),
    events: world.events.flatMap((event) => reworded(event, option)),
    // A new friend's first bot is called AfkBot1 too.
    fresh: {
      balance: LITTLE,
      slots: [berries(64), berries(64), berries(30), made("Bread", 8), null, ...emptySlots],
      turns: turnsOf(""),
    },
  };
}
