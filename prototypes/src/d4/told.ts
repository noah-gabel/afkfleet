// What the page knows of a bot right now: each slot with what it last showed, health and hunger, the
// sidebar's lines, and why something isn't known. The options read all of it here and never the world, so
// they can't differ in it.
import { type PageSwitches, usePageSwitches, type ValueId } from "../frame/page";
import { useControls, useManages } from "../frame/rights";
import { isOnline, NEVER_ONLINE } from "../shared/bot/state";
import { usePreset, useReads } from "../shared/preset";
import {
  type Body,
  CELLS,
  carried,
  FADES_AFTER,
  factsOf,
  type Move,
  type Reading,
  readingOf,
  SAYS_FOR,
  WORN_FROM,
} from "../shared/world/facts";
import { serverNameOf } from "../shared/world/jobs";
import type { Bot, Item } from "../shared/world/types";
import { useWorld } from "../shared/world/world";

/**
 * How well something is known. `kept`: not any more, and it still shows what it was. `faded`: that's longer
 * than ten seconds ago. `never`: nothing ever came.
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
  quiet: Quiet | null;
  /** Everything but the armor and the offhand is known: a chest or a menu is open. */
  isChestOpen: boolean;
  move: Move | null;
  /** How the last move ended, for a few seconds. */
  said: { id: number; good: boolean; text: string } | null;
}

const EVERY = Array.from({ length: CELLS }, (_, at) => at);

export function useTold(bot: Bot): BotTold {
  const { world } = useWorld();
  const facts = factsOf(world, bot.name);
  const { now } = world.life;
  const quiet: Quiet | null =
    bot.unseen === true
      ? "never-online"
      : world.facts?.lostSince != null
        ? "no-fleet"
        : facts?.tooOld === true
          ? "too-old"
          : isOnline(bot) || bot.state === "reconnecting"
            ? null
            : "offline";
  const knownSince = (since: number | null): Known =>
    since === null ? "known" : now - since > FADES_AFTER ? "faded" : "kept";
  const all = carried(bot);
  const slots = EVERY.map((at): Told => {
    // In a topic without live facts everything is known.
    const item = facts === null ? (all[at] ?? null) : facts.told[at];
    return item === undefined || quiet === "never-online"
      ? { at, item: null, is: "never" }
      : { at, item, is: knownSince(facts?.gone[at] ?? null) };
  });
  const isGone = ({ is }: Told) => is === "kept" || is === "faded";
  const said = facts?.said ?? null;
  return {
    slots,
    body: quiet === "never-online" ? null : (facts?.body ?? null),
    bodyIs: facts?.body == null ? "never" : knownSince(facts.bodyGone),
    quiet,
    isChestOpen:
      quiet === null &&
      slots.slice(WORN_FROM).every(isGone) &&
      !slots.slice(0, WORN_FROM).every(isGone),
    move: facts?.move ?? null,
    said: said !== null && now - said.at < SAYS_FOR ? said : null,
  };
}

/** What the page says where nothing new comes; null where the bot's state says it already. */
export function quietWords(quiet: Quiet | null, bot: Bot): string | null {
  switch (quiet) {
    case "never-online":
      return NEVER_ONLINE;
    case "too-old":
      return `Nothing comes from ${bot.name}: the machine it runs on is too old for that. An admin has to update it. The bot goes on with its job.`;
    case "no-fleet":
      return "No connection to the fleet. What you see is the last known. It tries again by itself.";
    default:
      return null;
  }
}

/** The switches of the page; D4's start where another topic shows the same part. */
export function useSwitches(): PageSwitches {
  const page = usePageSwitches();
  if (page === null) {
    throw new Error("outside D4");
  }
  return page;
}

/** Why the person can't move an item of `bot` now; null if they can. */
export function useCannotMove(bot: Bot): string | null {
  const { moving } = useSwitches();
  const controls = useControls()(bot);
  const manages = useManages()(bot);
  const { quiet } = useTold(bot);
  if (!(moving === "manage" ? manages : controls)) {
    return `Moving items needs ${moving === "manage" ? "Manage" : "Control"}.`;
  }
  return quiet === "never-online"
    ? "Items can be moved once it's online."
    : quiet === "too-old"
      ? "Items can't be moved until its machine is updated."
      : bot.state === "online"
        ? null
        : "Items can be moved while it's online.";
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
  return ids.map((id) => readingOf(world, bot, id));
}

/** Why a line has nothing, as the words behind its dash. */
export const missingWords = (bot: Bot, label: string): string =>
  `${serverNameOf(bot)}'s sidebar has no line “${label}” now`;
