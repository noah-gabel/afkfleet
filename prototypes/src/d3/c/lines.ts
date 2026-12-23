// Option C's lines: what each one is called, where it comes from, and what its blanks hold at first.
// The engine sees the first line as the main activity and every other line as a task.
import { amount, count, interval, listed } from "../../shared/format";
import { SPAWNER_STARS } from "../../shared/world/items";
import type { Main, Plan, Task, When } from "../../shared/world/turnTypes";
import type { FirstLine, LineKind, RoutineLine, RoutineSetup } from "../own";

/** The most lines beside the first: more would leave the first one no time. */
export const MOST_LINES = 6;

export interface LineDef {
  kind: LineKind;
  /** Whether it needs the server's own commands and menus. */
  needsPreset: boolean;
  /** Who made it. */
  from: "afkfleet" | "HugoSMP preset" | "alex";
  /** What the line does, where the sentence doesn't say it. */
  about: string;
  /** How it comes round until somebody chooses; null for a payout, which nobody chooses for them. */
  trigger: "every" | "level" | null;
  /** Whether a bot can have it more than once, with other blanks. */
  many: boolean;
  minutes: number;
  level: number;
}

export const LINES: readonly LineDef[] = [
  {
    kind: "sell",
    needsPreset: true,
    from: "HugoSMP preset",
    about: "Sells what it carries at the server's shop.",
    trigger: "every",
    many: true,
    minutes: 5,
    level: 0,
  },
  {
    kind: "payout",
    needsPreset: true,
    from: "HugoSMP preset",
    about: "Sends everything it has to one player.",
    trigger: null,
    many: false,
    minutes: 24 * 60,
    level: 10_000_000,
  },
  {
    kind: "auction",
    needsPreset: true,
    from: "HugoSMP preset",
    about: "Puts items up for auction, each at your price.",
    trigger: "every",
    many: false,
    minutes: 30,
    level: 0,
  },
  {
    kind: "stars",
    needsPreset: true,
    from: "HugoSMP preset",
    about: `One spawner costs ${SPAWNER_STARS} stars.`,
    trigger: "level",
    many: false,
    minutes: 0,
    level: SPAWNER_STARS,
  },
  {
    kind: "vendor",
    needsPreset: true,
    from: "alex",
    about: "Clicks the star vendor, which has 12 stars an hour for you.",
    trigger: "every",
    many: false,
    minutes: 60,
    level: 0,
  },
  {
    kind: "eat",
    needsPreset: false,
    from: "afkfleet",
    about: "Eats food out of its inventory.",
    trigger: "level",
    many: false,
    minutes: 0,
    level: 14,
  },
  {
    kind: "drop",
    needsPreset: false,
    from: "afkfleet",
    about: "Throws away what only fills its inventory.",
    trigger: "every",
    many: false,
    minutes: 10,
    level: 0,
  },
];

/** The line kind `kind`. */
export function lineDef(kind: LineKind): LineDef {
  const found = LINES.find((one) => one.kind === kind);
  if (found === undefined) {
    throw new Error(`no line ${kind}`);
  }
  return found;
}

/** The first blank of `line` nobody filled in yet; null when the line is ready. */
export function emptyBlank(line: RoutineLine): BlankId | null {
  switch (line.kind) {
    case "sell":
    case "drop":
      return line.items.length === 0 ? "items" : null;
    case "auction":
      return Object.keys(line.prices).length === 0 ? "prices" : null;
    case "payout":
      return line.to === "" ? "to" : line.by === null ? "when" : null;
    default:
      return null;
  }
}

function whenOf(line: RoutineLine): When {
  if (!line.on) {
    return { at: "asked" };
  }
  switch (line.by) {
    case null:
    case "asked":
      return { at: "asked" };
    case "every":
      return { at: "every", minutes: line.minutes };
    case "level":
      return { at: "level", value: line.level };
  }
}

function mainOf(setup: RoutineSetup): Main {
  switch (setup.first) {
    case "stand":
      return { kind: "stand", key: "first:stand", moves: false };
    case "hold":
      return {
        kind: "click",
        key: "first:hold",
        button: "right",
        everyMs: null,
        holds: null,
      };
    case "hit":
      return {
        kind: "click",
        key: "first:hit",
        button: "left",
        everyMs: 1_500,
        holds: null,
      };
    case "mine":
      return { kind: "mine", key: "first:mine", blocks: setup.blocks, sparesTool: true };
    case "place":
      return { kind: "place", key: "first:place", block: setup.block ?? "Stone", everyS: 2 };
  }
}

/** What `setup` makes a bot do. */
export function planOfRoutine(setup: RoutineSetup): Plan {
  return {
    main: mainOf(setup),
    tasks: setup.lines
      .filter((line) => emptyBlank(line) === null)
      .map(
        (line): Task => ({
          key: line.id,
          kind: line.kind,
          when: whenOf(line),
          items: line.kind === "auction" ? Object.keys(line.prices) : line.items,
          prices: line.prices,
          to: line.to,
        }),
      ),
  };
}

/** A line of `kind` with its blanks as they come. */
export function newLine(kind: LineKind, id: string, more: Partial<RoutineLine> = {}): RoutineLine {
  const { trigger, minutes, level } = lineDef(kind);
  return {
    id,
    kind,
    on: true,
    items: [],
    prices: {},
    to: "",
    by: trigger,
    minutes,
    level,
    ...more,
  };
}

/** What the first line can be, as it reads there. */
export const FIRST_LINES: readonly {
  value: FirstLine;
  words: string;
  /** What the bot does, after its name; and the same for the column's narrow row. */
  verb: string;
  short: string;
}[] = [
  { value: "stand", words: "Stand still", verb: "stands still", short: "AFK" },
  {
    value: "hold",
    words: "Hold right-click on what's in front",
    verb: "holds right-click",
    short: "Clicks",
  },
  { value: "hit", words: "Hit what's in front", verb: "hits", short: "Hits" },
  { value: "mine", words: "Mine what's in front", verb: "mines", short: "Mines" },
  { value: "place", words: "Place blocks", verb: "places blocks", short: "Places" },
];

/** What a line does, after the bot's name. */
export const VERBS: Record<LineKind, string> = {
  sell: "sells",
  payout: "pays out",
  eat: "eats",
  stars: "buys spawners",
  auction: "lists at auction",
  drop: "drops items",
  vendor: "collects stars",
};

/** A blank of a line: what fills it. */
export type BlankId = "items" | "prices" | "to" | "when";
/** A piece of a line's sentence: words, or a blank with what stands in it. */
export type Piece =
  | string
  | { blank: BlankId; text: string; empty: boolean; items?: readonly string[] };

/** `line` as its sentence. */
export function sentenceOf(line: RoutineLine): readonly Piece[] {
  const items: Piece = {
    blank: "items",
    text: line.items.length === 0 ? "which items?" : listed(line.items),
    empty: line.items.length === 0,
    items: line.items,
  };
  const when = whenPieces(line);
  switch (line.kind) {
    case "sell":
      return ["Sell", items, ...when];
    case "drop":
      return ["Drop", items, ...when];
    case "auction": {
      const names = Object.keys(line.prices);
      return [
        "List",
        {
          blank: "prices",
          text: names.length === 0 ? "which items?" : listed(names),
          empty: names.length === 0,
          items: names,
        },
        "at auction",
        ...when,
      ];
    }
    case "payout":
      return [
        "Pay out to",
        { blank: "to", text: line.to === "" ? "whom?" : line.to, empty: line.to === "" },
        ...when,
      ];
    case "eat":
      return ["Eat", ...when];
    case "stars":
      return ["Turn stars into spawners", ...when];
    case "vendor":
      return ["Collect stars at the vendor", ...when];
  }
}

function whenPieces(line: RoutineLine): Piece[] {
  const blank = (text: string): Piece => ({ blank: "when", text, empty: false });
  if (line.by === null) {
    return [{ blank: "when", text: "when?", empty: true }];
  }
  if (line.by === "asked") {
    return [blank("only when I press it")];
  }
  if (line.by === "every") {
    return ["every", blank(interval(line.minutes))];
  }
  switch (line.kind) {
    case "payout":
      return ["when it has more than", blank(amount(line.level))];
    case "stars":
      return ["when it has", blank(count(line.level))];
    case "eat":
      return [blank("when hungry")];
    default:
      return [];
  }
}

/** `line`'s sentence as plain words. */
export function lineWords(line: RoutineLine): string {
  return sentenceOf(line)
    .map((piece) => (typeof piece === "string" ? piece : piece.text))
    .join(" ");
}

/** A bot that stands still and does nothing else. */
export const PLAIN_ROUTINE: RoutineSetup = {
  face: "c",
  first: "stand",
  spot: null,
  blocks: [],
  block: null,
  lines: [],
  shelf: [],
};
