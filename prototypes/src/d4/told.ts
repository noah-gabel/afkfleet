// What the page knows of a bot right now: each slot with what it last showed, health and hunger, the
// sidebar's lines, where it stands, and why something isn't known. The options read all of it here and never
// the world, so they can't differ in it.
import { restLine } from "../d3/a/jobs";
import { lower } from "../d3/shared/words";
import { type PageSwitches, usePageSwitches, type ValueId } from "../frame/page";
import { useControls, useManages } from "../frame/rights";
import { isOnline, NEVER_ONLINE } from "../shared/bot/state";
import { usePreset, useReads } from "../shared/preset";
import {
  areValuesKnown,
  type Body,
  CELLS,
  carried,
  FADES_AFTER,
  factsOf,
  isLost,
  type Move,
  type Reading,
  readingOf,
  SAYS_FOR,
  WORN_FROM,
} from "../shared/world/facts";
import { serverNameOf } from "../shared/world/jobs";
import { jobDoing } from "../shared/world/turns";
import type { Bot, Item } from "../shared/world/types";
import { useWorld } from "../shared/world/world";

/**
 * How well something is known. `kept`: not any more, and it still shows what it was. `faded`: that's longer
 * than ten seconds ago, or all of the page is what came last. `never`: nothing ever came.
 */
export type Known = "known" | "kept" | "faded" | "never";

export interface Told {
  at: number;
  /** Null for an empty slot. */
  item: Item | null;
  is: Known;
}

/** Why nothing new comes; null while it does. */
export type Quiet = "never-online" | "too-old" | "no-fleet" | "offline";

export interface BotTold {
  slots: readonly Told[];
  /** Null while nothing ever came. */
  body: Body | null;
  bodyIs: Known;
  /** Where it stands: once it isn't known it's likely to be wrong, so it isn't kept as a slot is. */
  place: "known" | "last" | "unknown";
  quiet: Quiet | null;
  /** There's nothing to show of its health, its items and its values: only why. */
  isHidden: boolean;
  /** All of it is what came last. */
  isLast: boolean;
  /** The values of its sidebar aren't known any more. */
  areValuesLast: boolean;
  /**
   * Everything but the armor and the offhand is known, so it has a menu open. `just`: for less than ten
   * seconds, and a bot that sells does that all the time: then nothing on the page changes.
   */
  menu: "just" | "open" | null;
  move: Move | null;
  /** How the last move ended, for a few seconds. */
  said: { id: number; good: boolean; text: string } | null;
}

/**
 * How what's only the last known looks, still to be read: a line, as slots and hearts have their own.
 * On the page it's the muted colour and never see-through: what's muted already would be too faint.
 */
export const FADED = {
  page: "italic text-muted-foreground",
  stage: "italic opacity-80",
};

const EVERY = Array.from({ length: CELLS }, (_, at) => at);
const isGone = ({ is }: Told) => is === "kept" || is === "faded";

export function useTold(bot: Bot): BotTold {
  const { world } = useWorld();
  const { stopped } = useSwitches();
  const facts = factsOf(world, bot.name);
  const { now } = world.life;
  const quiet: Quiet | null =
    bot.unseen === true
      ? "never-online"
      : isLost(world)
        ? "no-fleet"
        : facts?.tooOld === true
          ? "too-old"
          : isOnline(bot) || bot.state === "reconnecting"
            ? null
            : "offline";
  const isLast = quiet === "no-fleet" || quiet === "offline";
  const knownSince = (since: number | null): Known =>
    isLast ? "faded" : since === null ? "known" : now - since > FADES_AFTER ? "faded" : "kept";
  const all = carried(bot);
  const slots = EVERY.map((at): Told => {
    // In a topic without live facts everything is known.
    const item = facts === null ? (all[at] ?? null) : facts.told[at];
    return item === undefined || quiet === "never-online"
      ? { at, item: null, is: "never" }
      : { at, item, is: knownSince(facts?.gone[at] ?? null) };
  });
  const [main, worn] = [slots.slice(0, WORN_FROM), slots.slice(WORN_FROM)];
  const said = facts?.said ?? null;
  const placeGone = facts?.placeGone ?? null;
  return {
    slots,
    body: quiet === "never-online" ? null : (facts?.body ?? null),
    bodyIs: facts?.body == null ? "never" : knownSince(facts.bodyGone),
    // What was unknown when the connection went is no better known for that.
    place: isLast
      ? quiet === "no-fleet" && placeGone !== null
        ? "unknown"
        : "last"
      : placeGone === null
        ? "known"
        : "unknown",
    quiet,
    isHidden: quiet === "never-online" || (quiet === "offline" && stopped === "gone"),
    isLast,
    areValuesLast: isLast || !areValuesKnown(world, bot),
    menu:
      quiet === null && worn.every(isGone) && main.every(({ is }) => is === "known")
        ? worn.every(({ is }) => is === "faded")
          ? "open"
          : "just"
        : null,
    move: facts?.move ?? null,
    said: said !== null && now - said.at < SAYS_FOR ? said : null,
  };
}

/** What the page says where nothing new comes; null where the bot's state says it already. */
export function quietWords({ quiet, isHidden }: BotTold, bot: Bot): string | null {
  switch (quiet) {
    case "never-online":
      return NEVER_ONLINE;
    case "too-old":
      return `${bot.name}'s health, items and values can't be shown here: the machine it runs on is too old for that. An admin has to update it. The bot goes on with its job.`;
    case "no-fleet":
      return "No connection to the fleet. What you see is the last known, and nothing can be changed until it's back. It tries again by itself.";
    case "offline":
      return isHidden
        ? "It isn't online. Its health and what it carries show once it's back."
        : null;
    default:
      return null;
  }
}

/**
 * That a bot that's online isn't doing its job: why, and what that means. The one thing a person opens the app
 * for. Null while it works, and while it isn't online, which its state says. `goesOn`: it's about to.
 */
export function useNotAtWork(bot: Bot): { why: string; means: string; goesOn: boolean } | null {
  const { world } = useWorld();
  const { turns } = bot;
  if (bot.state !== "online" || turns === null) {
    return null;
  }
  const why =
    turns.fault !== null ? "Its job has a fault" : restLine(bot, world.clock, world.speed);
  if (why === null) {
    return null;
  }
  const doing = jobDoing(turns.plan);
  return {
    why,
    means: doing === "The job" ? "Its job waits." : `It isn't ${lower(doing)}.`,
    goesOn: turns.goesOnAt !== null && turns.fault === null,
  };
}

/** The switches of the page; D4's start where another topic shows the same part. */
export function useSwitches(): PageSwitches {
  const page = usePageSwitches();
  if (page === null) {
    throw new Error("outside D4");
  }
  return page;
}

/** Who can give a right on `bot` to somebody it's shared with. */
export const whoGives = ({ sharedBy }: Bot, right: string): string =>
  sharedBy === null
    ? `Someone with ${right} can give it to you.`
    : `${sharedBy} can give it to you.`;

/** Why the person can't move any item of `bot` now; null if they can. */
export function useCannotMove(bot: Bot, { quiet, slots }: BotTold): string | null {
  const { moving } = useSwitches();
  const controls = useControls()(bot);
  const manages = useManages()(bot);
  if (!(moving === "manage" ? manages : controls)) {
    const right = moving === "manage" ? "Manage" : "Control";
    return `To move its items you need ${right}. ${whoGives(bot, right)}`;
  }
  switch (quiet) {
    case "never-online":
      return "Its items can be moved once it's online.";
    case "no-fleet":
      return "Its items can't be moved without a connection to the fleet.";
    case "too-old":
      return "Its items can't be moved until its machine is updated.";
    case "offline":
      return "Its items can be moved once it's back online.";
    default:
  }
  if (bot.state === "taken") {
    return `${bot.playedBy === undefined ? "You're" : `${bot.playedBy} is`} playing as ${bot.name}. Its items can't be moved meanwhile.`;
  }
  if (slots.slice(0, WORN_FROM).every(({ is }) => is !== "known")) {
    return "Its items can't be moved while they aren't known.";
  }
  return bot.state === "online" ? null : "Its items can be moved once it's back online.";
}

/** Which of the lines `asked` there are for `bot`: null where no preset reads them, or none has come yet. */
export function useReadable(bot: Bot, asked: readonly ValueId[]): readonly ValueId[] | null {
  const reads = useReads()(bot);
  const isOn = usePreset()(bot) === "on";
  if (!isOn || bot.unseen === true) {
    return null;
  }
  // HugoSMP's preset reads all nine; one somebody made here reads what its two fields say.
  return asked.filter((id) =>
    reads.balance && reads.stars
      ? true
      : id === "balance"
        ? reads.balance
        : id === "stars" && reads.stars,
  );
}

/** The lines `ids` of `bot`'s sidebar, as its server writes them. */
export function useReadings(bot: Bot, ids: readonly ValueId[]): readonly Reading[] {
  const { world } = useWorld();
  const { isHidden } = useTold(bot);
  return ids.map((id) => (isHidden ? { id, is: "unknown" } : readingOf(world, bot, id)));
}

/** Why a line has nothing, as the words behind its dash. */
export const missingWords = (bot: Bot, label: string): string =>
  `${serverNameOf(bot)}'s sidebar has no line “${label}” now`;
