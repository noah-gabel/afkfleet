// The rule a pressed line (option B) or ticked ones (option C) lead to, before anything is kept: how lines
// like them begin, which class they
// have or get, and which of the last lines it would catch.
import {
  type ChatClass,
  type ChatRule,
  couldBePlayers,
  mayHave,
  type Read,
  type RoomLine,
  type RuleSet,
  readAll,
  startOfAll,
} from "../shared/world/chatRules";
import type { Bot } from "../shared/world/types";

/** Why nobody can say what lines like `read` are: it's told without a rule. Null if somebody can. */
export function toldAlready(read: Read): string | null {
  return read.sender?.checked === true
    ? `It's a player's line: Minecraft says ${read.sender.name} wrote it. So it never looks like the server's, whatever it says.`
    : read.kind === "whisper"
      ? "It was said to the bot. Such lines are marked on every server, and no rule is needed."
      : null;
}

/** The rule for lines like `read`: the one that caught it, or a new one from how it begins. */
export function draftFor(read: Read, id: string): ChatRule {
  if (read.rule !== null) {
    return read.rule;
  }
  const start = startOfAll([read.text]);
  return {
    id,
    pattern: start?.pattern ?? "",
    origin: read.origin === "bot" ? "bot" : (start?.origin ?? "server"),
    gives: "",
    within: null,
  };
}

/** `set` with `rule` in it, and `brings` too, as it would be kept. */
export function withDraft(set: RuleSet, rule: ChatRule, brings: ChatClass | null): RuleSet {
  const classes = brings === null ? set.classes : [...set.classes, brings];
  return set.rules.some(({ id }) => id === rule.id)
    ? { classes, rules: set.rules.map((one) => (one.id === rule.id ? rule : one)) }
    : { classes, rules: [...set.rules, rule] };
}

export interface Would {
  /** The lines it would catch, the oldest first, as they'd be read. */
  lines: readonly Read[];
  /** How many of them have another class now. */
  others: number;
  /** A player could write a line it takes for the server's. */
  isDoubtful: boolean;
}

/** What `rule` would catch of `lines`. */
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
    others: caught.filter(({ id }) => {
      const before = now.get(id);
      return before != null && before.gives !== null && before.gives.id !== rule.gives;
    }).length,
    isDoubtful: rule.origin === "server" && caught.some((one) => couldBePlayers(set, one)),
  };
}

export const classesFor = (set: RuleSet, rule: ChatRule): readonly ChatClass[] =>
  set.classes.filter((one) => mayHave(rule.origin, one.origin));
