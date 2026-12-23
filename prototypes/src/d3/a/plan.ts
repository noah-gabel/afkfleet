// Option A in the engine's words: the job is the main activity (and a task of its own, where it sells or
// lists), the background tasks are tasks with a level, and the quick actions are the same tasks, asked.
import type { Main, Plan, Task, TaskKind, When } from "../../shared/world/turnTypes";
import type { JobSetup } from "../own";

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
      return { kind: "stand", key: "afk", moves: setup.afk.moves };
    case "auction":
      return { kind: "stand", key: "stand", moves: false };
    case "sell":
      return setup.sell.meanwhile === "nothing"
        ? { kind: "stand", key: "stand", moves: false }
        : { kind: "click", key: "hold", button: "right", everyMs: null, holds: null };
    case "click":
      return { kind: "click", key: "click", ...setup.click };
    case "mine":
      return { kind: "mine", key: "mine", ...setup.mine };
    case "place":
      return {
        kind: "place",
        key: "place",
        block: setup.place.block ?? "Stone",
        everyS: setup.place.everyS,
      };
  }
}

/** What makes a payout go out by itself: nothing, until somebody chose it. */
function payoutTime({ by, above, every }: JobSetup["payout"]): When {
  switch (by) {
    case "above":
      return { at: "level", value: above };
    case "every":
      return { at: "every", minutes: every };
    case null:
      return ASKED;
  }
}

/** What `setup` makes a bot do. */
export function planOfJobs(setup: JobSetup): Plan {
  const { job, sell, auction, payout, eat, stars } = setup;
  const tasks: Task[] = [task("balance", ASKED)];
  if (sell.items.length > 0) {
    const when: When = job === "sell" ? { at: "every", minutes: sell.every } : ASKED;
    tasks.push(task("sell", when, { items: sell.items }));
  }
  if (job === "auction" && Object.keys(auction.prices).length > 0) {
    tasks.push(
      task(
        "auction",
        { at: "every", minutes: auction.every },
        { items: Object.keys(auction.prices), prices: auction.prices },
      ),
    );
  }
  if (payout.to !== "") {
    tasks.push(task("payout", payout.on ? payoutTime(payout) : ASKED, { to: payout.to }));
  }
  if (eat.on) {
    tasks.push(task("eat", { at: "level", value: eat.below }));
  }
  if (stars.on) {
    tasks.push(task("stars", { at: "level", value: stars.from }));
  }
  if (Object.keys(setup.heldPrices).length > 0) {
    tasks.push(task("held", ASKED, { prices: setup.heldPrices }));
  }
  return { main: mainOf(setup), tasks };
}

/** A bot that stays online, with the defaults of everything else. */
export const PLAIN_JOBS: JobSetup = {
  face: "a",
  job: "afk",
  known: ["afk"],
  spots: {},
  afk: { moves: false },
  sell: { items: [], every: 5, meanwhile: "nothing" },
  auction: { prices: {}, every: 30 },
  click: { button: "right", everyMs: null, holds: null },
  mine: { blocks: [], sparesTool: true },
  place: { block: null, everyS: 2 },
  payout: { on: false, to: "", by: null, above: 10_000_000, every: 24 * 60 },
  eat: { on: false, below: 14 },
  stars: { on: false, from: 64 },
  heldPrices: {},
};
