// A rule before anything is kept, wherever one is made: what's wrong with it, and which of the lines shown it
// would catch.
import {
  type ChatClass,
  type ChatRule,
  clashOf,
  HOW_OF,
  inWords,
  type Read,
  type RoomLine,
  type RuleSet,
  readAll,
  startOf,
  WAY_OUT,
  wholeOf,
  wrongInPattern,
} from "../shared/world/chatRules";
import { withRule } from "../shared/world/room";
import type { Bot } from "../shared/world/types";

/** Who wrote `read`, as far as the app knows; null where nobody is named for it. */
export function whoWrote({ writer, sender, rule, toBot }: Read): string | null {
  switch (writer) {
    case "bot":
      return "The bot sent it.";
    case "named":
      return `The server says ${sender} wrote it. So it's a player's line, whatever it says, and no rule is asked.`;
    case "form":
      return `The server's text names this player, “${sender}”, ${
        rule === null ? "in the game's own form" : `where “${inWords(rule.pattern)}” has the name`
      }. Nothing checks it. So it's a player's line, whatever it says${
        toBot === "whisper" ? ", and it was said to the bot" : ""
      }.`;
    case "nobody":
      return null;
  }
}

/** The rule that makes lines like `text` the class `one`: by how it's kept for what `one` means. */
export function ruleFor(
  one: ChatClass,
  text: string,
  id: string,
  names: ReadonlySet<string>,
): ChatRule {
  const how = HOW_OF[one.meaning];
  return {
    id,
    how,
    pattern: how === "whole" ? wholeOf(text, names) : how === "start" ? startOf(text) : "",
    gives: one.id,
  };
}

/** `set` with `rule` in it, and `brings` too, as it would be kept. */
export const withDraft = (set: RuleSet, rule: ChatRule, brings: ChatClass | null): RuleSet => ({
  classes: brings === null ? set.classes : [...set.classes, brings],
  rules: withRule(set.rules, rule),
});

/** Where nothing but a start puts lines away, in options C and D: what's said if theirs is refused. */
export const NOT_AWAY = "So lines that begin so can't be put away.";

/** What's wrong with `rule` beside the others; null if it can be kept, `""` while it isn't finished. */
export function wrongIn(
  set: RuleSet,
  rule: ChatRule,
  reads: readonly Read[],
  bot: string,
  /** What can be done instead, where a start is refused. */
  way: string = WAY_OUT,
): string | null {
  const before = set.rules.find(({ id }) => id === rule.id);
  return (
    wrongInPattern(rule.how, rule.pattern) ??
    (set.rules.some(
      (one) => one.id !== rule.id && one.how === rule.how && one.pattern === rule.pattern,
    )
      ? "There's a rule for these lines already."
      : // What was kept is only asked again once it's another one.
        before?.pattern === rule.pattern && before.how === rule.how
        ? null
        : clashOf(set, rule, reads, bot, way))
  );
}

export interface Would {
  /** The lines it would catch, the oldest first, as they'd be read. */
  lines: readonly Read[];
  /** Those of them that are of another class now, as they're read now. */
  others: readonly Read[];
}

/** What `rule` would catch of `lines`, which are `reads` now. */
export function wouldCatch(
  lines: readonly RoomLine[],
  reads: readonly Read[],
  set: RuleSet,
  rule: ChatRule,
  bot: Pick<Bot, "name" | "edition">,
): Would {
  const made = readAll(lines, { set, edition: bot.edition, bot: bot.name });
  const caught = made.filter((one) => one.rule?.id === rule.id);
  const now = new Map(reads.map((one) => [one.id, one]));
  return {
    lines: caught,
    others: caught.flatMap(({ id }) => {
      const before = now.get(id);
      return before === undefined || before.gives === null || before.gives.id === rule.gives
        ? []
        : [before];
    }),
  };
}
