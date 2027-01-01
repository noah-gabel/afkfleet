// What's remembered about a bot's job. All of it is the bot's and none is thrown away: a job that was left shows
// its settings again when somebody comes back to it.
import type { Schedule, TimeOfDay } from "../shared/world/schedule";
import type { Post } from "../shared/world/turnTypes";
import type { JobId } from "../shared/world/types";

/**
 * One job, the background tasks, and the settings of all of them, those of jobs it left and of
 * tasks its job can't have included. What each group holds is what the job or task declares.
 */
export interface JobSetup {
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
  /** D10: what was set for the jobs and background tasks that an admin made, by their ID. */
  made: Readonly<Record<string, Readonly<Record<string, unknown>>>>;
}
