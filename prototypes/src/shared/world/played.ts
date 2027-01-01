// The times somebody played as the bot: from when to when, which of the chat's lines are theirs, and what that
// leaves for whoever may not read them. What a player types and gets whispered is theirs: a home's place, a
// friend's name, on some servers a password.
import { timeOfDay } from "../format";
import type { RoomLine } from "./chatRules";
import { saidThere } from "./room";
import type { Bot, Item, World } from "./types";
import type { Played } from "./viewTypes";

/** `sam plays since 14:02`, and afterwards `sam played from 14:02 to 14:20`. */
export const playedWords = ({ by, since, until }: Played): string =>
  until === null
    ? `${by} plays since ${timeOfDay(since)}`
    : `${by} played from ${timeOfDay(since)} to ${timeOfDay(until)}`;

/** `played` with a game more, or with the open one over, as `bot` is now; the same list where nothing changed. */
export function withGame(
  played: readonly Played[],
  bot: Bot | undefined,
  { clock, nextId, me }: Pick<World, "clock" | "nextId" | "me">,
): readonly Played[] {
  const last = played.at(-1);
  const open = last?.until === null ? last : undefined;
  const by = bot?.state === "taken" ? (bot.playedBy ?? me) : null;
  if (open?.by === by || (open === undefined && by === null)) {
    return played;
  }
  const over =
    open === undefined ? played : [...played.slice(0, -1), { ...open, until: clock, to: nextId }];
  return by === null ? over : [...over, { by, since: clock, until: null, from: nextId, to: null }];
}

/** The chat for who may only know that somebody played: one line in the place of all that came meanwhile. */
export function withoutPlayed(
  lines: readonly RoomLine[],
  played: readonly Played[],
): readonly RoomLine[] {
  const gameOf = ({ id }: RoomLine) =>
    played.find(({ from, to }) => id >= from && (to === null || id < to));
  const left = lines.filter((line) => gameOf(line) === undefined);
  // Before the first line that's kept nobody says what's missing.
  const first = lines[0]?.id ?? 0;
  const said = played
    .filter(({ to }) => to === null || to > first)
    .map((one): RoomLine => {
      const at = one.until ?? one.since;
      return {
        id: one.from - 0.5,
        at,
        real: 0,
        time: timeOfDay(at),
        kind: "system",
        from: null,
        text: playedWords(one),
        isApps: true,
      };
    });
  return [...left, ...said].toSorted((one, other) => one.id - other.id);
}

/** What comes and goes in the chat of whoever plays, at so many real seconds: some of it is nobody else's. */
const SAID = [
  { at: 2, kind: "whisper", from: "NightOwl", text: "is your base near the river?" },
  { at: 4.5, kind: "own", from: null, text: "yes, come over" },
  { at: 7, kind: "system", from: null, text: "Your home “farm” is at 131, 64, -298." },
] as const;

/** The next made-up line of a game that has gone on for `seconds`, after the first `typed` of them. */
export function typedNow(world: World, name: string, seconds: number, typed: number): World {
  const line = SAID[typed];
  return line === undefined || seconds < line.at ? world : saidThere(world, name, line);
}
export const isTyped = (seconds: number, typed: number): boolean =>
  seconds >= (SAID[typed]?.at ?? Number.POSITIVE_INFINITY);

const sumOf = (slots: Bot["slots"]): ReadonlyMap<string, number> => {
  const sums = new Map<string, number>();
  for (const { name, count } of slots.filter((slot): slot is Item => slot !== null)) {
    sums.set(name, (sums.get(name) ?? 0) + count);
  }
  return sums;
};

/** What a bot has less than `before`: `64 sweet berries and 4 bread less`; null where nothing is missing. */
export function lessWords(before: Bot["slots"], now: Bot["slots"]): string | null {
  const has = sumOf(now);
  const less = [...sumOf(before)]
    .map(([name, many]) => ({ name, many: many - (has.get(name) ?? 0) }))
    .filter(({ many }) => many > 0)
    .map(({ name, many }) => `${many} ${name.toLowerCase()}`);
  return less.length === 0 ? null : `${less.join(" and ")} less`;
}
