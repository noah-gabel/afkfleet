// What a bot does, in the fake engine's words: one main activity all the time, and tasks that take
// turns with it, one owner of the bot at a time (spike S6). D3's three options are three ways to fill
// the same plan; what each option itself remembers is its `own` setup.
import type { Own } from "../../d3/own";

/** A place in the world. */
export interface Spot {
  x: number;
  y: number;
  z: number;
}

/** What a bot does all the time. */
export type Main =
  | { kind: "stand"; key: string; moves: boolean }
  /** `everyMs` null: the button is held down. `holds` null: whatever is in its hand. */
  | {
      kind: "click";
      key: string;
      button: "right" | "left";
      everyMs: number | null;
      holds: string | null;
    }
  /** No `blocks`: anything in front of it. */
  | { kind: "mine"; key: string; blocks: readonly string[]; sparesTool: boolean }
  | { kind: "place"; key: string; block: string; everyS: number };

export type TaskKind =
  | "sell"
  | "payout"
  | "eat"
  | "stars"
  | "auction"
  | "balance"
  /** The held item, once, at auction. */
  | "held"
  | "drop"
  /** The star vendor: a script of the Workshop's. */
  | "vendor";

/** When a task wants its turn. `level` is a balance, a hunger or a number of stars, by its kind. */
export type When =
  | { at: "every"; minutes: number }
  | { at: "level"; value: number }
  | { at: "asked" };

/** Something that takes turns with the main activity. */
export interface Task {
  /** What its counters, its problem and its next time are kept under. */
  key: string;
  kind: TaskKind;
  when: When;
  /** What it sells, lists or drops. */
  items: readonly string[];
  /** What one listing of an item costs, up to 64 of it together; `*` is any other item. */
  prices: Readonly<Record<string, number>>;
  /** Who a payout goes to. */
  to: string;
}

/** Everything a bot does. A task that isn't filled in or is switched off isn't in it. */
export interface Plan {
  main: Main;
  tasks: readonly Task[];
}

/** The task that has the bot right now. */
export interface Turn {
  key: string;
  kind: TaskKind;
  startedAt: number;
  doneAt: number;
  /** What caused it, for a payout; null for the rest. */
  why: string | null;
  /** The server won't answer this one. */
  hangs: boolean;
  /** What it did so far. */
  count: number;
  money: number;
}

/** One payout, and why it was made: `2 days were over`, `it had more than 10M`. */
export interface Payment {
  money: number;
  at: number;
  why: string;
}

/** What was done today under one key. */
export interface Tally {
  count: number;
  money: number;
  times: number;
}

/** What a task said when it ended, shown for a moment. */
export interface Outcome {
  text: string;
  at: number;
  good: boolean;
}

/** Something up for auction. */
export interface Listing {
  item: string;
  count: number;
  price: number;
  sellsAt: number;
}

/** A bot's plan and how it's going. */
export interface BotTurns {
  own: Own;
  plan: Plan;
  /** What it did before it was set up like another bot, to take that back. */
  before: { own: Own; plan: Plan; from: string } | null;
  turn: Turn | null;
  /** The tasks that wait for their turn, in their order. */
  waiting: readonly { key: string; clicked: boolean }[];
  /** When a task is next due, on the world's clock. */
  due: Readonly<Record<string, number>>;
  tally: Readonly<Record<string, Tally>>;
  outcome: Readonly<Record<string, Outcome>>;
  /** What went wrong the last time, in plain words, until it works again. */
  problem: Readonly<Record<string, string>>;
  /** Why a task had nothing to do the last time: "no sweet berries". */
  nothing: Readonly<Record<string, string>>;
  listings: readonly Listing[];
  /** Where it stands now. */
  at: Spot;
  /** What using and mining what's in front of it brings, and what a farm drops onto it as it stands. */
  front: { use: string | null; block: string; falls: string | null };
  /** What's left of its tool, in percent. */
  tool: number;
  /** Whether its next payout is the one that hangs. */
  willHang: boolean;
  /** The last payout under each key, with what caused it. */
  paid: Readonly<Record<string, Payment>>;
  /** The last change of its balance. */
  moved: { amount: number; at: number } | null;
}
