// Option A in the engine's words: the job is the main activity (and a task of its own, where it sells or
// lists), the background tasks it can run beside are tasks, and its quick actions are the same tasks,
// asked. A task that's switched on but nothing for this job rests: its schedule goes on without it.
import { dayIn, momentAt, PC_ZONE, type Schedule } from "../../shared/world/schedule";
import type { Main, Plan, Post, Task, TaskKind, When } from "../../shared/world/turnTypes";
import type { JobSetup } from "../own";
import { isWhole, jobInfo, settingOf, type TaskId } from "./declared";

const ASKED: When = { at: "asked" };

const task = (kind: TaskKind, when: When, more: Partial<Task> = {}): Task => ({
  key: kind,
  kind,
  when,
  items: [],
  prices: {},
  to: "",
  ...more,
});

function mainOf(setup: JobSetup): Main {
  switch (setup.job) {
    case "afk":
      return { kind: "stand", key: "afk", moves: false };
    case "auction":
      return { kind: "stand", key: "stand", moves: false };
    case "sell":
      return setup.sell.meanwhile === "nothing"
        ? { kind: "stand", key: "stand", moves: false }
        : { kind: "click", key: "hold", button: "right", everyMs: null, holds: null };
    case "click": {
      const { button, how, everyMs } = setup.click;
      const pace = how === "held" ? null : everyMs;
      return { kind: "click", key: "click", button, everyMs: pace, holds: null };
    }
    case "mine": {
      const { blocks, sparesTool } = setup.mine;
      return { kind: "mine", key: "mine", blocks, sparesTool };
    }
    case "place": {
      const { block, everyS } = setup.place;
      return { kind: "place", key: "place", block: block ?? "Stone", everyS };
    }
    default:
      // What a job somebody made does is played beside the engine (d10/shelf.ts).
      return { kind: "stand", key: "stand", moves: false };
  }
}

/** The background task `id` as it's set; null while it's off or doesn't know enough. */
function beside({ payout, eat, stars }: JobSetup, id: TaskId): Task | null {
  switch (id) {
    case "payout":
      if (!payout.on || payout.to === "" || payout.by === null) {
        return null;
      }
      return task(
        "payout",
        payout.by === "above"
          ? { at: "level", value: payout.above }
          : { at: "schedule", schedule: payout.schedule },
        { to: payout.to },
      );
    case "eat":
      return eat.on ? task("eat", { at: "level", value: eat.below }) : null;
    case "stars":
      return stars.on ? task("stars", { at: "level", value: stars.from }) : null;
  }
}

/** What the job itself has the bot do between its main activity, if it's set up to its end. */
function jobTask({ job, sell, auction }: JobSetup): Task | null {
  switch (job) {
    case "sell":
      return task(
        "sell",
        sell.when === "full" ? { at: "full" } : { at: "every", minutes: sell.every },
        { items: sell.items },
      );
    case "auction":
      return task(
        "auction",
        auction.when === "every"
          ? { at: "every", minutes: auction.every }
          : { at: "schedule", schedule: { ...EVERY_DAY, at: auction.at } },
        { items: Object.keys(auction.prices), prices: auction.prices },
      );
    default:
      return null;
  }
}

/** What `setup` makes a bot do. */
export function planOfJobs(setup: JobSetup): Plan {
  const { tasks: can, actions } = jobInfo(setup.job);
  const tasks: Task[] = actions.includes("balance") ? [task("balance", ASKED)] : [];
  // Nothing that sells or lists runs before it knows what.
  const own = isWhole(setup, setup.job) ? jobTask(setup) : null;
  if (own !== null) {
    tasks.push(own);
  }
  const resting: Task[] = [];
  for (const id of ["payout", "eat", "stars"] as const) {
    const one = beside(setup, id);
    if (one !== null) {
      (can.includes(id) ? tasks : resting).push(one);
    } else if (id === "payout" && can.includes(id) && setup.payout.to !== "") {
      // Switched off, it still knows who gets the money when somebody presses the button.
      tasks.push(task("payout", ASKED, { to: setup.payout.to }));
    }
  }
  const post = settingOf(setup, setup.job, "spot") as Post | null | undefined;
  return { main: mainOf(setup), tasks, resting, sums: true, ...(post == null ? {} : { post }) };
}

/** The day the prototype opens on. */
const TODAY = dayIn(momentAt(14 * 3_600), PC_ZONE);

const EVERY_DAY: Schedule = {
  days: "every",
  apart: 2,
  since: TODAY,
  chosen: [4],
  at: { hour: 18, minute: 0, zone: PC_ZONE },
};

/** A bot that stays online, with the defaults of everything else. */
export const PLAIN_JOBS: JobSetup = {
  job: "afk",
  known: ["afk"],
  afk: {},
  sell: { spot: null, items: [], when: "full", every: 5, meanwhile: "right" },
  auction: { spot: null, prices: {}, when: "every", every: 60, at: EVERY_DAY.at },
  click: { spot: null, button: "right", how: "held", everyMs: 1_500 },
  mine: { spot: null, blocks: [], sparesTool: true },
  place: { spot: null, block: null, everyS: 2 },
  payout: { on: false, to: "", by: null, above: 10_000_000, schedule: EVERY_DAY },
  eat: { on: false, below: 14 },
  stars: { on: false, from: 64 },
  made: {},
};
