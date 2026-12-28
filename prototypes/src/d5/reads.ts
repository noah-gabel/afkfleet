// The chat of a bot as the app reads it: every line that came, in its order, with what the rules make of it.
// Nothing is left out here, and no option reads the chat in another way.
import { useMemo, useState } from "react";
import { useChatSwitches } from "../frame/chat";
import { type Read, type RoomLine, type RuleSet, readAll } from "../shared/world/chatRules";
import { type Mine, mineOf, setOf } from "../shared/world/room";
import type { Bot, Edition, ServerId, World } from "../shared/world/types";
import { useWorld } from "../shared/world/world";

const NONE: readonly RoomLine[] = [];
/** From how busy a server on a line comes, by the switch. */
const UP_TO = { calm: 1, busy: 2, very: 3 } as const;

interface Known {
  set: RuleSet;
  edition: Edition;
  bot: string;
  read: Read;
}
/** What was made of each line already: the same line stays the same thing, and isn't drawn again. */
const known = new WeakMap<RoomLine, Known>();

function read(
  lines: readonly RoomLine[],
  around: { set: RuleSet; edition: Edition; bot: string },
): readonly Read[] {
  return readAll(lines, around).map((made, at) => {
    const line = lines[at];
    if (line === undefined) {
      return made;
    }
    const before = known.get(line);
    if (
      before !== undefined &&
      before.set === around.set &&
      before.edition === around.edition &&
      before.bot === around.bot
    ) {
      return before.read;
    }
    known.set(line, { ...around, read: made });
    return made;
  });
}

/** The lines that came for `bot`, the oldest first. */
export function useReads(bot: Bot): readonly Read[] {
  const { world } = useWorld();
  const { busy } = useChatSwitches();
  const lines = world.chat?.rooms[bot.name] ?? NONE;
  const set = setOf(world, bot.server);
  const { name, edition } = bot;
  return useMemo(
    () =>
      read(
        lines.filter(({ level = 1 }) => level <= UP_TO[busy]),
        { set, edition, bot: name },
      ),
    [lines, busy, set, edition, name],
  );
}

/** How many lines back "the last lines" go, where a rule is made. */
export const LAST = 200;

/** The last lines as the game sent them, of those `reads` are made of. */
export function lastLines(world: World, bot: Bot, reads: readonly Read[]): readonly RoomLine[] {
  const from = reads.at(-LAST)?.id ?? 0;
  const known = new Set(reads.map(({ id }) => id));
  return (world.chat?.rooms[bot.name] ?? NONE).filter(({ id }) => id >= from && known.has(id));
}

/** The bot through which `server`'s lines are read where its rules are made. */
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
  const { keep } = useChatSwitches();
  return [
    mineOf(world, keep === "on"),
    (change) =>
      act({ type: "chat", step: { do: "mine", change: { ...onlyNow(world, keep), ...change } } }),
  ];
}

/** What isn't kept is forgotten with the first thing somebody sets in a new start of the app. */
function onlyNow(world: World, keep: "on" | "off"): Partial<Mine> {
  const { chip, unfolded } = mineOf(world, keep === "on");
  return { chip, unfolded };
}
