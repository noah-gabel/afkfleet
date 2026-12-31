// Options C and D: which lines fold, and the rows the stream is made of: the lines that stay whole; one row for
// each kind that's put away, where its newest line stands; and one for an announcement that's said again, which
// counts. A line that was said to the bot, or that a preset never lets fold, is always a row of its own.
import type { ChatSwitches } from "../frame/chat";
import type { Read } from "../shared/world/chatRules";
import type { Mine } from "../shared/world/room";

/** What an option folds beside noise. */
export interface Folding {
  switches: Pick<ChatSwitches, "noise" | "sales" | "announcements">;
  mine: Pick<Mine, "unfolded">;
  /** Option C: the bot's sales are one line too. */
  hasSales: boolean;
  /** The mended chat: which fold a line belongs to, by its kind's look; null where it stays a line. */
  group?: (read: Read) => string | null;
}

/** Whether the kind of line `read` is of folds in this option; what a person set for themself comes on top. */
export function foldsAtAll({ switches, hasSales }: Folding, meaning: string | undefined): boolean {
  return meaning === "noise"
    ? switches.noise === "fold"
    : meaning === "sale" && hasSales && switches.sales === "fold";
}

export type Row =
  | { is: "line"; read: Read }
  /** `at`: the line in whose place it stands. `id`: its kind. */
  | { is: "fold"; id: string; at: number; lines: readonly Read[] }
  /** The same announcement, said again: its newest line, with how often it was said. */
  | { is: "repeat"; id: string; at: number; lines: readonly Read[] };

/** Where the rows stay while somebody is on the stream, and which line was the newest when that began. */
export interface Places {
  since: number | null;
  at: Readonly<Partial<Record<string, number>>>;
}
export const NO_PLACES: Places = { since: null, at: {} };

/** Which row of many lines `read` belongs to; null where it's one by itself. */
function groupOf(read: Read, folding: Folding): { is: "fold" | "repeat"; id: string } | null {
  if (folding.group !== undefined) {
    const id = folding.group(read);
    return id === null ? null : { is: "fold", id };
  }
  const { gives, rule, toBot, text } = read;
  if (gives === null || toBot !== null || rule?.stays === true) {
    return null;
  }
  if (gives.meaning === "announcement") {
    return folding.switches.announcements === "fold"
      ? { is: "repeat", id: `said ${text.trim()}` }
      : null;
  }
  return foldsAtAll(folding, gives.meaning) && !folding.mine.unfolded.includes(gives.id)
    ? { is: "fold", id: gives.id }
    : null;
}

/** The rows of `reads`. */
export function rowsOf(reads: readonly Read[], folding: Folding, places: Places): readonly Row[] {
  const many = new Map<string, { is: "fold" | "repeat"; lines: Read[] }>();
  const rows: Row[] = [];
  for (const read of reads) {
    const group = groupOf(read, folding);
    if (group === null) {
      rows.push({ is: "line", read });
      continue;
    }
    const all = many.get(group.id);
    if (all === undefined) {
      many.set(group.id, { is: group.is, lines: [read] });
    } else {
      all.lines.push(read);
    }
  }
  const { since } = places;
  const groups = [...many].map(
    ([id, { is, lines }]): Row => ({
      is,
      id,
      at:
        places.at[id] ??
        (since === null ? undefined : lines.find((read) => read.id > since)?.id) ??
        lines.at(-1)?.id ??
        0,
      lines,
    }),
  );
  const placeOf = (row: Row) => (row.is === "line" ? row.read.id : row.at);
  return groups.length === 0
    ? rows
    : [...rows, ...groups].toSorted((one, other) => placeOf(one) - placeOf(other));
}

/** Where the rows of `rows` stand that `stays` picks. */
export const placesOf = (
  rows: readonly Row[],
  stays: (row: Exclude<Row, { is: "line" }>) => boolean,
): Places["at"] =>
  Object.fromEntries(
    rows.flatMap((row) => (row.is !== "line" && stays(row) ? [[row.id, row.at]] : [])),
  );

/** Those of `lines` that came: a sale is what the server answered, not what the bot sent for it. */
export const cameOf = (lines: readonly Read[]): readonly Read[] =>
  lines.filter(({ writer }) => writer !== "bot");
