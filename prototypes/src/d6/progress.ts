// How far the setup is, read from what there is: a bot, its server, its job, and what this PC knows. Nothing
// is ticked by hand, and nothing is kept twice.
import { isUnfinished } from "../shared/bot/state";
import type { Bot, World } from "../shared/world/types";

/** The person's own bots, those others shared left out. */
const ownBots = (world: World): readonly Bot[] => world.bots.filter((bot) => bot.sharedBy === null);

/** The bot the setup is about, how far it is, and what's left of the rest. */
export interface Progress {
  /** The one that's furthest; null while there's none. */
  bot: string | null;
  isAdded: boolean;
  /** It's added, and an admin has to approve its account. */
  waits: boolean;
  hasServer: boolean;
  isStarted: boolean;
  /** `untested`: it's set up, and no game has arrived that way yet. */
  minecraft: "none" | "untested" | "works";
  /** The person has said which they want. */
  hasPictures: boolean;
}

const FAR = { approval: 0, server: 1, job: 2, start: 3 } as const;

export function progressOf(world: World): Progress {
  const { setup } = world;
  const wants = setup?.wants ?? {};
  const far = (bot: Bot) => {
    const next = wants[bot.name];
    return next === undefined ? (isUnfinished(bot) ? 1 : 4) : FAR[next];
  };
  const [bot] = [...ownBots(world)].sort((one, other) => far(other) - far(one));
  const step = bot === undefined ? -1 : far(bot);
  const minecraft = setup?.minecraft ?? null;
  return {
    bot: bot?.name ?? null,
    isAdded: step >= 1,
    waits: step === 0,
    hasServer: step >= 2,
    isStarted: step >= 4,
    minecraft: minecraft === null ? "none" : minecraft.workedAt === null ? "untested" : "works",
    hasPictures: (setup?.pictures ?? null) !== null,
  };
}

/** Whether nothing that has to be done is left. */
export const isBotDone = (world: World): boolean => progressOf(world).isStarted;

/** How many of the guide's steps after the door are left: the bot, its server, its job, and the two others. */
export function stepsLeft(world: World): number {
  const { isAdded, waits, hasServer, isStarted, minecraft, hasPictures } = progressOf(world);
  return [isAdded || waits, hasServer, isStarted, minecraft !== "none", hasPictures].filter(
    (isDone) => !isDone,
  ).length;
}
