// The chat of a bot as the app reads it: the lines it has loaded, in their order, with what the rules make of
// each. Every screen and every count goes by these same lines, and no option reads the chat in another way.
import { useMemo, useState } from "react";
import { useManages } from "../frame/rights";
import { count } from "../shared/format";
import { type Read, type RoomLine, type RuleSet, readAll } from "../shared/world/chatRules";
import { withoutPlayed } from "../shared/world/played";
import { loadedOf, type Mine, mineOf, PAGE, setOf } from "../shared/world/room";
import type { Bot, Edition, ServerId, World } from "../shared/world/types";
import { PLAYED } from "../shared/world/viewing";
import { useWorld } from "../shared/world/world";

const NONE: readonly RoomLine[] = [];
/** The made-up server could say more, or less: a line has the least it has to be this busy for. */
const BUSY = 2;

/** What was made of each line already: the same line stays the same thing, and isn't drawn again. */
const known = new WeakMap<RuleSet, Map<string, WeakMap<RoomLine, Read>>>();

function read(
  lines: readonly RoomLine[],
  around: { set: RuleSet; edition: Edition; bot: string },
): readonly Read[] {
  const ofSet = known.get(around.set) ?? new Map<string, WeakMap<RoomLine, Read>>();
  known.set(around.set, ofSet);
  const reader = `${around.edition} ${around.bot}`;
  const before = ofSet.get(reader) ?? new WeakMap<RoomLine, Read>();
  ofSet.set(reader, before);
  return readAll(lines, around, before);
}

/** Every line that came for `bot`, whether the app has loaded it or not, the oldest first. */
function useCame(bot: Bot): { lines: readonly RoomLine[]; reads: readonly Read[] } {
  const { world } = useWorld();
  const manages = useManages()(bot);
  const stored = world.chat?.rooms[bot.name] ?? NONE;
  const played = bot.name === PLAYED ? (world.view?.played ?? null) : null;
  // Below Manage, a time somebody played is one line: what they type and read is theirs.
  const room = useMemo(
    () => (manages || played === null ? stored : withoutPlayed(stored, played)),
    [manages, played, stored],
  );
  const set = setOf(world, bot.server);
  const { name, edition } = bot;
  const lines = useMemo(() => room.filter(({ level = 1 }) => level <= BUSY), [room]);
  const reads = useMemo(
    () => read(lines, { set, edition, bot: name }),
    [lines, set, edition, name],
  );
  return { lines, reads };
}

/** Of `lines`, those the app has: the pages it loaded. */
function useLoaded<T extends { id: number }>(bot: Bot, lines: readonly T[]): readonly T[] {
  const { world } = useWorld();
  const { chat } = world;
  return useMemo(
    () => (chat === null ? lines : loadedOf(chat, bot.name, lines)),
    [chat, bot.name, lines],
  );
}

/** Every line kept of `bot`'s chat, as the game sent it and as the app reads it. */
export const useStored = useCame;

/** The lines the app has for `bot`, the oldest first. */
export const useReads = (bot: Bot): readonly Read[] => useLoaded(bot, useCame(bot).reads);

/** How many lines "Look further back" goes through at a time. */
const FURTHER = 2_000;

/** The lines before those the app has, and how to load them. */
export function useEarlier(bot: Bot) {
  const { act } = useWorld();
  const { reads } = useCame(bot);
  const loaded = useReads(bot);
  const many = reads.length - loaded.length;
  const load = (pages: number) => act({ type: "chat", step: { do: "load", bot: bot.name, pages } });
  return {
    /** How many there are, which a real app couldn't know. */
    many,
    /** Loads the next page. */
    more: () => load(1),
    /** Loads as many pages as it takes to have the line `id`. */
    until: (id: number) => {
      const at = reads.findIndex((one) => one.id === id);
      if (at !== -1 && at < many) {
        // A few lines more, so that something stands before it.
        load(Math.ceil((many - at + 10) / PAGE));
      }
    },
  };
}

/** What a filter found further back than the lines the app has. */
export interface Further {
  /** The oldest line that was looked at. */
  back: number;
  time: string;
  /** How many were looked at. */
  through: number;
  isEnd: boolean;
}

/** "Look further back" of a filter, which `isUnder` lets through; what it finds is only in this filter. */
export function useFurther(bot: Bot, filter: string, isUnder: (read: Read) => boolean) {
  const { reads } = useCame(bot);
  const loaded = useReads(bot);
  const [looks, setLooks] = useState<Readonly<Record<string, Further>>>({});
  const looked = looks[filter] ?? null;
  const first = loaded[0]?.id ?? 0;
  const from = Math.min(first, looked?.back ?? first);
  const found = useMemo(
    () =>
      looked === null
        ? []
        : reads.filter((one) => one.id >= looked.back && one.id < first && isUnder(one)),
    [looked, first, reads, isUnder],
  );
  const look = () => {
    const next = reads.filter((one) => one.id < from).slice(-FURTHER);
    const oldest = next[0];
    if (oldest !== undefined) {
      setLooks({
        ...looks,
        [filter]: {
          back: oldest.id,
          time: oldest.time,
          through: (looked?.through ?? 0) + next.length,
          isEnd: next.length < FURTHER,
        },
      });
    }
  };
  const canLook = loaded.length < reads.length && looked?.isEnd !== true;
  return { found, looked, look: canLook ? look : null };
}

/** "48 of the 200 lines shown": the one way every count of lines is said. */
export const ofShown = (many: number, reads: readonly Read[]): string =>
  `${count(many)} of the ${count(reads.length)} lines shown`;

/** The bot through which `server`'s lines are read where an admin says how a player's line looks. */
export const readerOf = ({ bots, open }: World, server: ServerId): Bot | undefined =>
  bots.find((bot) => bot.name === open && bot.server === server) ??
  bots.find((bot) => bot.server === server && bot.state === "online");

/** The lines as they stand while "Pause updates" is on, with what came meanwhile counted. */
export function usePaused(reads: readonly Read[]) {
  const { world } = useWorld();
  const [held, setHeld] = useState<number | null>(null);
  const setPaused = (on: boolean) => setHeld(on ? (reads.at(-1)?.id ?? 0) : null);
  const shown = useMemo(
    () =>
      held === null
        ? reads
        : // What the person has the bot say is seen at once.
          reads.filter(({ id, by }) => id <= held || by === world.me),
    [reads, held, world.me],
  );
  return { shown, isPaused: held !== null, fresh: reads.length - shown.length, setPaused };
}

/** What the person set for themself, and how to change it. */
export function useMine(): [Mine, (change: Partial<Mine>) => void] {
  const { world, act } = useWorld();
  return [
    mineOf(world, true),
    (change) => act({ type: "chat", step: { do: "mine", isKept: true, change } }),
  ];
}
