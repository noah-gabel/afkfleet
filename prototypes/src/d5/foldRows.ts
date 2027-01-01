// The rows the stream is made of: the lines that stay whole, and one row for each kind that's put away (D5-8),
// where its newest line stands.
import type { Read } from "../shared/world/chatRules";

/** Which fold a line belongs to, by its kind's look; null where it stays a line. */
export type GroupOf = (read: Read) => string | null;

export type Row =
  | { is: "line"; read: Read }
  /** `at`: the line in whose place it stands. `id`: its kind. */
  | { is: "fold"; id: string; at: number; lines: readonly Read[] };

/** Where the rows stay while somebody is on the stream, and which line was the newest when that began. */
export interface Places {
  since: number | null;
  at: Readonly<Partial<Record<string, number>>>;
}
export const NO_PLACES: Places = { since: null, at: {} };

/** The rows of `reads`. */
export function rowsOf(reads: readonly Read[], groupOf: GroupOf, places: Places): readonly Row[] {
  const many = new Map<string, Read[]>();
  const rows: Row[] = [];
  for (const read of reads) {
    const group = groupOf(read);
    if (group === null) {
      rows.push({ is: "line", read });
      continue;
    }
    const all = many.get(group);
    if (all === undefined) {
      many.set(group, [read]);
    } else {
      all.push(read);
    }
  }
  const { since } = places;
  const groups = [...many].map(
    ([id, lines]): Row => ({
      is: "fold",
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
  stays: (row: Extract<Row, { is: "fold" }>) => boolean,
): Places["at"] =>
  Object.fromEntries(
    rows.flatMap((row) => (row.is === "fold" && stays(row) ? [[row.id, row.at]] : [])),
  );
