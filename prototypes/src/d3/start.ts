// The made-up bots with a job each (D3): what each does, has done and carries.
import { made } from "../shared/world/items";
import { seed } from "../shared/world/seed";
import { freshTurns } from "../shared/world/turns";
import type { BotTurns } from "../shared/world/turnTypes";
import type { Bot, Item, Persona, World } from "../shared/world/types";
import { chatOf, doneBefore, EVENING, JOB_SETUPS, pastOf } from "./a/past";
import { PLAIN_JOBS, planOfJobs } from "./a/plan";
import type { JobSetup } from "./own";

/**
 * What AfkBot1 has: far below the 10M a payout by amount begins with, so whoever sets up one by
 * time sees that one, and no other.
 */
const LITTLE = 1_240_000;

const berries = (many: number): Item => made("Sweet berries", many);

/** AfkBot1 has berries to sell, the first thing somebody tries. */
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

/** Miner_2 is on the server with a preset, since it sells for sam. */
function sellsHere(bot: Bot, clock: number): Bot {
  const own = { ...bot, chat: chatOf(bot, clock) };
  return bot.name === "Miner_2"
    ? {
        ...own,
        server: "hugo",
        job: "sell",
        balance: EVENING + (bot.turns?.tally.sell?.money ?? 0),
        stars: 118,
        slots: bot.slots.map((slot, at) => (at > 8 && slot?.name === "Coal" ? null : slot)),
      }
    : own;
}

/** The made-up fleet for `persona`, each bot with its job. */
export function startActivity(persona: Persona): World {
  const world = seed(persona);
  const turnsOf = (name: string): BotTurns => {
    const own: JobSetup = { ...PLAIN_JOBS, ...JOB_SETUPS[name] };
    return freshTurns(
      { own, plan: planOfJobs(own), ...doneBefore(name, world.clock) },
      world.clock,
    );
  };
  const emptySlots = Array.from({ length: 31 }, () => null);
  const bots = world.bots.map((bot) => ({
    ...bot,
    balance: bot.name === "AfkBot1" ? LITTLE : bot.balance,
    slots: carried(bot),
    turns: turnsOf(bot.name),
  }));
  return {
    ...world,
    bots: bots.map((bot) => sellsHere(bot, world.clock)),
    events: pastOf(world.events, bots, world.clock),
    // A new friend's first bot is called AfkBot1 too.
    fresh: {
      balance: LITTLE,
      slots: [berries(64), berries(64), berries(30), made("Bread", 8), null, ...emptySlots],
      turns: turnsOf(""),
    },
  };
}
