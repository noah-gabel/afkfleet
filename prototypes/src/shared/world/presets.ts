// D9: what a fleet knows of a server. A server's details are values and nothing else: the commands, the
// sell menu's title and button, the lines the server prints. Every one of them is made up here. Nothing in
// this file changes the fake world; servers.ts does.
import { count, money } from "../format";
import type { TaskKind } from "./turnTypes";
import type { Bot, ServerId } from "./types";

/** D9's three ways a preset can be: a file of values, a bundle with jobs, the fleet's own copy. */
export type PresetOption = "a" | "b" | "c";

export type DetailKey =
  | "sell"
  | "title"
  | "button"
  | "reply"
  | "balance"
  | "pay"
  | "auction"
  | "stars"
  | "money"
  | "moneyKind"
  | "starsLine"
  | "starsKind"
  | "elsewhere";

/** Everything known of one server; "" is what nobody has filled in. */
export type Details = Readonly<Record<DetailKey, string>>;

export type DetailGroup = "selling" | "commands" | "sidebar" | "elsewhere";

export const GROUPS: Readonly<Record<DetailGroup, { title: string; about: string }>> = {
  selling: { title: "The sell menu", about: "What Sell opens, presses and waits for." },
  commands: {
    title: "Other commands",
    about: "Only their names. Who gets money is each bot's own setting.",
  },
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
   * `command`: a command's name. `pattern`: a line with blanks in it. `reading`: how a value is read.
   * `texts`: one or more, a line each.
   */
  kind: "command" | "text" | "pattern" | "reading" | "texts";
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
    hint: "{count}, {item} and {amount} stand for what's different each time.",
  },
  {
    key: "balance",
    group: "commands",
    label: "Says the balance",
    kind: "command",
    example: "/balance",
  },
  { key: "pay", group: "commands", label: "Pays a player", kind: "command", example: "/pay" },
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

/** What's wrong with `value` as the detail `key`; null if it can be kept. Empty always can. */
export function wrongIn(key: DetailKey, value: string): string | null {
  if (value === "") {
    return null;
  }
  switch (detailOf(key).kind) {
    case "command":
      return COMMAND.test(value)
        ? null
        : value.startsWith("/")
          ? "Only the command's name, such as /sell. No player and no amount after it."
          : "A command begins with /.";
    case "pattern":
      return value.includes("{amount}")
        ? null
        : "It needs {amount}, where the server says how much it was.";
    default:
      return null;
  }
}

/** What a server without details has. */
export const NO_DETAILS: Details = {
  sell: "",
  title: "",
  button: "",
  reply: "",
  balance: "",
  pay: "",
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
  button: "Sell",
  reply: "You sold {count} {item} for {amount}",
  balance: "/balance",
  pay: "/pay",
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
  button: "Sell all",
  reply: "Sold {count} {item}, you got {amount}",
  balance: "/balance",
  pay: "/pay",
  money: "Coins",
  moneyKind: "comma",
  elsewhere: "You are online from another place",
};

/** How each server really is at the start. */
export const REAL: Readonly<Record<ServerId, Details>> = {
  hugo: HUGO,
  example: EXAMPLE,
  creative: NO_DETAILS,
};

/** What a new version of HugoSMP's preset knows more: one text each time, until there's none left. */
export const MORE_TEXTS: readonly string[] = [
  "Your account was opened on another PC",
  "A newer session took over",
];

/** The version of HugoSMP's preset the prototype opens with. */
export const FIRST_VERSION = 3;

export interface Preset {
  version: number;
  details: Details;
}

/** One server as the fleet has it. */
export interface ServerCopy {
  /** The newest preset that ships for it; null where there's none. */
  preset: Preset | null;
  /** What the fleet's bots are given: the preset's, and in C with what an admin changed. */
  details: Details;
  /** C: what an admin had changed and the newest preset says anew. They decide. */
  asks: readonly DetailKey[];
  /** What the newest preset changed by itself. */
  came: readonly DetailKey[];
}

/** What a bot runs with since its last start, or since an admin's change. */
export interface Run {
  /** Of the preset; null where the fleet's own details are all there is, or none. */
  version: number | null;
  details: Details;
}

/** Something the admin's Servers screen says until they've read it. */
export interface Notice {
  id: number;
  server: ServerId;
  /** `version`: a newer one. `appeared`: the server had none before. */
  what: "version" | "appeared";
  version: number;
  at: number;
}

/** Everything D9 adds to the fake world. */
export interface PresetWorld {
  option: PresetOption;
  /** How each server is now, whatever anybody knows of it. */
  real: Readonly<Record<ServerId, Details>>;
  servers: Readonly<Record<ServerId, ServerCopy>>;
  /** Which presets the person has on. HugoSMP's is the bar's choice and isn't here. */
  on: Readonly<Partial<Record<ServerId, boolean>>>;
  /** By the bot's name; one that never ran has none. */
  runs: Readonly<Record<string, Run>>;
  notices: readonly Notice[];
}

/** What didn't fit: which detail, what the bot knew, and what it saw. */
export interface Misfit {
  key: DetailKey;
  knows: string;
  sees: string;
}

/** What each task needs to know of a server. */
const NEEDS: Partial<Record<TaskKind, readonly DetailKey[]>> = {
  sell: ["sell", "title", "button", "reply"],
  auction: ["auction"],
  payout: ["balance", "pay"],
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

/** The first thing about `kind` that isn't as `known` has it; null if all of it fits. */
export function misfitOf(kind: TaskKind, known: Details, real: Details): Misfit | null {
  const key = (NEEDS[kind] ?? []).find((one) => known[one] !== real[one]);
  return key === undefined ? null : { key, knows: known[key], sees: real[key] };
}

/** Whether a bot that knows `known` can read the balance and the stars on a server that's `real`. */
export function readsOf(known: Details, real: Details): { balance: boolean; stars: boolean } {
  const reads = (line: DetailKey, kind: DetailKey) =>
    known[line] !== "" && known[line] === real[line] && known[kind] === real[kind];
  return { balance: reads("money", "moneyKind"), stars: reads("starsLine", "starsKind") };
}

/** The one plain sentence for what doesn't fit. It names no value: everybody may read it. */
export function misfitWords(key: DetailKey): string {
  switch (key) {
    case "title":
      return "The sell menu isn't the one this preset knows.";
    case "button":
      return "The sell menu hasn't got the button this preset knows.";
    case "reply":
      return "The server's answer to a sale isn't the one this preset knows.";
    case "sell":
      return "The server doesn't know the command this preset sells with.";
    case "auction":
      return "The server doesn't know the command this preset lists with.";
    case "stars":
      return "The server doesn't know the command this preset buys spawners with.";
    default:
      return "The server doesn't know the command this preset pays out with.";
  }
}

/** Where the fleet's details differ from its preset's; without one, everything that's filled in. */
export function ownKeys({ preset, details }: ServerCopy): readonly DetailKey[] {
  return DETAIL_KEYS.filter((key) => details[key] !== (preset?.details[key] ?? ""));
}

/** Whether the server has something to switch on: a preset, or details the fleet filled in. */
export function hasDetails({ preset, details }: ServerCopy): boolean {
  return preset !== null || DETAIL_KEYS.some((key) => details[key] !== "");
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
  bot: Pick<Bot, "server" | "balance" | "stars">,
): readonly { label: string; value: string }[] {
  return [
    {
      label: bot.server === "hugo" ? "Rank" : "World",
      value: bot.server === "hugo" ? "Farmer" : "Overworld",
    },
    ...(real.money === "" ? [] : [{ label: real.money, value: money(bot.balance) }]),
    ...(real.starsLine === "" ? [] : [{ label: real.starsLine, value: count(bot.stars) }]),
    { label: "Online", value: bot.server === "hugo" ? "128" : "42" },
  ];
}

/** What's in a server's sell menu: 27 slots, null where nothing is, with the names of its buttons. */
export function menuOf(real: Details): readonly (string | null)[] {
  const slots: (string | null)[] = Array.from({ length: 27 }, () => null);
  slots[18] = "Back";
  slots[22] = real.button;
  slots[26] = "Close";
  return slots;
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

/** The details of the server `name` as the file a preset is, ready to be proposed. */
export function asFile(
  { name, address, version }: { name: string; address: string | null; version: string },
  { preset, details }: Pick<ServerCopy, "preset" | "details">,
): string {
  const quoted = (value: string) => JSON.stringify(value);
  const table = (title: string, entries: readonly (readonly [string, string])[]) => {
    const filled = entries.filter(([, value]) => value !== "");
    return filled.length === 0
      ? []
      : ["", `[${title}]`, ...filled.map(([key, value]) => `${key} = ${quoted(value)}`)];
  };
  const read = (line: DetailKey, kind: DetailKey) =>
    details[line] === ""
      ? ""
      : `${details[line]}, ${details[kind] === "" ? "not read" : details[kind]}`;
  return [
    "# An afkfleet preset: values only, and nothing of a person",
    `name = ${quoted(name)}`,
    `address = ${quoted(address ?? "the server's public address")}`,
    `game = ${quoted(version)}`,
    `version = ${(preset?.version ?? 0) + 1}`,
    ...table("commands", [
      ["sell", details.sell],
      ["balance", details.balance],
      ["pay", details.pay],
      ["auction", details.auction],
      ["stars", details.stars],
    ]),
    ...table("sell_menu", [
      ["title", details.title],
      ["button", details.button],
      ["reply", details.reply],
    ]),
    ...table("sidebar", [
      ["balance", read("money", "moneyKind")],
      ["stars", read("starsLine", "starsKind")],
    ]),
    ...(details.elsewhere === ""
      ? []
      : [
          "",
          "[someone_else]",
          `texts = [${details.elsewhere.split("\n").filter(Boolean).map(quoted).join(", ")}]`,
        ]),
    "",
    "[rules]",
    `note = ${quoted(RULES_NOTE)}`,
  ].join("\n");
}

/** What every preset says about its server's rules. */
export const RULES_NOTE = "Check this server's rules on bots before you use this.";
