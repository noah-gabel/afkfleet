// Option C: what each class the app knows does with its lines, and what a fold's lines are called.
import type { KnownClass } from "../../shared/world/hugoRules";
import type { FoldWords } from "../Folds";

const DOES: Readonly<Record<KnownClass, string>> = {
  said: "In private, or naming the bot. Highlighted, and counted on the chat's name.",
  payment: "Money that came or went, read from the text. Stays whole, with a mark.",
  reply: "What the server answers the bot. Stays whole, with a mark.",
  sale: "What the bot sold by itself. Folds into one line that counts.",
  announcement:
    "What everybody is told. Stays whole and quiet, and one said again counts. A restart never folds.",
  noise: "Adverts and other people's business. Folds into one quiet line.",
  players: "What players say to each other. Stays as it is.",
};
export const doesOf = (id: string): string => DOES[id as KnownClass] ?? "";

const WORDS: Readonly<Record<string, FoldWords>> = {
  sale: { one: "sale", many: "sales", them: "the bot's sales" },
  noise: { one: "line of noise", many: "lines of noise", them: "noise" },
};
export const wordsOf = (id: string): FoldWords =>
  WORDS[id] ?? { one: "line", many: "lines", them: "these" };
