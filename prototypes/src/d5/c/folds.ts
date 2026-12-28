// Option C: which classes fold, what each is called, and the rows the stream is made of: the lines that stay
// whole, and one row for each class that folds, where its newest line stands.
import type { ChatSwitches } from "../../frame/chat";
import type { Read } from "../../shared/world/chatRules";
import type { KnownClass } from "../../shared/world/hugoRules";
import type { Mine } from "../../shared/world/room";

/** The classes that fold. */
export const FOLDS = ["sale", "announcement", "noise"] as const;
export type FoldId = (typeof FOLDS)[number];
const isFold = (id: string | undefined): id is FoldId => FOLDS.some((one) => one === id);

const SWITCH = { sale: "sales", announcement: "announcements", noise: "noise" } as const;

/** Whether the app folds a class, by the tuning panel; what a person set for themself comes on top. */
export const foldsAtAll = (switches: ChatSwitches, id: string): id is FoldId =>
  isFold(id) && switches[SWITCH[id]] === "fold";

export const isFolded = (
  switches: ChatSwitches,
  { unfolded }: Pick<Mine, "unfolded">,
  id: string,
): id is FoldId => foldsAtAll(switches, id) && !unfolded.includes(id);

/** What its lines are called, for one and for many, and in "Don't fold …". */
export const FOLD_WORDS: Readonly<Record<FoldId, { one: string; many: string; them: string }>> = {
  sale: { one: "sale", many: "sales", them: "the bot's sales" },
  announcement: { one: "announcement", many: "announcements", them: "announcements" },
  noise: { one: "line of noise", many: "lines of noise", them: "noise" },
};

/** What a class does with its lines, as "Chat rules" says it. */
export const DOES: Readonly<Record<KnownClass, string>> = {
  reply: "What the server answers the bot. Stays whole, with a mark.",
  money: "Paid out or paid in. Stays whole, and is highlighted.",
  said: "Whispered to the bot, or naming it. Highlighted, and counted on the chat's name.",
  sale: "What the bot sold by itself. Folds into one line that counts.",
  announcement: "What the server tells everybody. Folds into one quiet line.",
  noise: "Adverts and other people's business. Folds into one quiet line.",
  players: "What players say to each other. Stays as it is.",
};

export type Row =
  | { is: "line"; read: Read }
  /** `at`: the line in whose place it stands. */
  | { is: "fold"; id: FoldId; at: number; lines: readonly Read[] };

/** Where the folds stay while somebody is on the stream, and which line was the newest when that began. */
export interface Places {
  since: number | null;
  at: Readonly<Partial<Record<FoldId, number>>>;
}
export const NO_PLACES: Places = { since: null, at: {} };

/** The rows of `reads`. What's said to the bot, or names it, is never folded away. */
export function rowsOf(
  reads: readonly Read[],
  folded: (id: string) => boolean,
  places: Places,
): readonly Row[] {
  const lines = new Map<FoldId, Read[]>();
  const rows: Row[] = [];
  for (const read of reads) {
    const id = read.gives?.id;
    if (isFold(id) && folded(id) && read.toBot === null) {
      const all = lines.get(id);
      if (all === undefined) {
        lines.set(id, [read]);
      } else {
        all.push(read);
      }
    } else {
      rows.push({ is: "line", read });
    }
  }
  const { since } = places;
  const folds = [...lines].map(
    ([id, all]): Extract<Row, { is: "fold" }> => ({
      is: "fold",
      id,
      at:
        places.at[id] ??
        (since === null ? undefined : all.find((read) => read.id > since)?.id) ??
        all.at(-1)?.id ??
        0,
      lines: all,
    }),
  );
  const placeOf = (row: Row) => (row.is === "fold" ? row.at : row.read.id);
  return folds.length === 0
    ? rows
    : [...rows, ...folds].toSorted((one, other) => placeOf(one) - placeOf(other));
}

/** How many a fold counts: a sale is what the server answered, not what the bot sent for it. */
export const countOf = (lines: readonly Read[]): number =>
  lines.filter(({ origin }) => origin !== "bot").length;
