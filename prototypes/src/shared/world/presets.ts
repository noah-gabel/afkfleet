// D9: what a fleet knows of a server. A preset is values and nothing else, whoever made it: the commands,
// the sell menu's title and button, the lines the server prints. There are three kinds of the same form:
// one that ships with afkfleet and applies by itself, a person's own, and a copy of another. Every value is
// made up here. Nothing in this file changes the fake world; servers.ts does.
import { count, money } from "../format";
import { ITEMS } from "./items";
import type { TaskKind } from "./turnTypes";
import type { Bot, ServerId } from "./types";

export type DetailKey =
  | "sell"
  | "title"
  | "button"
  | "reply"
  | "balance"
  | "pay"
  | "paid"
  | "auction"
  | "stars"
  | "money"
  | "moneyKind"
  | "starsLine"
  | "starsKind"
  | "elsewhere";

/** Everything known of one server; "" is what nobody has filled in. */
export type Details = Readonly<Record<DetailKey, string>>;

export type DetailGroup = "selling" | "paying" | "commands" | "sidebar" | "elsewhere";

export const GROUPS: Readonly<Record<DetailGroup, { title: string; about: string }>> = {
  selling: { title: "The sell menu", about: "What Sell opens, presses and waits for." },
  paying: {
    title: "Paying out",
    about: "Who gets money, and how much, is each bot's own setting and never in a preset.",
  },
  commands: { title: "Other commands", about: "Only their names." },
  sidebar: {
    title: "The server's sidebar",
    about: "The lines at the right of the game that a bot reads.",
  },
  elsewhere: {
    title: "Someone else logged in",
    about: "With one of these texts the bot pauses, so it never throws a person out.",
  },
};

export interface Detail {
  key: DetailKey;
  group: DetailGroup;
  label: string;
  /**
   * `command`: a command's name. `pattern`: a line with blanks in it, `patterns`: one or more of them, a line
   * each. `reading`: how a value is read. `texts`: one or more, a line each.
   */
  kind: "command" | "text" | "pattern" | "patterns" | "reading" | "texts";
  /** What an empty field shows. */
  example: string;
  hint?: string;
}

export const DETAILS: readonly Detail[] = [
  {
    key: "sell",
    group: "selling",
    label: "Command that opens it",
    kind: "command",
    example: "/sell",
  },
  { key: "title", group: "selling", label: "Its title", kind: "text", example: "Sell Items" },
  {
    key: "button",
    group: "selling",
    label: "The button that sells",
    kind: "text",
    example: "Sell",
  },
  {
    key: "reply",
    group: "selling",
    label: "What the server says after a sale",
    kind: "pattern",
    example: "You sold {count} {item} for {amount}",
  },
  {
    key: "balance",
    group: "paying",
    label: "Says the balance",
    kind: "command",
    example: "/balance",
  },
  { key: "pay", group: "paying", label: "Pays a player", kind: "command", example: "/pay" },
  {
    key: "paid",
    group: "paying",
    label: "What the server says after a payout",
    kind: "patterns",
    example: "You paid {player} {amount}",
    hint: "One answer a line, if the server has several.",
  },
  {
    key: "auction",
    group: "commands",
    label: "Opens the auction",
    kind: "command",
    example: "/ah",
  },
  {
    key: "stars",
    group: "commands",
    label: "Turns stars into spawners",
    kind: "command",
    example: "/stars",
  },
  { key: "money", group: "sidebar", label: "The balance's line", kind: "text", example: "Money" },
  {
    key: "moneyKind",
    group: "sidebar",
    label: "How the balance is read",
    kind: "reading",
    example: "",
  },
  { key: "starsLine", group: "sidebar", label: "The stars' line", kind: "text", example: "Stars" },
  {
    key: "starsKind",
    group: "sidebar",
    label: "How the stars are read",
    kind: "reading",
    example: "",
  },
  {
    key: "elsewhere",
    group: "elsewhere",
    label: "What the server says then",
    kind: "texts",
    example: "This account joined from somewhere else",
    hint: "One text a line.",
  },
];

export const DETAIL_KEYS: readonly DetailKey[] = DETAILS.map((one) => one.key);

/** The detail `key`. */
export function detailOf(key: DetailKey): Detail {
  const found = DETAILS.find((one) => one.key === key);
  if (found === undefined) {
    throw new Error(`no detail ${key}`);
  }
  return found;
}

const IN_WORDS: Readonly<Record<DetailKey, string>> = {
  sell: "the command that opens the sell menu",
  title: "the sell menu's title",
  button: "the button that sells",
  reply: "the server's answer to a sale",
  balance: "the balance's command",
  pay: "the command that pays",
  paid: "the server's answer to a payout",
  auction: "the auction's command",
  stars: "the stars' command",
  money: "the balance's line",
  moneyKind: "how the balance is read",
  starsLine: "the stars' line",
  starsKind: "how the stars are read",
  elsewhere: "the texts for someone else's login",
};

/** The detail `key` in the middle of a sentence. */
export const inWords = (key: DetailKey): string => IN_WORDS[key];

/** The kinds of values a line of the sidebar can hold. */
export const READINGS: readonly { value: string; label: string }[] = [
  { value: "", label: "Not read" },
  { value: "comma", label: "An amount like 1,25M" },
  { value: "point", label: "An amount like 1.25M" },
  { value: "whole", label: "A whole number" },
];

/** `value` of the detail `key` as a list or a sentence shows it. */
export function shownValue(key: DetailKey, value: string): string {
  if (detailOf(key).kind === "reading") {
    return READINGS.find((one) => one.value === value)?.label ?? value;
  }
  return value === "" ? "nothing" : value.split("\n").join(" · ");
}

const COMMAND = /^\/[a-z][a-z0-9_-]{0,31}$/i;

/** The blanks a pattern can have, and what each stands for. */
export const BLANKS: Readonly<Partial<Record<DetailKey, readonly Blank[]>>> = {
  reply: [
    { name: "count", label: "how many" },
    { name: "item", label: "what" },
    { name: "amount", label: "how much" },
  ],
  paid: [
    { name: "player", label: "who" },
    { name: "amount", label: "how much" },
  ],
};
export interface Blank {
  name: string;
  label: string;
}

/** The answers the value `text` holds, a line each: a server can have several for the same thing. */
export const answersIn = (text: string): readonly string[] => [
  ...new Set(
    text
      .split("\n")
      .map((line) => line.trim())
      .filter((line) => line !== ""),
  ),
];

/** `text` as the detail `key` keeps it: several answers without empty lines and doubles. */
export const tidied = (key: DetailKey, text: string): string =>
  detailOf(key).kind === "patterns" ? answersIn(text).join("\n") : text.trim();

/** `value` with the answer `text` beside those it has. */
export const withAnswer = (value: string, text: string): string =>
  answersIn(`${value}\n${text}`).join("\n");

/** The pattern `value` in its parts: the server's own words, and the blanks between them. */
export function partsOf(key: DetailKey, value: string): readonly (string | Blank)[] {
  const blanks = BLANKS[key] ?? [];
  return value
    .split(/(\{[a-z]+\})/)
    .filter((part) => part !== "")
    .map((part) => blanks.find((one) => part === `{${one.name}}`) ?? part);
}

/** An amount or a number as a server writes it. */
const NUMBER = /\d[\d.,]*\s?[KMB]?\b/gi;

/**
 * The server's sentence `text` as the pattern `key` holds: what's different each time becomes a blank.
 * `players`: the names that may stand in it. Null where it has no amount, so it's another sentence.
 */
export function withBlanks(
  key: DetailKey,
  text: string,
  players: readonly string[],
): string | null {
  const blanks = BLANKS[key] ?? [];
  const has = (name: string) => blanks.some((one) => one.name === name);
  let made = text;
  for (const player of players) {
    made = has("player") ? made.replace(player, "{player}") : made;
  }
  const item = ITEMS.find((one) => made.toLowerCase().includes(one.name.toLowerCase()));
  if (has("item") && item !== undefined) {
    const at = made.toLowerCase().indexOf(item.name.toLowerCase());
    made = `${made.slice(0, at)}{item}${made.slice(at + item.name.length)}`;
  }
  // The last number is the amount, and one before it is how many.
  const numbers = [...made.matchAll(NUMBER)];
  const last = numbers.at(-1);
  if (last === undefined) {
    return null;
  }
  made = `${made.slice(0, last.index)}{amount}${made.slice(last.index + last[0].length)}`;
  const first = numbers[0];
  return has("count") && first !== undefined && first !== last
    ? `${made.slice(0, first.index)}{count}${made.slice(first.index + first[0].length)}`
    : made;
}

/** What's wrong with `value` as the detail `key`; null if it can be kept. Empty always can. */
export function wrongIn(key: DetailKey, value: string): string | null {
  if (value === "") {
    return null;
  }
  switch (detailOf(key).kind) {
    case "patterns":
      return (
        answersIn(value)
          .map((line) => wrongInPattern(key, line))
          .find((wrong) => wrong !== null) ?? null
      );
    case "pattern":
      return wrongInPattern(key, value);
    case "command":
      return COMMAND.test(value)
        ? null
        : !value.startsWith("/")
          ? "A command begins with /."
          : key === "pay"
            ? "Only the command's name, such as /pay. Who gets money, and how much, is each bot's own setting. A preset never names a player."
            : "Only the command's name, such as /sell. No player and no amount after it: a preset holds nothing of a person.";
    default:
      return null;
  }
}

/** What's wrong with the one sentence `line`, in which the blanks of `key` can stand. */
function wrongInPattern(key: DetailKey, line: string): string | null {
  const unknown = [...line.matchAll(/\{([^}]*)\}/g)].find(
    ([, name]) => !(BLANKS[key] ?? []).some((one) => one.name === name),
  );
  return unknown !== undefined
    ? `There's no blank ${unknown[0]} here.`
    : line.includes("{amount}")
      ? null
      : "It needs a blank for how much: {amount}.";
}

/** What an admin can correct in a shipped preset: what bots read, and never what they type. */
const CORRECTABLE: readonly DetailKey[] = [
  "title",
  "button",
  "reply",
  "paid",
  "money",
  "starsLine",
];
export const isCorrectable = (key: DetailKey): boolean => CORRECTABLE.includes(key);

/** What a server without details has. */
export const NO_DETAILS: Details = {
  sell: "",
  title: "",
  button: "",
  reply: "",
  balance: "",
  pay: "",
  paid: "",
  auction: "",
  stars: "",
  money: "",
  moneyKind: "",
  starsLine: "",
  starsKind: "",
  elsewhere: "",
};

const HUGO: Details = {
  sell: "/sell",
  title: "Sell Items",
  button: "Sell all",
  reply: "You sold {count} {item} for {amount}",
  balance: "/balance",
  pay: "/pay",
  paid: "You paid {player} {amount}",
  auction: "/ah",
  stars: "/stars",
  money: "Money",
  moneyKind: "comma",
  starsLine: "Stars",
  starsKind: "whole",
  elsewhere: "This account joined from somewhere else",
};

/** Example Survival has a market, and neither an auction nor stars. */
const EXAMPLE: Details = {
  ...NO_DETAILS,
  sell: "/sell",
  title: "Market",
  button: "Sell everything",
  reply: "Sold {count} {item}, you got {amount}",
  balance: "/balance",
  pay: "/pay",
  paid: "{amount} went to {player}",
  money: "Coins",
  moneyKind: "comma",
  elsewhere: "You are online from another place",
};

/** How each server really is at the start. */
export const REAL: Readonly<Record<ServerId, Details>> = {
  hugo: HUGO,
  example: EXAMPLE,
  creative: NO_DETAILS,
  other: NO_DETAILS,
};

/** What a new release's preset knows more: one text each time, until there's none left. */
export const MORE_TEXTS: readonly string[] = [
  "Your account was opened on another PC",
  "A newer session took over",
];

/** What a new release says about a value that an admin corrected: something else again. */
export const RELEASE_SAYS: Readonly<Partial<Record<DetailKey, string>>> = {
  title: "Sell your items",
  sell: "/sellitems",
  button: "Sell everything",
  reply: "Sold {count} {item} for {amount}",
  paid: "{amount} sent to {player}",
  money: "Balance",
  starsLine: "Star count",
};

/** What a server says after a payout once it's changed. */
export const OTHER_PAID: Readonly<Record<ServerId, string>> = {
  hugo: "Payment of {amount} to {player} complete",
  example: "{player} received {amount}",
  creative: "Sent {amount} to {player}",
  other: "Sent {amount} to {player}",
};

/** What HugoSMP calls its sell command once it's renamed. */
export const RENAMED_SELL = "/sellall";

/** Commands a server knows under a second name too. */
const ALSO: Readonly<Record<string, readonly string[]>> = {
  "/sell": ["/sellmenu"],
  [RENAMED_SELL]: ["/sellitems"],
  "/balance": ["/bal"],
  "/ah": ["/auction"],
};

/** The version of HugoSMP's preset the prototype opens with. */
export const FIRST_VERSION = 3;

/** What a bot types that opens no menu and takes it somewhere else, on every server here. */
const SPAWN = "/spawn";

/** What an admin put, or suggests, in the place of a shipped value. */
export interface Correction {
  text: string;
  who: string;
  /** On the world's clock. */
  at: number;
}

/** The preset that ships for a server. It's never edited itself: corrections lie beside it. */
export interface Shipped {
  version: number;
  details: Details;
  corrections: Readonly<Partial<Record<DetailKey, Correction>>>;
  /**
   * D9-8: the commands an admin suggests in the place of the shipped ones. None of them changes a bot: each
   * types it once someone with Manage on it has accepted (`PresetWorld.takes`).
   */
  suggested: Readonly<Partial<Record<DetailKey, Correction>>>;
  /** What's corrected or suggested and the newest release says anew: an admin picks one of the two. */
  asks: readonly DetailKey[];
}

/** Which preset is meant: the one that ships for a server, or somebody's own. */
export type PresetRef = { server: ServerId } | { own: string };

/**
 * D9-7: a server's answer to a payout that a preset doesn't know, for whoever may change that preset. Who
 * was paid and how much never got here: they're blanks.
 */
export interface Reply {
  preset: PresetRef;
  text: string;
  /** Everyone who suggested the same sentence, the first one first. */
  by: readonly string[];
  /** When the last of them did, on the world's clock. */
  at: number;
}

/** A preset somebody made themselves, from scratch or as a copy. */
export interface OwnPreset {
  id: string;
  name: string;
  owner: string;
  server: ServerId;
  /** One more with each change. */
  version: number;
  details: Details;
  /** Whether everyone in the fleet can pick it. */
  shared: boolean;
  /** What it was copied from, as that was when its owner last looked at the differences. */
  copied: { version: number; details: Details } | null;
}

/**
 * A person's own preset on a bot: with the values its people accepted, whatever became of it since. Its
 * name and its owner are here too: the preset itself may be deleted by now (D9-10).
 */
export interface Picked {
  id: string;
  name: string;
  owner: string;
  version: number;
  details: Details;
  /** Who put it on the bot. */
  by: string;
  /** The version they said no to. */
  kept: number | null;
  /** Its owner deleted it, and they said that the bot keeps it. */
  stays: boolean;
}

/** What a menu, or a command without one, showed to a bot. */
export type Opened =
  | { what: "menu"; title: string; slots: readonly (MenuButton | null)[] }
  /** The server only said something. `moves`: and it took the bot somewhere else. */
  | { what: "said"; text: string; moves?: boolean }
  /** The bot left before it could look. */
  | { what: "gone" };

/** Something in a menu: its name, and the item it's drawn as. */
export interface MenuButton {
  name: string;
  item: string;
}

/** A menu being opened through a bot, for whoever fills in a preset. It's kept nowhere else. */
export interface Look {
  bot: string;
  command: string;
  /** `waits`: a payout runs, and nothing may come between. */
  state: "waits" | "opens" | "open";
  /** When it's open, on the world's clock. */
  opensAt: number;
  opened: Opened | null;
}

/** Everything D9 adds to the fake world. */
export interface PresetWorld {
  /** How each server is now, whatever anybody knows of it. */
  real: Readonly<Record<ServerId, Details>>;
  shipped: Readonly<Partial<Record<ServerId, Shipped>>>;
  own: readonly OwnPreset[];
  /** By the bot's name; one without goes by the preset that ships for its server. */
  picks: Readonly<Record<string, Picked>>;
  /** By the bot's name: the suggested commands its people accepted. They belong to its setup (D9-8). */
  takes: Readonly<Record<string, Readonly<Partial<Record<DetailKey, string>>>>>;
  /** What's suggested as a server's answer to a payout (D9-7). */
  replies: readonly Reply[];
  /** Those that whoever may change the preset turned down: nobody's payout suggests them again. */
  declined: readonly Pick<Reply, "preset" | "text">[];
  look: Look | null;
  /** The latest looks through bots, for the limit. */
  looked: readonly { what: LookAt; at: number }[];
  /** The bar's: a payout has just begun when the next menu is to be opened. */
  payoutFirst: boolean;
}

export type LookAt = "sidebar" | "menu";

/** How often a person may look, within this many seconds. */
export const LOOKS = { within: 10 * 60, sidebar: 40, menu: 6 } as const;

/** The shipped values with what an admin corrected in them: what the bots go by. */
export function withCorrections({ details, corrections }: Shipped): Details {
  const known = { ...details };
  for (const key of DETAIL_KEYS) {
    known[key] = corrections[key]?.text ?? details[key];
  }
  return known;
}

/** Where `one` says something else than `other`. */
export const differs = (one: Details, other: Details): readonly DetailKey[] =>
  DETAIL_KEYS.filter((key) => one[key] !== other[key]);

/** What didn't fit: which detail, what the bot knew, and what it saw. `none`: it goes by no preset at all. */
export interface Misfit {
  key: DetailKey;
  knows: string;
  sees: string;
  none?: true;
}

/** Whether `details` say nothing at all. */
export const isEmpty = (details: Details): boolean =>
  Object.values(details).every((value) => value === "");

/** What each task needs to know of a server. The answer to a payout is only known once it's paid. */
const NEEDS: Partial<Record<TaskKind, readonly DetailKey[]>> = {
  sell: ["sell", "title", "button", "reply"],
  auction: ["auction"],
  payout: ["balance", "pay", "paid"],
  stars: ["stars"],
  balance: ["balance"],
};

/** Whether `details` hold everything `kind` needs. */
export function allows(details: Details, kind: TaskKind): boolean {
  return (NEEDS[kind] ?? []).every((key) => details[key] !== "");
}

/** What `kind` needs that `details` don't hold yet. */
export function lacks(details: Details, kind: TaskKind): readonly DetailKey[] {
  return (NEEDS[kind] ?? []).filter((key) => details[key] === "");
}

/** Whether `knows` does on a server what `is` does there. */
export const fits = (key: DetailKey, knows: string, is: string): boolean =>
  knows === is || (detailOf(key).kind === "command" && ALSO[is]?.includes(knows) === true);

/** The first thing about `kind` that isn't as `known` has it; null if all of it fits. */
export function misfitOf(kind: TaskKind, known: Details, real: Details): Misfit | null {
  const key = (NEEDS[kind] ?? []).find(
    (one) => one !== "paid" && !fits(one, known[one], real[one]),
  );
  return key === undefined
    ? null
    : { key, knows: known[key], sees: real[key], ...(isEmpty(known) ? { none: true } : {}) };
}

/** Whether a bot that knows `known` can read the balance and the stars on a server that's `real`. */
export function readsOf(known: Details, real: Details): { balance: boolean; stars: boolean } {
  const reads = (line: DetailKey, kind: DetailKey) =>
    known[line] !== "" && known[line] === real[line] && known[kind] === real[kind];
  return { balance: reads("money", "moneyKind"), stars: reads("starsLine", "starsKind") };
}

/** What isn't as the preset says, in plain words. `server`: its name. */
export function misfitWords({ key, knows, sees, none }: Misfit, server: string): string {
  if (none) {
    return `${server} has no preset, so it doesn't know what to type there.`;
  }
  if (knows === "") {
    return `Its preset doesn't say ${inWords(key)}.`;
  }
  switch (key) {
    case "title":
      return `${server}'s sell menu has another name now: “${sees}”.`;
    case "button":
      return `The button that sells has another name on ${server} now: “${sees}”.`;
    case "reply":
      return `${server} answers a sale in other words now.`;
    default:
      return `${server} doesn't know the command ${knows}.`;
  }
}

/** The server's line `text` as a bot reads it; null where that gives no number. */
export function readAs(kind: string, text: string): string | null {
  const found = /^([\d.,]+)\s*([KMB]?)$/i.exec(text.trim());
  if (found === null || kind === "") {
    return null;
  }
  const [, digits = "", unit = ""] = found;
  const plain =
    kind === "comma"
      ? digits.replaceAll(".", "").replace(",", ".")
      : kind === "point"
        ? digits.replaceAll(",", "")
        : digits.replaceAll(/[.,]/g, "");
  const times = kind === "whole" ? 1 : ({ K: 1e3, M: 1e6, B: 1e9 }[unit.toUpperCase()] ?? 1);
  const value = Math.round(Number(plain) * times);
  return Number.isFinite(value) ? count(value) : null;
}

/** The sidebar as `bot` sees it on its server, the lines nobody reads included. */
export function sidebarOf(
  real: Details,
  bot: Seen<"server" | "balance" | "stars">,
): { title: string; lines: readonly { label: string; value: string }[] } {
  const inHugo = bot.server === "hugo";
  return {
    title: inHugo ? "HugoSMP" : bot.server === "example" ? "Example" : "Creative",
    lines: [
      { label: inHugo ? "Rank" : "World", value: inHugo ? "Farmer" : "Overworld" },
      ...(real.money === "" ? [] : [{ label: real.money, value: money(bot.balance) }]),
      ...(real.starsLine === "" ? [] : [{ label: real.starsLine, value: count(bot.stars) }]),
      ...(inHugo ? [{ label: "Gems", value: "42" }] : []),
      { label: "Online", value: inHugo ? "128" : "42" },
    ],
  };
}
/** A part of a bot. */
type Seen<Key extends keyof Bot> = { readonly [One in Key]: Bot[One] };

/** How a line of the sidebar is most likely read. */
export const guessedKind = (value: string): string =>
  /^[\d.,]+\s*[KMB]$/i.test(value)
    ? value.includes(".")
      ? "point"
      : "comma"
    : /^[\d.,]+$/.test(value)
      ? "whole"
      : "";

/** A chest's slots, with `buttons` at their places. */
function chest(rows: number, buttons: Readonly<Record<number, MenuButton>>) {
  return Array.from({ length: rows * 9 }, (_, at) => buttons[at] ?? null);
}

/** What a bot sees on a server that's `real` when it types `command`. */
export function openedBy(real: Details, command: string, bot: Seen<"balance">): Opened {
  const is = (key: DetailKey) => real[key] !== "" && fits(key, command, real[key]);
  if (is("sell")) {
    return {
      what: "menu",
      title: real.title,
      slots: chest(3, {
        11: { name: "What the shop pays", item: "Book" },
        13: { name: real.button, item: "Emerald" },
        15: { name: "Your last sales", item: "Paper" },
        18: { name: "Back", item: "Arrow" },
        26: { name: "Close", item: "Redstone" },
      }),
    };
  }
  if (is("auction")) {
    return {
      what: "menu",
      title: "Auction House",
      slots: chest(4, {
        10: { name: "Diamond", item: "Diamond" },
        11: { name: "Oak log", item: "Oak log" },
        12: { name: "Honey bottle", item: "Honey bottle" },
        14: { name: "Obsidian", item: "Obsidian" },
        27: { name: "Page before", item: "Arrow" },
        31: { name: "Your listings", item: "Paper" },
        35: { name: "Next page", item: "Arrow" },
      }),
    };
  }
  if (is("stars")) {
    return {
      what: "menu",
      title: "Star Shop",
      slots: chest(3, {
        12: { name: "Spawner", item: "Spawner" },
        14: { name: "Shop voucher", item: "Shop voucher" },
        26: { name: "Close", item: "Redstone" },
      }),
    };
  }
  if (is("balance")) {
    return { what: "said", text: `Your balance: ${money(bot.balance)}` };
  }
  if (command === SPAWN) {
    return { what: "said", text: "You're at the spawn now.", moves: true };
  }
  return {
    what: "said",
    text: is("pay") ? `Usage: ${command} <player> <amount>` : "Unknown command",
  };
}

/** The server's answer to a sale, its blanks filled in. */
export function repliedTo(
  reply: string,
  sale: { count: number; what: string; money: number },
): string {
  return reply
    .replace("{count}", count(sale.count))
    .replace("{item}", sale.what)
    .replace("{amount}", money(sale.money));
}

/** The server's answer to a payout, its blanks filled in. */
export const paidTo = (answer: string, to: string, amount: number): string =>
  answer.replace("{player}", to).replace("{amount}", money(amount));

/** What every preset says about its server's rules. */
export const RULES_NOTE = "Check this server's rules on bots before you use this.";
