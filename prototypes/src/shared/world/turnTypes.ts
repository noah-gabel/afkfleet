// What a bot does, in the fake engine's words: one main activity all the time, and tasks that take
// turns with it, one owner of the bot at a time (spike S6). D3's three options are three ways to fill
// the same plan; what each option itself remembers is its `own` setup.
import type { Own } from "../../d3/own";
import type { Details, Misfit } from "./presets";
import type { Schedule } from "./schedule";

/** A place in the world. */
export interface Spot {
  x: number;
  y: number;
  z: number;
}

/**
 * Where a job belongs: a world, coordinates in it and some room around them. A bot that isn't there
 * mustn't click or sell, and never walks back by itself.
 */
export interface Post {
  world: string;
  spot: Spot;
  /** Whether `spot` is the block it looks at, and not where it stands. */
  block: boolean;
  /** How far from it still counts, in blocks. */
  room: number;
  /** How long it waits once it's back before it goes on, in seconds. */
  waitS: number;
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

/**
 * When a task wants its turn. `level` is a balance, a hunger or a number of stars, by its kind; `full`
 * is the moment the inventory has no free slot.
 */
export type When =
  | { at: "every"; minutes: number }
  | { at: "level"; value: number }
  | { at: "full" }
  | { at: "schedule"; schedule: Schedule }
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
  /** Switched on, but nothing this job can have: their schedules go on, and none has a turn. */
  resting?: readonly Task[];
  /** Where the job belongs, if it has such a place. */
  post?: Post;
  /** Whether an hour's sales are one line, in the timeline as in the chat. */
  sums?: boolean;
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
  /** One of many a minute: nothing the status line needs to say. */
  quiet?: boolean;
  /** The person asked for it, with "Do it now". */
  clicked: boolean;
  /** D9: what it finds on the server isn't what the bot's preset says. */
  misfit?: Misfit | undefined;
  /** D9: what the bot knew of its server when it began. It ends by that, whatever its preset is by then. */
  knows?: Details | undefined;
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
  /** The person had asked for it: only then its button says it. */
  clicked: boolean;
}

/** One command the job sent, or one line of the server it did something with. */
export interface Exchange {
  id: number;
  /** On the world's clock. */
  at: number;
  sent: boolean;
  /** What's alike has the same, and is one line together. */
  kind: string;
  /** What anyone may see: the command's name, or the server's line. */
  text: string;
  /** What only somebody with Manage sees too: who got it, and how much. */
  detail: string | null;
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
  front: {
    use: string | null;
    block: string;
    falls: string | null;
    /** How much of it a second, where that isn't a small farm's stack a minute. */
    pace?: number;
  };
  /** What's left of its tool, in percent. */
  tool: number;
  /** Whether its next payout is the one that hangs. */
  willHang: boolean;
  /** The last payout under each key, with what caused it. */
  paid: Readonly<Record<string, Payment>>;
  /** The last change of its balance. */
  moved: { amount: number; at: number } | null;
  /** The world it's in now. */
  world: string;
  /** Where it was before something moved it, and when it's brought back, if that's by itself. */
  away: { world: string; at: Spot; backAt: number | null } | null;
  /** Since when it hasn't been on its spot; null while it is and its wait is over. */
  offAt: number | null;
  /** It's back on its spot, and goes on then. */
  goesOnAt: number | null;
  /** The sales of the last hour, the oldest first. */
  sales: readonly { at: number; count: number; money: number }[];
  /** Its last sale, whenever that was. */
  soldAt: number | null;
  /** Since when it could have sold: its last sale, or later, when it began to be able to. */
  sellsSince: number | null;
  /** The fake server takes no sale. */
  noSales: boolean;
  /** What only its person can put right, in plain words. */
  needs: { key: string; text: string; at: number } | null;
  /** The job broke: when, and the number an admin finds the reason under. */
  fault: { at: number; id: string } | null;
  /**
   * D9: the server isn't as the bot's preset says, so the job waits. It goes on by itself once the two fit
   * again: nobody has to start anything.
   */
  held: { at: number; key: string; kind: TaskKind; misfit: Misfit } | null;
  /**
   * D9: a payout went out, and the server's answer wasn't one the preset knows. It's never sent again until
   * somebody says so; the rest of the job goes on. `left`: they said it stays stopped.
   */
  unsure: {
    key: string;
    at: number;
    money: number;
    to: string;
    /** The line after it: the server's answer, or what a player wrote where the server said nothing. */
    said: string;
    /** The player who wrote it. That's never an answer (D9-7). Null where the server said it. */
    from: string | null;
    left: boolean;
  } | null;
  /** D9: somebody looks at a menu through it, and its job pauses until then. */
  lookedUntil: number | null;
  /** The bar's: its next payout takes long enough to see something wait for it. */
  slowPayout: boolean;
  /** The bar's: the server says nothing after its next payout, and only a player writes something. */
  noReceipt: boolean;
  /** What the job sent and read, the newest first. */
  exchanges: readonly Exchange[];
  /** D7: what its job can't go on without in its first slot, and isn't there since a person played. */
  lacks?: string;
  /** D7: its spot is a new one, which it was given where it stood. */
  isNewSpot?: boolean;
  /** D7: a payout that's due is made in any world, not only in the one its job belongs to. */
  paysAnywhere?: boolean;
  /** Since when each task could have had its turn: the bot was on, and its job had it. */
  ready: Readonly<Record<string, number>>;
}
