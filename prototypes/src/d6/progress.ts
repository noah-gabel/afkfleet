// How far the setup is, read from what there is: a bot, its server, its job, an admin's word, and what this
// PC knows. Nothing is ticked by hand, and nothing is kept twice. The options read it here.
import { isOnline, isUnfinished } from "../shared/bot/state";
import type { Bot, World } from "../shared/world/types";

/** The person's own bots, those others shared left out. */
const ownBots = (world: World): readonly Bot[] => world.bots.filter((bot) => bot.sharedBy === null);

/** The bot the setup is about, how far it is, and what's left of the rest. */
export interface Progress {
  /** The one that's furthest; null while there's none. */
  bot: string | null;
  /** Who refused its account; null if nobody did. */
  refusedBy: string | null;
  isAdded: boolean;
  hasServer: boolean;
  /** Its person has pressed Start. */
  isStarted: boolean;
  /** It was started, and begins once an admin has approved it. */
  waits: boolean;
  /** Nothing about the bot is left, for its person or for an admin. */
  runs: boolean;
  /** `untested`: it's set up, and no game has arrived that way yet. */
  minecraft: "none" | "untested" | "works";
  /** The person has said which they want. */
  hasPictures: boolean;
}

const FAR = { server: 1, job: 2, start: 3 } as const;
const [REFUSED, WAITS, RUNS] = [0, 4, 5] as const;

export function progressOf(world: World): Progress {
  const { setup } = world;
  const wants = setup?.wants ?? {};
  const far = (bot: Bot): number => {
    const next = wants[bot.name];
    return next !== undefined
      ? FAR[next]
      : bot.state === "refused"
        ? REFUSED
        : isUnfinished(bot)
          ? WAITS
          : RUNS;
  };
  const [bot] = [...ownBots(world)].sort((one, other) => far(other) - far(one));
  const step = bot === undefined ? -1 : far(bot);
  const minecraft = setup?.minecraft ?? null;
  return {
    bot: bot?.name ?? null,
    refusedBy: bot !== undefined && step === REFUSED ? (setup?.refusedBy[bot.name] ?? null) : null,
    isAdded: step >= FAR.server,
    hasServer: step >= FAR.job,
    isStarted: step >= WAITS,
    waits: step === WAITS,
    runs: step === RUNS,
    minecraft: minecraft === null ? "none" : minecraft.workedAt === null ? "untested" : "works",
    hasPictures: (setup?.pictures ?? null) !== null,
  };
}

/** Whether nothing that has to be done is left. */
export const isBotDone = (world: World): boolean => progressOf(world).runs;

/** How many of the guide's steps after the door are left: the bot, its server, its job, and the two others. */
export function stepsLeft(world: World): number {
  const { isAdded, hasServer, isStarted, minecraft, hasPictures } = progressOf(world);
  return [isAdded, hasServer, isStarted, minecraft !== "none", hasPictures].filter(
    (isDone) => !isDone,
  ).length;
}

const DAY = 24 * 3_600;

/** Options D and E: the one thing that comes next. */
export type NextThing =
  /** `canWait`: there's something else it can say meanwhile. */
  | { is: "no-codes"; canWait: boolean }
  | { is: "first" }
  | { is: "refused"; bot: string; by: string }
  /** It's added and not started: the sheet was closed in the middle. */
  | { is: "unfinished"; bot: string }
  /** `isLong`: for more than a day. */
  | { is: "waits"; bot: string; isLong: boolean }
  | { is: "joins"; bot: string }
  /** Option E, once: it runs, and nothing was left for later. */
  | { is: "online"; bot: string }
  | { is: "minecraft"; bot: string }
  | { is: "pictures" };

/**
 * What the card says now. That no recovery codes are saved comes first, since without them a lost phone locks
 * the person out; put off, it takes its turn after everything else, and it's back at the next visit (D6-22).
 */
export function nextThing(world: World): NextThing | null {
  const other = nextOfTheSetup(world);
  return world.setup?.codes === "unsaved" && (!world.setup.codesLater || other === null)
    ? { is: "no-codes", canWait: other !== null }
    : other;
}

function nextOfTheSetup(world: World): NextThing | null {
  const { setup } = world;
  if (setup === null) {
    return null;
  }
  const { bot, refusedBy, isStarted, waits } = progressOf(world);
  if (bot === null) {
    // Whoever only has what others shared was never asked to add one, and may not want to.
    return world.bots.length === 0 ? { is: "first" } : null;
  }
  if (refusedBy !== null) {
    return { is: "refused", bot, by: refusedBy };
  }
  if (!isStarted) {
    return { is: "unfinished", bot };
  }
  const [own] = ownBots(world).filter((one) => one.name === bot);
  if (waits) {
    return { is: "waits", bot, isLong: own !== undefined && world.clock - own.since >= DAY };
  }
  const online = ownBots(world).find(isOnline);
  const wantsMinecraft = setup.minecraft === null && !setup.noThanks;
  if (setup.option === "e") {
    // It offers what was put off in the guide and nothing else, and all of it only once a bot runs.
    const { later } = setup.guide;
    if (online === undefined) {
      return !setup.isTold && own?.state === "starting" ? { is: "joins", bot } : null;
    }
    return wantsMinecraft && later.includes("minecraft")
      ? { is: "minecraft", bot: online.name }
      : setup.pictures === null && later.includes("pictures")
        ? { is: "pictures" }
        : setup.isTold
          ? null
          : { is: "online", bot: online.name };
  }
  if (wantsMinecraft) {
    return online === undefined
      ? own?.state === "starting"
        ? { is: "joins", bot }
        : null
      : { is: "minecraft", bot: online.name };
  }
  return setup.pictures === null ? { is: "pictures" } : null;
}
