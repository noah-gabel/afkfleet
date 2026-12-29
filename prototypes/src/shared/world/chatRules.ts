// D5: what the app makes of a line of chat. A class says what a line is and how it looks, a rule which
// lines are of a class, by how they begin. Who wrote a line is settled before any rule of the server's is
// asked: what the game marks as a player's, and what fits a player's form, never gets a class of the
// server's. All three options read lines through this file alone, so none can differ from the others in it.
import type { Edition } from "./types";

/** Who a line is from: the server itself, a player, or the bot. */
export type Origin = "server" | "player" | "bot";
export const ORIGINS: readonly Origin[] = ["server", "player", "bot"];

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
  "bell",
  "star",
  "wrench",
  "alert",
] as const;
export type IconId = (typeof ICON_IDS)[number];

/** One of the colours of the look's own tokens: `--tile-1` to `--tile-8`. */
export const COLOURS = [1, 2, 3, 4, 5, 6, 7, 8] as const;
export type ClassColour = (typeof COLOURS)[number];

/** How much a class stands out: behind the players' lines, like them, or with its whole line coloured. */
export type Weight = "quiet" | "plain" | "marked";

export interface ClassStyle {
  /** None: only its mark and its badge tell it. */
  colour: ClassColour | null;
  weight: Weight;
  icon: IconId | null;
  /** At most `BADGE_MOST` characters; empty for none. */
  badge: string;
}
export const BADGE_MOST = 10;

/** Option B's groups over the chat a class can be in. */
export type ClassGroup = "replies" | "money" | "players" | "quiet";

export interface ChatClass {
  id: string;
  name: string;
  /** Who writes such lines. A player's line only ever gets a class of a player's. */
  origin: Origin;
  style: ClassStyle;
  /** Where option B shows it; null: only among all lines. */
  group: ClassGroup | null;
}

export interface ChatRule {
  id: string;
  /** What a line begins with, with `{any}` for what's different each time and `{sender}` for a player. */
  pattern: string;
  origin: Origin;
  /** The class it gives. */
  gives: string;
  /** Only this many seconds after a line of the bot's own; null: whenever. */
  within: number | null;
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
  /** The same in real seconds since the start: what "within 10 seconds" is counted in. */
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
  time: string;
  kind: RoomLine["kind"];
  /** What's shown, plain and whole, however the line looks. */
  text: string;
  origin: Origin;
  /** Who wrote it. `checked`: Minecraft says so, and not only the line's text. Null for the server. */
  sender: { name: string; checked: boolean } | null;
  /** Who had the bot send it; null where its job did, and for every other line. */
  by: string | null;
  gives: ChatClass | null;
  rule: ChatRule | null;
  /** Built in: it was said to the bot, or names it. */
  toBot: "whisper" | "names" | null;
}

/** The longest pattern, as today's chat formats have it. */
export const PATTERN_MOST = 64;
const ANY_MOST = 32;
/** A player's name, also a Bedrock one's as a server writes it. */
const NAME = "\\.?[A-Za-z0-9_]{3,16}";

type Part = string | { blank: "any" | "sender" };

/** `pattern` in parts: fixed text and blanks. Null if its braces don't make sense. */
export function partsOf(pattern: string): readonly Part[] | null {
  const parts: Part[] = [];
  let text = "";
  for (let at = 0; at < pattern.length; at += 1) {
    const two = pattern.slice(at, at + 2);
    const blank = (["any", "sender"] as const).find((one) => pattern.startsWith(`{${one}}`, at));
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

const literal = (text: string) => text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

const compiled = new Map<string, RegExp | null>();

/** What tells whether a line fits `pattern`: always from its first character on. */
function matcherOf(pattern: string): RegExp | null {
  const known = compiled.get(pattern);
  if (known !== undefined) {
    return known;
  }
  const parts = partsOf(pattern);
  const made =
    parts === null || parts.length === 0
      ? null
      : new RegExp(
          `^${parts
            .map((part, at) =>
              typeof part === "string"
                ? literal(part)
                : part.blank === "sender"
                  ? `(?<sender>${NAME})`
                  : at === parts.length - 1
                    ? "[^]+"
                    : `[^]{1,${ANY_MOST}}?`,
            )
            .join("")}`,
        );
  compiled.set(pattern, made);
  return made;
}

/** Whether `text` begins as `pattern` says; `rest` is what comes after it, `sender` the name in it. */
export function fits(
  pattern: string,
  text: string,
): { sender: string | null; rest: string } | null {
  const found = matcherOf(pattern)?.exec(text) ?? null;
  return found === null
    ? null
    : { sender: found.groups?.sender ?? null, rest: text.slice(found[0].length) };
}

/** What's wrong with `pattern` as a rule for lines from `origin`; `""` while it's empty, null if nothing. */
export function wrongInPattern(pattern: string, origin: Origin): string | null {
  if (pattern.trim() === "") {
    return "";
  }
  if (pattern.length > PATTERN_MOST) {
    return `At most ${PATTERN_MOST} characters.`;
  }
  const parts = partsOf(pattern);
  if (parts === null) {
    return "The only blanks are {any} and {sender}. Write {{ for a brace.";
  }
  const names = parts.filter((part) => typeof part !== "string" && part.blank === "sender").length;
  const [first] = parts;
  if (origin === "player") {
    const last = parts.at(-1);
    return names !== 1
      ? "A player's line needs {sender} once: it's where the name stands."
      : typeof last !== "string"
        ? "Something has to stand after {sender}, such as a colon."
        : null;
  }
  if (names > 0) {
    return "{sender} is only for a player's line.";
  }
  // By its start alone the server's line is told: what comes later in a line, a player can write.
  return typeof first !== "string" || first.trim().length < 2
    ? "Begin with the line's own first letters, not with {any}: what comes later, a player can write too."
    : null;
}

/** How a whisper reads as text, in the game's own words: where it isn't marked, that's all there is. */
const WHISPER = "{sender} whispers to you: ";
/** How else a player's line may begin on some server. They give nothing, they only make "Try a line" doubt. */
const LIKE_PLAYERS = [WHISPER, "{sender}: ", "{sender} : ", "<{sender}> ", "[{any}] {sender}: "];

/** The rules that say how a player's line begins, in their order. */
export const playersForms = ({ rules }: RuleSet): readonly ChatRule[] =>
  rules.filter(({ origin }) => origin === "player");
/** The others, in their order. */
export const otherRules = ({ rules }: RuleSet): readonly ChatRule[] =>
  rules.filter(({ origin }) => origin !== "player");

export const classOf = ({ classes }: RuleSet, id: string): ChatClass | null =>
  classes.find((one) => one.id === id) ?? null;

/** Whether a line from `origin` may have a class of `gives`' origin. This is what no rule can get around. */
export const mayHave = (origin: Origin, gives: Origin): boolean =>
  origin === "player" ? gives === "player" : gives !== "player";

/** What's true of `line` as it reaches a bot of `edition`: Bedrock marks no line as a player's. */
export function arrived(
  { kind, from, text }: Pick<RoomLine, "kind" | "from" | "text">,
  edition: Edition,
): Pick<RoomLine, "kind" | "from" | "text"> {
  if (edition === "java" || from === null) {
    return { kind, from, text };
  }
  // The translator sends the game's own forms, as text.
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

interface Around {
  set: RuleSet;
  edition: Edition;
  /** The bot's name, for a line that names it. */
  bot: string;
  /** How many real seconds ago the bot sent its last line; null if it never did. */
  sinceOwn: number | null;
}

const isIn = (text: string, name: string) =>
  new RegExp(`(^|[^A-Za-z0-9_])${literal(name)}([^A-Za-z0-9_]|$)`, "i").test(text);

type Told = Pick<Read, "kind" | "text" | "origin" | "sender" | "gives" | "rule" | "toBot">;

/** What the app makes of one line. */
export function told(line: Pick<RoomLine, "kind" | "from" | "text">, around: Around): Told {
  const { kind, from, text } = arrived(line, around.edition);
  const { set, bot, sinceOwn } = around;
  const names = isIn(text, bot) ? "names" : null;
  if (from !== null) {
    // The game says it's a player's: no rule is asked.
    const toBot = kind === "whisper" ? "whisper" : names;
    const sender = { name: from, checked: true };
    return { kind, text, origin: "player", sender, gives: null, rule: null, toBot };
  }
  const origin: Origin = kind === "own" ? "bot" : "server";
  if (origin === "server") {
    const whispered = fits(WHISPER, text)?.sender ?? null;
    if (whispered !== null) {
      const sender = { name: whispered, checked: false };
      return {
        kind: "whisper",
        text,
        origin: "player",
        sender,
        gives: null,
        rule: null,
        toBot: "whisper",
      };
    }
    // Before any rule of the server's: whoever can write a line that begins so may write the rest too.
    for (const rule of playersForms(set)) {
      const name = fits(rule.pattern, text)?.sender ?? null;
      if (name !== null) {
        const gives = classOf(set, rule.gives);
        return {
          kind,
          text,
          origin: "player",
          sender: { name, checked: false },
          gives: gives !== null && mayHave("player", gives.origin) ? gives : null,
          rule,
          toBot: names,
        };
      }
    }
  }
  const rule =
    otherRules(set).find(
      (one) =>
        one.origin === origin &&
        (one.within === null || (sinceOwn !== null && sinceOwn <= one.within)) &&
        fits(one.pattern, text) !== null,
    ) ?? null;
  const gives = rule === null ? null : classOf(set, rule.gives);
  return {
    kind,
    text,
    origin,
    sender: null,
    gives: gives !== null && mayHave(origin, gives.origin) ? gives : null,
    rule,
    toBot: origin === "server" ? names : null,
  };
}

/** Every line of `lines` as the app reads it, the oldest first. */
export function readAll(
  lines: readonly RoomLine[],
  around: Omit<Around, "sinceOwn">,
): readonly Read[] {
  let own: number | null = null;
  return lines.map((line) => {
    const read: Read = {
      ...told(line, { ...around, sinceOwn: own === null ? null : line.real - own }),
      id: line.id,
      at: line.at,
      time: line.time,
      by: line.by ?? null,
    };
    if (line.kind === "own") {
      own = line.real;
    }
    return read;
  });
}

/** The first rule for the server's lines that `text` fits, whenever it comes. */
const serversRule = (set: RuleSet, text: string): ChatRule | null =>
  otherRules(set).find(
    ({ origin, pattern }) => origin === "server" && fits(pattern, text) !== null,
  ) ?? null;

/**
 * Whether a player could write a line that looks like `text`, where a rule would take it for the server's:
 * in the line as it is, or in what's left of it after a player's name.
 */
export function couldBePlayers(set: RuleSet, read: Pick<Read, "text" | "origin">): boolean {
  const forms = playersForms(set).map(({ pattern }) => pattern);
  const looksLikeServers = (text: string) => serversRule(set, text) !== null;
  const after = [...forms, ...LIKE_PLAYERS].flatMap((form) => fits(form, read.text)?.rest ?? []);
  return (
    after.some(looksLikeServers) ||
    (looksLikeServers(read.text) && (read.origin === "player" || forms.length === 0))
  );
}

const TAG = /^\[[^\]\n]{1,24}\]\s*/;

/** How a line that nothing is known of begins: a tag in brackets, a player's name, or its first words. */
function startOf(text: string): { pattern: string; origin: Origin } {
  const tag = TAG.exec(text)?.[0];
  if (tag !== undefined) {
    const named = new RegExp(`^(${NAME})( ?: ?)`).exec(text.slice(tag.length));
    return named === null
      ? { pattern: `${escaped(tag)}{any}`, origin: "server" }
      : { pattern: `${escaped(tag)}{sender}${named[2] ?? ""}`, origin: "player" };
  }
  const named = new RegExp(`^(<?)${NAME}(>|:| :) `).exec(text);
  if (named !== null) {
    return { pattern: `${named[1] ?? ""}{sender}${named[2] ?? ""} `, origin: "player" };
  }
  const words = text.split(" ");
  const first = words.slice(0, words.length > 3 ? 2 : 1).join(" ");
  return {
    pattern: words.length === 1 ? escaped(text) : `${escaped(first)} {any}`,
    origin: "server",
  };
}

const escaped = (text: string) => text.replace(/[{}]/g, "$&$&");

/** The start `texts` have in common, as a rule's pattern; null if they begin differently. */
export function startOfAll(texts: readonly string[]): { pattern: string; origin: Origin } | null {
  const [first, ...others] = texts;
  if (first === undefined) {
    return null;
  }
  const one = startOf(first);
  // A tag or a name says it best, whatever else is alike in these few lines.
  if (others.every((text) => fits(one.pattern, text) !== null)) {
    return one;
  }
  let alike = 0;
  while (alike < first.length && others.every((text) => text[alike] === first[alike])) {
    alike += 1;
  }
  const words = first.slice(0, first.lastIndexOf(" ", alike) + 1);
  return words.trim().length < 3 ? null : { pattern: `${escaped(words)}{any}`, origin: "server" };
}
