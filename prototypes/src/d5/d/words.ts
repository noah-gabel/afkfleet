// Option D: what a fold's lines are called. The kinds are the preset's and the fleet's own, so it's their name.
import type { FoldWords } from "../Folds";

export const wordsOf = (name: string): FoldWords => ({
  one: `line of “${name}”`,
  many: `lines of “${name}”`,
  them: `“${name}”`,
});
