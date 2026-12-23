// What each of D3's options remembers about a bot. All of it is the bot's and none is thrown away: a
// job, a template or a line that was left shows its settings again when somebody comes back to it.
import type { Schedule, TimeOfDay } from "../shared/world/schedule";
import type { Post, Spot, TaskKind } from "../shared/world/turnTypes";
import type { JobId } from "../shared/world/types";

/**
 * Option A: one job, the background tasks, and the settings of all of them, those of jobs it left and of
 * tasks its job can't have included. What each group holds is what the job or task declares.
 */
export interface JobSetup {
  face: "a";
  job: JobId;
  /** The jobs that were set up once. */
  known: readonly JobId[];
  afk: Readonly<Record<string, never>>;
  sell: {
    spot: Post | null;
    items: readonly string[];
    when: "full" | "every";
    /** In minutes, as every `every`. */
    every: number;
    meanwhile: "nothing" | "right";
  };
  auction: {
    spot: Post | null;
    prices: Readonly<Record<string, number>>;
    when: "every" | "daily";
    every: number;
    at: TimeOfDay;
  };
  click: { spot: Post | null; button: "right" | "left"; how: "held" | "again"; everyMs: number };
  mine: { spot: Post | null; blocks: readonly string[]; sparesTool: boolean };
  place: { spot: Post | null; block: string | null; everyS: number };
  /** `by`: from an amount, on a schedule, or null until somebody chooses. */
  payout: {
    on: boolean;
    to: string;
    by: "above" | "schedule" | null;
    above: number;
    schedule: Schedule;
  };
  eat: { on: boolean; below: number };
  stars: { on: boolean; from: number };
}

/** What a field of a template holds. */
export type FieldValue =
  | readonly string[]
  | Readonly<Record<string, number>>
  | string
  | number
  | boolean
  | Spot
  | null;
export type Values = Readonly<Record<string, FieldValue>>;

/** Option B: one template, some for the background, some as quick actions, each with its values. */
export interface TemplateSetup {
  face: "b";
  template: string;
  background: readonly { template: string; on: boolean }[];
  quick: readonly string[];
  /** By template. */
  values: Readonly<Record<string, Values>>;
}

/** The kinds of lines option C's catalogue offers. */
export type LineKind = Extract<
  TaskKind,
  "sell" | "payout" | "eat" | "stars" | "auction" | "drop" | "vendor"
>;

/** Option C: one line of the routine beside the first. */
export interface RoutineLine {
  id: string;
  kind: LineKind;
  on: boolean;
  items: readonly string[];
  prices: Readonly<Record<string, number>>;
  to: string;
  /** By itself at a level or at an interval, only when somebody presses it, or not chosen yet. */
  by: "level" | "every" | "asked" | null;
  minutes: number;
  /** The balance, the hunger or the stars it acts at. */
  level: number;
}

/** What the first line can be. */
export type FirstLine = "stand" | "hold" | "hit" | "mine" | "place";

/** Option C: what it does all the time, and the other lines. */
export interface RoutineSetup {
  face: "c";
  first: FirstLine;
  spot: Spot | null;
  blocks: readonly string[];
  block: string | null;
  lines: readonly RoutineLine[];
  /** The lines that were removed, the last of each kind: adding one again brings it back. */
  shelf: readonly RoutineLine[];
}

export type Own = JobSetup | TemplateSetup | RoutineSetup;
