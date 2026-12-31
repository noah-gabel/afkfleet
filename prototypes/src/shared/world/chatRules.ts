// D5: what the app makes of a line of chat. It knows three things of a line that came, and no fourth: the
// server names a player for it, its text has a player's form, or nobody is named. It never knows that the
// server itself wrote one. A class says what a line looks like and what happens with it, a rule which lines are
// of a class. Lines are put away by how they begin; one that stands out must fit its rule as a whole. A
// player's form is asked before any of them and wins. All options read lines through this file alone.
import type { Edition } from "./types";

/** Who wrote a line, as far as the app knows. `bot`: the app itself had it sent, so it didn't come at all. */
export type Writer = "named" | "form" | "nobody" | "bot";

/** What tells a rule's lines: how they begin, the whole line, or where a player's name stands in it. */
export type How = "start" | "whole" | "form";

/** What a class means, a closed set: it decides which rules can give it, and what the app does with its lines. */
export type Meaning = "payment" | "reply" | "sale" | "announcement" | "noise" | "talk" | "private";
export const HOW_OF: Readonly<Record<Meaning, How>> = {
  payment: "whole",
  reply: "whole",
  sale: "whole",
  announcement: "start",
  noise: "start",
  talk: "form",
  private: "form",
};
/** Whether lines of `meaning` stand out: those have the app's own names and marks, and nobody makes more. */
export const standsOut = (meaning: Meaning): boolean => HOW_OF[meaning] === "whole";

/** Why a loose start gives none of the meanings that stand out. */
export const WHY_WHOLE =
  "A line that stands out must fit as a whole, or a player could write one that begins the same.";

/** The marks a class can have, a fixed set. */
export const ICON_IDS = [
  "reply",
  "coins",
  "cart",
  "gavel",
  "megaphone",
  "gift",
  "users",
  "chat",
  "away",
  "bell",
  "star",
  "wrench",
  "alert",
  "send",
  "user",
  "door",
] as const;
export type IconId = (typeof ICON_IDS)[number];

/** One of the colours of the look's own tokens: `--tile-1` to `--tile-12`. */
export const COLOURS = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12] as const;
export type ClassColour = (typeof COLOURS)[number];

/** How much a class stands out: behind the players' lines, like them, or with its whole line coloured. */
export type Weight = "quiet" | "plain" | "marked";

export interface ClassStyle {
  /** None: only its mark and its badge tell it. */
  colour: ClassColour | null;
  weight: Weight;
  icon: IconId | null;
  /** Empty for none. */
  badge: string;
}

/** The most a name and a badge that somebody types can have. The app's own names may be longer. */
export const NAME_MOST = 24;
export const BADGE_MOST = 10;

export interface ChatClass {
  id: string;
  name: string;
  meaning: Meaning;
  style: ClassStyle;
}

/**
 * How much a class of `meaning` may stand out: what a loose start gives is always quiet, and what's read from
 * the text as a payment or a reply is never brighter than a player's line.
 */
export const weightsOf = (meaning: Meaning): readonly Weight[] =>
  HOW_OF[meaning] === "start"
    ? ["quiet"]
    : standsOut(meaning)
      ? ["quiet", "plain"]
      : ["quiet", "plain", "marked"];

export interface ChatRule {
  id: string;
  how: How;
  /** Fixed text with blanks: which ones there are depends on `how`. */
  pattern: string;
  /** The class it gives. */
  gives: string;
  /** Its lines never fold, however often they're said: a restart that's coming. A preset says so. */
  stays?: boolean;
  /** It's about what the bot sends, not about what comes. A preset says so. */
  sent?: boolean;
}

/** What's known of a server's chat. The first rule that fits gives the class. */
export interface RuleSet {
  classes: readonly ChatClass[];
  rules: readonly ChatRule[];
}
export const NO_RULES: RuleSet = { classes: [], rules: [] };

/** A line as the game sent it, before anything is made of it. */
export interface RoomLine {
  id: number;
  /** When, on the world's clock. */
  at: number;
  /** The same in real seconds since the start. */
  real: number;
  time: string;
  /**
   * The five kinds the game knows, and `own`: the bot sent it. For the first four the server names who wrote
   * it: `me` is what a player does with `/me`, and `say` an announcement of the server's console.
   */
  kind: "chat" | "me" | "whisper" | "say" | "system" | "own";
  /** Who the server says wrote it, for the first four. */
  from: string | null;
  text: string;
  /** Who had the bot send it, through the app; null where its job did. */
  by?: string;
  /** From how busy a server on it came: 1 is always, 2 not on a calm one, 3 only on a very busy one. */
  level?: 1 | 2 | 3;
}

/** What the app makes of a line. */
export interface Read {
  id: number;
  at: number;
  real: number;
  time: string;
  kind: RoomLine["kind"];
  /** What's shown, plain and whole, however the line looks; a break in it is shown as ` | `. */
  text: string;
  writer: Writer;
  /** The player's name: the server's word for `named`, only read in the text for `form`, else null. */
  sender: string | null;
  /** Who had the bot send it; null where its job did, and for every other line. */
  by: string | null;
  gives: ChatClass | null;
  rule: ChatRule | null;
  /** It was said to the bot: in private, or by a player who names it. Never the bot's own words. */
  toBot: "whisper" | "names" | null;
}

/** The longest patterns, as today's chat formats and the scripts' replies have them. */
export const PATTERN_MOST: Readonly<Record<How, number>> = { start: 64, form: 64, whole: 128 };
const ANY_MOST = 32;
/** A player's name in the game's own rules, a Bedrock one's with the dot servers put before it. */
const NAME = "\\.?[A-Za-z0-9_]{3,16}";
/** What else a server may write in its place: a nickname, or a rank and the name. */
const NICKNAME = "\\S(?:[^\\n]{0,30}?\\S)??";

export type BlankId = "any" | "sender" | "amount" | "count" | "player" | "text";
/** The blanks each kind of rule can have, each with what a button for it says. */
export const BLANKS_OF: Readonly<Record<How, readonly { id: BlankId; label: string }[]>> = {
  start: [{ id: "any", label: "Whatever changes" }],
  form: [
    { id: "sender", label: "The player's name" },
    { id: "any", label: "Whatever changes" },
  ],
  whole: [
    { id: "amount", label: "An amount" },
    { id: "count", label: "A number" },
    { id: "player", label: "A player's name" },
    { id: "text", label: "An item's name" },
  ],
};
/** A blank as somebody reads it who never saw a pattern. */
export const BLANK_WORDS: Readonly<Record<BlankId, string>> = {
  any: "…",
  sender: "(name)",
  amount: "(amount)",
  count: "(number)",
  player: "(name)",
  text: "(item)",
};
const BLANK_IDS = Object.keys(BLANK_WORDS) as BlankId[];

export type Part = string | { blank: BlankId };

/** `pattern` in parts: fixed text and blanks. Null if its braces don't make sense. */
export function partsOf(pattern: string): readonly Part[] | null {
  const parts: Part[] = [];
  let text = "";
  for (let at = 0; at < pattern.length; at += 1) {
    const two = pattern.slice(at, at + 2);
    const blank = BLANK_IDS.find((one) => pattern.startsWith(`{${one}}`, at));
    if (two === "{{" || two === "}}") {
      text += two.charAt(0);
      at += 1;
    } else if (blank !== undefined) {
      if (text !== "") {
        parts.push(text);
        text = "";
      }
      parts.push({ blank });
      at += blank.length + 1;
    } else if (two.startsWith("{") || two.startsWith("}")) {
      return null;
    } else {
      text += pattern.charAt(at);
    }
  }
  return text === "" ? parts : [...parts, text];
}

const literal = (text: string) => text.replace(/[.*+?^${}()|[\]\\/]/g, "\\$&");

/** What a typed blank takes. Words have no colon, bracket or arrow in them: a player's form would. */
const TYPED: Readonly<Record<"amount" | "count" | "player" | "text", string>> = {
  amount: "\\d(?:[\\d.,]{0,14}\\d)?[KMBT]?",
  count: "\\d(?:[\\d.,]{0,11}\\d)?",
  player: NAME,
  text: "[\\p{L}\\p{N}/](?:[\\p{L}\\p{N} '_/\\-]{0,30}[\\p{L}\\p{N}])?",
};

const compiled = new Map<string, RegExp | null>();

/** What finds `pattern` in a line, as `how` has it. `name`: what a player's name may be in it. */
function matcherOf(how: How, pattern: string, name = NAME): RegExp | null {
  const key = `${how} ${name === NAME ? "" : "+"} ${pattern}`;
  const known = compiled.get(key);
  if (known !== undefined) {
    return known;
  }
  const parts = partsOf(pattern) ?? [];
  const source = parts
    .map((part, at) => {
      if (typeof part === "string") {
        return literal(part);
      }
      switch (part.blank) {
        case "sender":
          return `(?<sender>${name})`;
        case "any":
          return how === "start" && at === parts.length - 1 ? "[^]+" : `[^\\n]{1,${ANY_MOST}}?`;
        default:
          return TYPED[part.blank];
      }
    })
    .join("");
  const made = source === "" ? null : new RegExp(`^${source}${how === "whole" ? "$" : ""}`, "u");
  compiled.set(key, made);
  return made;
}

/** Whether `text` fits `pattern` as `how` has it: a start or the whole line, without the spaces around it. */
export function fits(how: "start" | "whole", pattern: string, text: string): boolean {
  const trimmed = text.trim();
  return (
    !(how === "whole" && trimmed.includes("\n")) && matcherOf(how, pattern)?.test(trimmed) === true
  );
}

/**
 * Whom `text` names where a player's name stands in `pattern`, and what comes after it; null if it doesn't fit.
 * The form is tried at every place in its window, on the line as it came and without the spaces around it. A
 * nickname or a rank before the name counts too: a form that takes too much only takes a look away.
 */
export function namedBy(
  pattern: string,
  text: string,
  isStrict = false,
): { name: string; rest: string } | null {
  for (const line of [text, text.trim()]) {
    const strict = matcherOf("form", pattern)?.exec(line) ?? null;
    const wide = isStrict ? strict : (matcherOf("form", pattern, NICKNAME)?.exec(line) ?? null);
    if (wide !== null) {
      // The nearest name counts. Where both end at the same place, the one the game's rules know.
      const found = strict !== null && strict[0].length === wide[0].length ? strict : wide;
      return { name: found.groups?.sender ?? "", rest: line.slice(found[0].length) };
    }
  }
  return null;
}

/** The fixed text `pattern` begins with. */
export function fixedStart(pattern: string): string {
  const [first] = partsOf(pattern) ?? [];
  return typeof first === "string" ? first : "";
}

/** What's wrong with `pattern` as a rule of `how`; `""` while it's empty, null if nothing. */
export function wrongInPattern(how: How, pattern: string): string | null {
  if (pattern.trim() === "") {
    return "";
  }
  if (pattern.length > PATTERN_MOST[how]) {
    return `At most ${PATTERN_MOST[how]} characters.`;
  }
  const parts = partsOf(pattern);
  if (parts === null) {
    return "A brace alone means nothing. Use the buttons for what changes, and write {{ for a brace.";
  }
  const blanks = parts.flatMap((part) => (typeof part === "string" ? [] : [part.blank]));
  if (how === "whole" && blanks.includes("any")) {
    return WHY_WHOLE;
  }
  const other = blanks.find((one) => !BLANKS_OF[how].some(({ id }) => id === one));
  if (other !== undefined) {
    return other === "sender"
      ? "A player's name stands only in a player's line."
      : `{${other}} isn't for this kind of rule.`;
  }
  if (parts.some((part, at) => typeof part !== "string" && typeof parts[at + 1] === "object")) {
    return "Something fixed has to stand between two parts that change.";
  }
  if (how === "form") {
    const at = parts.findIndex((part) => typeof part !== "string" && part.blank === "sender");
    const after = parts[at + 1];
    return blanks.filter((one) => one === "sender").length !== 1
      ? "Say once where the player's name stands."
      : typeof after !== "string" || after.trim() === ""
        ? "Something has to stand behind the name, such as a colon. With only a space behind it, a name can't be told from any other word."
        : null;
  }
  if (fixedStart(pattern).trim().length < 2) {
    return "Begin with the line's own first letters: what comes later, a player can write too.";
  }
  if (blanks.filter((one) => one === "text").length > 1) {
    return "Only one item's name can stand in a line.";
  }
  // Words with nothing fixed behind them would take whatever comes.
  const words = parts.findIndex((part) => typeof part !== "string" && part.blank === "text");
  const behind = parts[words + 1];
  return words !== -1 && (typeof behind !== "string" || !/\p{L}/u.test(behind))
    ? "Behind an item's name something fixed has to stand, such as “ for ”."
    : null;
}

/**
 * Whether a line in the player's form `form` can begin with `start`: a clan's name is chosen by its players,
 * so `[{any}] {sender} : ` can begin with any tag.
 */
export function canProduce(form: string, start: string): boolean {
  const from = (parts: readonly Part[], text: string): boolean => {
    const [part, ...rest] = parts;
    if (text === "" || part === undefined) {
      return true;
    }
    if (typeof part === "string") {
      return text.startsWith(part) ? from(rest, text.slice(part.length)) : part.startsWith(text);
    }
    if (part.blank === "sender") {
      // A name has no bracket in it, so what begins with one isn't a name.
      const name = /^[\w.~* ]{1,32}/.exec(text)?.[0].length ?? 0;
      return name === text.length || lengths(name).some((many) => from(rest, text.slice(many)));
    }
    return (
      text.length <= ANY_MOST ||
      lengths(Math.min(ANY_MOST, text.length)).some((many) => from(rest, text.slice(many)))
    );
  };
  const lengths = (most: number) => Array.from({ length: most }, (_, at) => at + 1);
  const parts = partsOf(form);
  return parts !== null && from(parts, start);
}

/** The rules of `set` of one kind, in their order. */
export const rulesOfKind = ({ rules }: RuleSet, how: How): readonly ChatRule[] =>
  rules.filter((one) => one.how === how);

export const classOf = ({ classes }: RuleSet, id: string): ChatClass | null =>
  classes.find((one) => one.id === id) ?? null;

/**
 * The class `rule` gives. Nothing gets around it: a loose start never gives a class that stands out. A whole
 * line may give any class, since it's the stricter of the two.
 */
function givenBy(set: RuleSet, rule: ChatRule | null): ChatClass | null {
  const gives = rule === null ? null : classOf(set, rule.gives);
  return gives !== null &&
    rule !== null &&
    (HOW_OF[gives.meaning] === rule.how || rule.how === "whole")
    ? gives
    : null;
}

/** The first of `names` in `text`, as a word of its own. */
export const nameIn = (text: string, names: ReadonlySet<string>): string | null =>
  text.match(/\.?[A-Za-z0-9_]{3,16}/g)?.find((word) => names.has(word)) ?? null;

/** The player's form that can begin with `start` as well; null if there's none. */
export const formThatMakes = (set: RuleSet, start: string): ChatRule | null =>
  start === ""
    ? null
    : (rulesOfKind(set, "form").find((one) => canProduce(one.pattern, start)) ?? null);

/** What can be done where a player's form makes a start. */
export const WAY_OUT =
  "Make a rule for the whole line instead, or take a start that no player's line can have.";

/**
 * Why `rule` can't be kept beside the others, though its pattern is right; null if it can. `reads`: the lines
 * the app has, for whom and what it saw there. `way`: what's said to do instead.
 */
export function clashOf(
  set: RuleSet,
  rule: Pick<ChatRule, "how" | "pattern">,
  reads: readonly Read[],
  bot: string,
  way: string = WAY_OUT,
): string | null {
  const { how, pattern } = rule;
  if (how === "form") {
    return null;
  }
  const fixed = (partsOf(pattern) ?? []).filter((part) => typeof part === "string").join(" ");
  const name = nameIn(fixed, playersIn(reads, bot));
  if (name !== null) {
    return `“${name}” is a player's name, and a rule is for the whole fleet. Put a blank there.`;
  }
  const start = fixedStart(pattern);
  const form = how === "start" ? formThatMakes(set, start) : null;
  if (form === null) {
    return null;
  }
  const isLoud = rulesOfKind(set, "whole").some((one) => one.pattern.startsWith(start));
  const written = reads.find((one) => one.writer === "form" && fits("start", pattern, one.text));
  return isLoud
    ? `Lines that stand out begin with “${start.trim()}” too, and a player can write one that does. ${way}`
    : written !== undefined
      ? `A player's line began so at ${written.time}. ${way}`
      : null;
}

/** What's true of `line` as it reaches a bot of `edition`: on Bedrock the server names a player for none. */
export function arrived(
  { kind, from, text }: Pick<RoomLine, "kind" | "from" | "text">,
  edition: Edition,
): Pick<RoomLine, "kind" | "from" | "text"> {
  if (from === null || (edition === "java" && kind !== "say")) {
    return { kind, from, text };
  }
  // The translator sends the game's own forms, as text. The console is no player, so its announcement is
  // the text the game makes of it on Java too.
  const said = {
    chat: `<${from}> ${text}`,
    me: `* ${from} ${text}`,
    whisper: `${from} whispers to you: ${text}`,
    say: `[${from}] ${text}`,
    system: text,
    own: text,
  }[kind];
  return { kind: "system", from: null, text: said };
}

/** The game's own forms, where they came as text. They're known on every server, for a player's own name. */
const GAME_FORMS = [
  { pattern: "{sender} whispers to you: ", isPrivate: true },
  { pattern: "<{sender}> ", isPrivate: false },
];

export interface Around {
  set: RuleSet;
  edition: Edition;
  /** The bot's name, for a line that names it. */
  bot: string;
}

const isIn = (text: string, name: string) =>
  new RegExp(`(^|[^A-Za-z0-9_])${literal(name)}([^A-Za-z0-9_]|$)`, "i").test(text);
const isSame = (name: string, bot: string) =>
  name.replace(/^\./, "").toLowerCase() === bot.toLowerCase();

type Told = Pick<Read, "kind" | "text" | "writer" | "sender" | "gives" | "rule" | "toBot">;

/** What's shown of a line's text: whole, and in one line. */
export const shownText = (text: string): string => text.replace(/\s*\n\s*/g, " | ");

/** What the app makes of one line. `said`: what the bot itself said last, which the server sends back. */
export function told(
  line: Pick<RoomLine, "kind" | "from" | "text">,
  { set, edition, bot }: Around,
  said: readonly string[] = [],
): Told {
  const { kind, from, text } = arrived(line, edition);
  const plain = { kind, gives: null, rule: null, sender: null, toBot: null };
  if (kind === "own") {
    const rule = set.rules.find((one) => one.sent === true && one.pattern === text) ?? null;
    return { ...plain, text: shownText(text), writer: "bot", rule, gives: givenBy(set, rule) };
  }
  if (from !== null) {
    // The server names a player for it: no rule is asked.
    const isOwn = isSame(from, bot);
    return {
      ...plain,
      text: shownText(kind === "me" ? `* ${from} ${text}` : text),
      writer: "named",
      sender: from,
      toBot: isOwn ? null : kind === "whisper" ? "whisper" : isIn(text, bot) ? "names" : null,
    };
  }
  // Before any other rule: whoever can write a line that begins so may write the rest of it too.
  const known = rulesOfKind(set, "form").map((rule) => ({
    rule,
    pattern: rule.pattern,
    isPrivate: classOf(set, rule.gives)?.meaning === "private",
    isStrict: false,
  }));
  const forms = [
    // What a player writes in private can look like a clan's line; the other way round it can't.
    ...known.filter(({ isPrivate }) => isPrivate),
    ...known.filter(({ isPrivate }) => !isPrivate),
    ...GAME_FORMS.map((one) => ({ ...one, rule: null, isStrict: true })),
  ];
  for (const { rule, pattern, isPrivate, isStrict } of forms) {
    const found = namedBy(pattern, text, isStrict);
    if (found !== null) {
      const isOwn = isSame(found.name, bot);
      return {
        kind: isPrivate ? "whisper" : kind,
        text: shownText(text),
        writer: "form",
        sender: found.name,
        gives: givenBy(set, rule),
        rule,
        toBot: isOwn ? null : isPrivate ? "whisper" : isIn(found.rest, bot) ? "names" : null,
      };
    }
  }
  const others = set.rules.filter((one) => one.how !== "form" && one.sent !== true);
  const rule =
    // What stands out can't be put away by a start, and neither can what always stays.
    [
      ...others.filter(({ how }) => how === "whole"),
      ...others.filter(({ how, stays }) => how === "start" && stays === true),
      ...others.filter(({ how, stays }) => how === "start" && stays !== true),
    ].find(({ how, pattern }) => how !== "form" && fits(how, pattern, text)) ?? null;
  const isEcho = said.some((own) => text.trim().endsWith(own));
  return {
    ...plain,
    text: shownText(text),
    writer: "nobody",
    rule,
    gives: givenBy(set, rule),
    toBot: rule === null && !isEcho && isIn(text, bot) ? "names" : null,
  };
}

/** Among how many of the bot's own lines the one is looked for that the server sent back. */
const ECHOES = 8;

/** Every line of `lines` as the app reads it, the oldest first. `known`: what was made of one before. */
export function readAll(
  lines: readonly RoomLine[],
  around: Around,
  known?: Pick<WeakMap<RoomLine, Read>, "get" | "set">,
): readonly Read[] {
  let said: readonly string[] = [];
  return lines.map((line) => {
    let read = known?.get(line);
    if (read === undefined) {
      const { id, at, real, time, by = null } = line;
      read = { ...told(line, around, said), id, at, real, time, by };
      known?.set(line, read);
    }
    if (line.kind === "own" && !line.text.startsWith("/")) {
      said = [...said, line.text].slice(-ECHOES);
    }
    return read;
  });
}

/** A line nothing is known of: nobody is named for it, no rule fits, and it isn't said to the bot. */
export const isUntold = ({ writer, rule, toBot }: Read): boolean =>
  writer === "nobody" && rule === null && toBot === null;

const ONLY_NAME = new RegExp(`^${NAME}$`);

/** Whom the app has seen as players in `reads`, and the bot itself. Nicknames aren't names. */
export const playersIn = (reads: readonly Read[], bot: string): ReadonlySet<string> =>
  new Set([
    bot,
    ...reads.flatMap(({ sender }) => (sender !== null && ONLY_NAME.test(sender) ? [sender] : [])),
  ]);

const TAG = /^\[[^\]\n]{1,24}\]\s*/;
const escaped = (text: string) => text.replace(/[{}]/g, "$&$&");

/** The loose start of a line like `text`: its tag in brackets, or its first words. */
export function startOf(text: string): string {
  const line = text.trim();
  const tag = TAG.exec(line)?.[0];
  if (tag !== undefined && tag.length < line.length) {
    return `${escaped(tag)}{any}`;
  }
  const words = line.split(" ");
  const first = words.slice(0, words.length > 3 ? 2 : 1).join(" ");
  return words.length === 1 ? escaped(line) : `${escaped(first)} {any}`;
}

/** The loose start `texts` have in common; null if they begin differently. */
export function startOfAll(texts: readonly string[]): string | null {
  const [first, ...others] = texts.map((text) => text.trim());
  if (first === undefined) {
    return null;
  }
  const one = startOf(first);
  // A tag says it best, whatever else is alike in these few lines.
  if (others.every((text) => fits("start", one, text))) {
    return one;
  }
  let alike = 0;
  while (alike < first.length && others.every((text) => text[alike] === first[alike])) {
    alike += 1;
  }
  const words = first.slice(0, first.lastIndexOf(" ", alike) + 1);
  return words.trim().length < 3 ? null : `${escaped(words)}{any}`;
}

/** A number that stands alone: the ones in a player's name don't. */
const NUMBER = /(?<![\p{L}\p{N}_.,])\d(?:[\d.,]*\d)?[KMBT]?(?![\p{L}\p{N}_])/gu;

/** `text` as a rule for whole lines like it: its amounts, numbers, players' and items' names are blanks. */
export function wholeOf(text: string, names: ReadonlySet<string>): string {
  const line = escaped(text.trim());
  const numbers = [...line.matchAll(NUMBER)];
  const last = numbers.at(-1)?.index;
  return (
    line
      // Of several numbers the last is the amount. One alone is, if it's written like money.
      .replace(NUMBER, (number: string, at: number) =>
        /[KMBT]$|[.,]\d\d$/.test(number) || (at === last && numbers.length > 1)
          ? "{amount}"
          : "{count}",
      )
      .replace(/(?<![{\w.])\.?[A-Za-z0-9_]{3,16}(?![}\w])/g, (word) =>
        names.has(word) ? "{player}" : word,
      )
      .replace(/\{count\} [^{}:[\]]+? for /, "{count} {text} for ")
  );
}

/** The rule for whole lines like all of `texts`; null if no single one fits them. */
export function wholeOfAll(texts: readonly string[], names: ReadonlySet<string>): string | null {
  const [first] = texts;
  const one = first === undefined ? null : wholeOf(first, names);
  return one !== null && texts.every((text) => fits("whole", one, text)) ? one : null;
}

/** The player's form of `text`, trimmed, whose characters from `from` to `to` are the name. */
export function formOf(text: string, from: number, to: number): string {
  // A tag before the name is the player's clan or rank: others have another one.
  const before = text
    .slice(0, from)
    .split(/(\[[^\]\n]+\])/)
    .map((part) => (/^\[.+\]$/.test(part) ? "[{any}]" : escaped(part)))
    .join("");
  // Where the name stands inside a bracket, all of the bracket belongs to the form.
  const isInside = before.lastIndexOf("[") > before.lastIndexOf("]");
  const rest = text.slice(to);
  const after = (isInside ? /^[^\]\n]*\]\s*/ : /^\s*[^\p{L}\p{N}\s]+\s*/u).exec(rest)?.[0] ?? "";
  return `${before}{sender}${escaped(after)}`;
}

/** The player's form of `text` where nobody has to be asked: a name the app knows stands near its start. */
export function guessedForm(text: string, names: ReadonlySet<string>): string | null {
  const line = text.trim();
  for (const { 0: word, index } of line.matchAll(/\.?[A-Za-z0-9_]{3,16}/g)) {
    if (index <= ANY_MOST + 2 && names.has(word)) {
      const form = formOf(line, index, index + word.length);
      return wrongInPattern("form", form) === null ? form : null;
    }
  }
  return null;
}

/** A pattern as somebody reads it who never saw one. */
export const inWords = (pattern: string): string =>
  (partsOf(pattern) ?? [pattern])
    .map((part) => (typeof part === "string" ? part : BLANK_WORDS[part.blank]))
    .join("")
    .replace(/\s*…$/, "")
    .trim();

/** The first word of a start. */
const tagOf = (start: string) => (/\p{L}+/u.exec(start)?.[0] ?? "").toLowerCase();
/** Whether two starts are nearly the same: `[Voting]` is like `[Vote]`. */
function isClose(one: string, other: string): boolean {
  const [a, b] = [tagOf(one), tagOf(other)];
  let alike = 0;
  while (alike < Math.min(a.length, b.length) && a[alike] === b[alike]) {
    alike += 1;
  }
  return a !== b && alike >= 3 && alike * 2 >= Math.min(a.length, b.length);
}

/**
 * The rule a line like `text` would have fitted before the server changed how such lines begin: its start is
 * close, and none of its lines came after the first of these. Null if there's none.
 */
export function likeBefore(set: RuleSet, reads: readonly Read[], text: string): ChatRule | null {
  const start = startOf(text);
  const first = reads.find((one) => isUntold(one) && fits("start", start, one.text))?.id ?? 0;
  return (
    rulesOfKind(set, "start").find(
      (rule) =>
        rule.stays !== true &&
        isClose(fixedStart(rule.pattern), fixedStart(start)) &&
        !reads.some((one) => one.rule?.id === rule.id && one.id > first),
    ) ?? null
  );
}

/** From how many of its lines on it can be told how often they come. */
const FEW = 3;

/**
 * Since when no line fits `rule` any more, though they came often enough before to say so: lines with a start
 * like its own came instead, or four times its usual wait went by. Null while it still fits.
 */
export function stoppedSince(reads: readonly Read[], rule: ChatRule): string | null {
  const caught = reads.filter((one) => one.rule?.id === rule.id);
  const [first, last, now] = [caught[0], caught.at(-1), reads.at(-1)];
  if (rule.how !== "start" || first === undefined || last === undefined || now === undefined) {
    return null;
  }
  const usual = (last.real - first.real) / Math.max(1, caught.length - 1);
  if (caught.length >= FEW && now.real - last.real > usual * 4 + 20) {
    return last.time;
  }
  const others = reads.filter(isUntold);
  const startsOf = (some: readonly Read[]) => new Set(some.map(({ text }) => startOf(text)));
  const before = startsOf(others.filter(({ id }) => id < last.id));
  const isReplaced = [...startsOf(others.filter(({ id }) => id > last.id))].some(
    (start) => !before.has(start) && isClose(fixedStart(rule.pattern), fixedStart(start)),
  );
  return isReplaced ? last.time : null;
}

/** Letters of other alphabets, and digits, that look like ours. */
const LOOKS_LIKE: Readonly<Record<string, string>> = {
  а: "a",
  в: "b",
  е: "e",
  к: "k",
  м: "m",
  н: "h",
  о: "o",
  р: "p",
  с: "c",
  т: "t",
  у: "y",
  х: "x",
  і: "i",
  ј: "j",
  ѕ: "s",
  ԁ: "d",
  α: "a",
  β: "b",
  ε: "e",
  η: "n",
  ι: "i",
  κ: "k",
  μ: "m",
  ν: "v",
  ο: "o",
  ρ: "p",
  τ: "t",
  υ: "y",
  χ: "x",
  "0": "o",
  "1": "l",
};
/** `text` as somebody reads it at a glance. */
const glance = (text: string): string =>
  [...text.normalize("NFKD").toLowerCase()]
    .map((one) => LOOKS_LIKE[one] ?? one)
    .filter((one) => /[\p{L}\p{N}]/u.test(one))
    .join("")
    .replaceAll("i", "l");

/** What can't be seen, or changes how the rest is shown. */
const UNSEEN = /[\p{C}\p{Zl}\p{Zp}\u115f\u1160\u2800\u3164\uffa0§]/u;

function wrongInWords(text: string, most: number): string | null {
  return UNSEEN.test(text)
    ? "It has a character in it that can't be seen."
    : [...text].length > most
      ? `At most ${most} characters.`
      : null;
}

/** What's wrong with `one`'s name beside the `others`; null if nothing, `""` while it has none. */
export function wrongInName(one: ChatClass, others: readonly ChatClass[]): string | null {
  const name = one.name.trim();
  if (name === "") {
    return "";
  }
  // The names of lines that stand out are the app's own.
  const words = standsOut(one.meaning) ? null : wrongInWords(name, NAME_MOST);
  const alike = others.find((other) => other.id !== one.id && glance(other.name) === glance(name));
  return (
    words ??
    (alike === undefined
      ? null
      : alike.name === name
        ? `There's “${name}” already.`
        : `It reads like “${alike.name}”, which there is already.`)
  );
}

/** What's wrong with `one`'s badge; null if nothing. The marks of lines that stand out are the app's own. */
export function wrongInBadge(one: ChatClass, others: readonly ChatClass[]): string | null {
  const badge = one.style.badge.trim();
  if (badge === "" || standsOut(one.meaning)) {
    return null;
  }
  const alike = others.find(
    ({ id, meaning, name, style }) =>
      id !== one.id &&
      standsOut(meaning) &&
      [name, style.badge].some((words) => glance(words) === glance(badge)),
  );
  return (
    wrongInWords(badge, BADGE_MOST) ??
    (alike === undefined ? null : `“${badge}” reads like the mark of “${alike.name}”.`)
  );
}
