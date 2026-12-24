// Option C, "Try it": what a bot saw when it opened a server's sell menu, and whether each value fits that.
// Only what can be seen without selling, paying or being thrown out can be tried; the rest says so.
import {
  type DetailKey,
  type Details,
  detailOf,
  type Misfit,
  menuOf,
  readAs,
  repliedTo,
  sidebarOf,
} from "../shared/world/presets";
import type { Bot } from "../shared/world/types";

export interface Seen {
  bot: string;
  /** When, on the world's clock. */
  at: number;
  /** The command it typed. */
  command: string;
  /** The menu's title and buttons; null where the server didn't know the command. */
  menu: { title: string; slots: readonly (string | null)[] } | null;
  /** What stands at the side of the game's screen. */
  lines: readonly { label: string; value: string }[];
}

/** What `bot` sees on a server that's `real` when it types `command`. */
export const seenBy = (bot: Bot, real: Details, command: string, at: number): Seen => ({
  bot: bot.name,
  at,
  command,
  menu: command !== "" && command === real.sell ? { title: real.title, slots: menuOf(real) } : null,
  lines: sidebarOf(real, bot),
});

/** What stands in the blanks where the app shows a server's answer. */
const A_SALE = { count: 1920, what: "sweet berries", money: 1_248_000 };

export interface Fit {
  /** Null while there's nothing filled in to compare. */
  fits: boolean | null;
  says: string;
  /** What the bot saw instead, each to be taken with one press. */
  uses: readonly { label: string; values: Partial<Details> }[];
}

/** The buttons of the menu, by name. */
export const buttonsOf = ({ menu }: Seen): readonly string[] =>
  menu?.slots.filter((one) => one !== null) ?? [];

const quoted = (names: readonly string[]) => names.map((one) => `“${one}”`).join(", ");

/** How a line of the sidebar is most likely read. */
const guessed = (value: string): string =>
  /[KMB]$/i.test(value) ? (value.includes(".") ? "point" : "comma") : "whole";

function lineFit(
  line: "money" | "starsLine",
  kind: "moneyKind" | "starsKind",
  draft: Details,
  { bot, lines }: Seen,
): Fit {
  const found = lines.find((one) => one.label === draft[line]);
  if (found !== undefined) {
    const read = readAs(draft[kind], found.value);
    return read === null
      ? { fits: false, says: `${bot} sees “${found.value}” there. Say how it's read.`, uses: [] }
      : { fits: true, says: `${bot} sees “${found.value}” and reads ${read}.`, uses: [] };
  }
  return {
    fits: draft[line] === "" ? null : false,
    says: `${bot} sees these lines. Which one is it?`,
    uses: lines.map(({ label, value }) => ({
      label: `${label}: ${value}`,
      values: { [line]: label, [kind]: guessed(value) },
    })),
  };
}

/** How the value of `key` in `draft` fits what was `seen`; null where that can't tell. */
export function fitOf(key: DetailKey, draft: Details, seen: Seen | null): Fit | null {
  if (seen === null) {
    return null;
  }
  const { bot, menu } = seen;
  if (key === "money") {
    return lineFit("money", "moneyKind", draft, seen);
  }
  if (key === "starsLine") {
    return lineFit("starsLine", "starsKind", draft, seen);
  }
  if (key === "sell") {
    if (draft.sell !== seen.command) {
      return null;
    }
    return menu === null
      ? { fits: false, says: `The server told ${bot}: “Unknown command”.`, uses: [] }
      : { fits: true, says: `It opened a menu for ${bot}.`, uses: [] };
  }
  if (menu === null || (key !== "title" && key !== "button")) {
    return null;
  }
  const value = draft[key];
  if (key === "title") {
    return value === menu.title
      ? { fits: true, says: `It's what ${bot} sees.`, uses: [] }
      : {
          fits: value === "" ? null : false,
          says: `${bot} sees “${menu.title}”.`,
          uses: [{ label: "Use that", values: { title: menu.title } }],
        };
  }
  const names = buttonsOf(seen);
  return names.includes(value)
    ? { fits: true, says: `${bot} sees a button with that name.`, uses: [] }
    : {
        fits: value === "" ? null : false,
        says: `${bot} sees the buttons ${quoted(names)}. Which one sells?`,
        uses: names.map((label) => ({ label, values: { button: label } })),
      };
}

/**
 * What the job of `bot` ran into, for a value that opening the menu can't show: the server's answer to a
 * sale, or a command it doesn't know. Null for the others, and once a command is another one.
 */
export function ranInto(
  { key, knows, sees }: Misfit,
  bot: Pick<Bot, "name">,
  draft: Details,
): Fit | null {
  if (key === "reply") {
    return draft.reply === sees
      ? { fits: true, says: `It's what ${bot.name} got after its sale.`, uses: [] }
      : {
          fits: false,
          says: `After its sale ${bot.name} got “${repliedTo(sees, A_SALE)}”.`,
          uses: [{ label: "Use that, with blanks", values: { reply: sees } }],
        };
  }
  return detailOf(key).kind === "command" && key !== "sell" && draft[key] === knows
    ? { fits: false, says: `The server told ${bot.name}: “Unknown command”.`, uses: [] }
    : null;
}

/** The values a try can tell something about. */
export const TRIED: readonly DetailKey[] = ["sell", "title", "button", "money", "starsLine"];
