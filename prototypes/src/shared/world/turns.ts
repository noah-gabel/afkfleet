// The fake engine: it gives a bot to one thing at a time, by the rules of spike S6. The main activity
// has the bot, a task that's due waits until the bot is free and pauses it for a few seconds, clicks go
// before schedules, one click on the same task waits and the next is refused, and what hangs ends with a
// reason. Everything here is pure: a bot and the clock in, the bot a moment later out.
import { amount, count, money, plural, UNITS, unitOf } from "../format";
import { countOf, FOOD, made, priceOf, SPAWNER, SPAWNER_STARS, withMore, without } from "./items";
import { FARM_WORLD, isOnSpot, putBack } from "./post";
import {
  answersIn,
  type DetailKey,
  type Details,
  type Misfit,
  misfitOf,
  misfitWords,
  paidTo,
  repliedTo,
} from "./presets";
import { cityOf, clockAt, momentAt, nextRun, PC_ZONE, scheduleWords } from "./schedule";
import type {
  BotTurns,
  Exchange,
  Main,
  Plan,
  Tally,
  Task,
  TaskKind,
  Turn,
  When,
} from "./turnTypes";
import type { Bot, EventKind } from "./types";

/** How long a turn takes, in real seconds. */
const TAKES: Record<TaskKind, number> = {
  sell: 3.5,
  payout: 3,
  eat: 2,
  stars: 3,
  auction: 3.5,
  balance: 2,
  held: 3,
  drop: 2,
  vendor: 3,
};
/** The same for a sale that comes many times a minute: over before it's worth a word. */
const BRIEF = 0.5;
/** How long one takes that the server never answers. */
const HANGS = 4;
/** How long the bar's slow payout takes: long enough to read what waits for it. */
const DRAGS = 8;
/** After how long without a sale something must be wrong, in minutes. */
const NO_SALE = 5;
const HOUR = 3_600;
/** How much of what a job sent and read is kept. */
const EXCHANGES_KEPT = 600;
/** What acts in the world: it rests while the bot isn't on its spot, or its job is broken. */
const ACTS: readonly TaskKind[] = ["sell", "auction", "held", "drop"];
/** When a new or a returned task has its first turn, on the clock, so nobody waits a whole interval. */
const FIRST = 45;
/**
 * How long a payout waits after it was set up or changed. Every change counts at once, and what's paid
 * out is gone: without this it's sent while the person is still saying who gets it and when.
 */
const SETTLES = 5 * 60;
/** How long a task that acts at a level leaves the bot alone after its turn. */
const REST = 60;
/** Why a payout was made that somebody asked for. */
export const PRESSED = "the button was pressed";
/** When a task that failed is tried again. */
const RETRY = 5 * 60;
/** A task that comes round less often than this waits its whole time first, in minutes. */
const LONG = 60;
const TOOL_WORN = 5;
/** What one second of the main activity gives: a stack a minute off a farm, and blocks. */
const HARVEST = 64 / 60;
const MINED = 1.2;
/** What falls onto a bot that only stands at a farm's end. */
const FALLS = 24 / 60;
/** What one mined block takes off a pickaxe, in percent. */
const WEAR = 0.016;

/** Something for the bot's timeline. */
export interface Happened {
  kind: EventKind;
  phrase: string;
  /** What was sold, so sales can be added up; `sums` where an hour's are one line at once. */
  sale?: { what: string; count: number; money: number; sums: boolean };
}

/** A bot while a step works on it: the step replaces its parts. */
interface Hand {
  bot: Bot;
  run: BotTurns;
  clock: number;
  /** The clock's seconds in one step. */
  step: number;
  speed: number;
  /** A day is skipped: whole turns fit into a step. */
  skips: boolean;
  /** D9: what the bot knows of its server, and how that really is; null in the other topics. */
  server: { name: string; known: Details; real: Details } | null;
  happened: Happened[];
  /** What the server says in the chat about it. */
  said: Said[];
}

/** A line of the server's; `sums` where all of its kind are one line. `from`: a player wrote it. */
export interface Said {
  text: string;
  sums: boolean;
  from?: string;
}

/** The bot after one step, with what happened to it. */
export interface Stepped {
  bot: Bot;
  happened: readonly Happened[];
  said: readonly Said[];
}

/** `bot` one step of `step` seconds later. */
export function stepTurns(
  bot: Bot,
  at: Pick<Hand, "clock" | "step" | "speed" | "skips" | "server">,
): Stepped {
  if (bot.turns === null) {
    return { bot, happened: [], said: [] };
  }
  const { clock, skips } = at;
  const hand: Hand = { ...at, bot, run: bot.turns, happened: [], said: [] };
  if (bot.state !== "online") {
    // A turn is cut when the bot goes, and what it was for is due again once it's back.
    if (hand.run.turn !== null || hand.run.waiting.length > 0 || hand.run.goesOnAt !== null) {
      hand.run = { ...hand.run, turn: null, waiting: [], goesOnAt: null };
    }
    return { bot: { ...bot, turns: hand.run }, happened: [], said: [] };
  }
  if (bot.since === clock) {
    // It has just joined: everything comes soon, and nothing at once. A broken job begins again.
    hand.run = {
      ...hand.run,
      due: firstDue(hand.run.plan, clock, hand.run.due),
      sellsSince: clock,
      needs: null,
      fault: null,
    };
  }
  keepToSpot(hand);
  letGo(hand);
  watchSales(hand);
  sellListings(hand);
  const { turn } = hand.run;
  if (turn !== null) {
    if (clock >= turn.doneAt) {
      endTurn(hand, turn);
    } else {
      goOn(hand, turn);
    }
  }
  queueDue(hand);
  beginNext(hand);
  while (skips && hand.run.turn !== null) {
    endTurn(hand, hand.run.turn);
    beginNext(hand);
  }
  if (hand.run.turn === null && !rests(hand.run) && !isLookedThrough(hand)) {
    doMain(hand);
  }
  return {
    bot: { ...hand.bot, turns: hand.run },
    happened: hand.happened,
    said: hand.said,
  };
}

/** What the bot knows of its server: in the middle of a turn that's what it began with. */
const knownBy = ({ run, server }: Hand): Details | null =>
  server === null ? null : (run.turn?.knows ?? server.known);

/** The name of a command as the bot knows it, or as every server but D9's has it. */
const commandOf = (hand: Hand, key: DetailKey, usual: string): string =>
  knownBy(hand)?.[key] || usual;

/** Off its spot the job rests, with what acts in the world; in another world nothing can be sent. */
function keepToSpot(hand: Hand) {
  const { clock, speed } = hand;
  if (hand.run.away?.backAt != null && clock >= hand.run.away.backAt) {
    hand.run = putBack(hand.run);
    hand.said.push({ text: "The server is back. Welcome!", sums: false });
  }
  const { run } = hand;
  if (!isOnSpot(run)) {
    if (run.offAt === null) {
      hand.happened.push({ kind: "bot", phrase: "paused its job: it isn't on its spot" });
    }
    if (run.offAt === null || run.goesOnAt !== null) {
      const cut = run.turn !== null && ACTS.includes(run.turn.kind);
      hand.run = {
        ...run,
        offAt: run.offAt ?? clock,
        goesOnAt: null,
        turn: cut ? null : run.turn,
        waiting: run.waiting.filter((one) => !ACTS.includes(kindOf(run.plan, one.key))),
      };
    }
  } else if (run.offAt !== null && run.goesOnAt === null) {
    hand.run = { ...run, goesOnAt: clock + (run.plan.post?.waitS ?? 0) * speed };
  } else if (run.goesOnAt !== null && clock >= run.goesOnAt) {
    hand.run = { ...run, offAt: null, goesOnAt: null };
    hand.happened.push({ kind: "bot", phrase: "went on with its job, back on its spot" });
  }
}

/** A job that waited since the server wasn't as its preset said goes on by itself once the two fit. */
function letGo(hand: Hand) {
  const { held, due, lookedUntil } = hand.run;
  if (lookedUntil !== null && hand.clock >= lookedUntil) {
    hand.run = { ...hand.run, lookedUntil: null };
  }
  if (held === null) {
    return;
  }
  const misfit =
    hand.server === null ? null : misfitOf(held.kind, hand.server.known, hand.server.real);
  if (misfit !== null) {
    // It may be another one by now: what's said is always what's so.
    hand.run = { ...hand.run, held: { ...held, misfit } };
    return;
  }
  hand.run = {
    ...hand.run,
    held: null,
    sellsSince: hand.clock,
    due: { ...due, [held.key]: hand.clock },
  };
  hand.happened.push({
    kind: "bot",
    phrase: "goes on with its job: its preset fits the server again",
  });
}

/** Whether somebody looks at a menu through the bot right now: nothing else may use it meanwhile. */
const isLookedThrough = ({ run, clock }: Hand): boolean =>
  run.lookedUntil !== null && clock < run.lookedUntil;

/** `run` with one more line of what it sent and read, at `clock`. */
export function withExchange(
  run: BotTurns,
  clock: number,
  one: Omit<Exchange, "id" | "at">,
): BotTurns {
  const id = (run.exchanges[0]?.id ?? 0) + 1;
  return {
    ...run,
    exchanges: [{ ...one, id, at: clock }, ...run.exchanges.slice(0, EXCHANGES_KEPT)],
  };
}

const kindOf = (plan: Plan, key: string): TaskKind =>
  plan.tasks.find((one) => one.key === key)?.kind ?? "balance";

/** Whether the job rests, or `kind` with it: off its spot, broken, or held by its server. */
export function rests(run: BotTurns, kind?: TaskKind): boolean {
  if (kind === undefined || ACTS.includes(kind)) {
    return run.offAt !== null || run.fault !== null || run.held !== null || run.lacks !== undefined;
  }
  // Food is in its bag wherever it is; a command works only in the world it belongs to.
  const { post } = run.plan;
  return (
    run.offAt !== null &&
    kind !== "eat" &&
    !(kind === "payout" && run.paysAnywhere === true) &&
    post !== undefined &&
    run.world !== post.world
  );
}

/** A sale by itself, many times a minute or every few minutes; null if the bot has none. */
export function sellsByItself(plan: Plan): Task | null {
  return plan.tasks.find((one) => one.kind === "sell" && one.when.at !== "asked") ?? null;
}

/** Whether `bot` has no free slot left. */
export const isFull = (bot: Pick<Bot, "slots">): boolean =>
  bot.slots.every((slot) => slot !== null);

/** How long without a sale is too long for `when`, in minutes. */
export const tooLong = (when: When) => NO_SALE + (when.at === "every" ? when.minutes : 0);

/** No sale for minutes though it should have sold: that's for the bot's person, and nothing else is. */
function watchSales(hand: Hand) {
  const task = sellsByItself(hand.run.plan);
  const { run, clock } = hand;
  if (task === null || !hand.run.plan.sums) {
    return;
  }
  if (rests(run, "sell")) {
    hand.run = { ...run, sellsSince: clock };
    return;
  }
  const minutes = tooLong(task.when);
  if (run.needs !== null || clock - (run.sellsSince ?? clock) < minutes * 60) {
    return;
  }
  const has = task.items.some((name) => countOf(hand.bot.slots, name) > 0);
  const why = !isFull(hand.bot)
    ? "nothing new comes into its inventory. Check what it stands in front of."
    : has
      ? "its inventory is full, but the server took nothing. Its chat may say why."
      : "its inventory is full, and there's nothing in it that it sells.";
  hand.run = {
    ...run,
    needs: { key: task.key, text: `No sale for ${minutes} minutes: ${why}`, at: clock },
  };
  hand.happened.push({ kind: "bot", phrase: `hasn't sold anything for ${minutes} minutes` });
}

/** Writes down that the job sent or read something. */
function exchanged(hand: Hand, one: Omit<Exchange, "id" | "at">) {
  hand.run = withExchange(hand.run, hand.clock, one);
}
const sent = (hand: Hand, command: string, detail: string | null = null) =>
  exchanged(hand, { sent: true, kind: command, text: command, detail });
const read = (hand: Hand, kind: string, text: string, detail: string | null = null) =>
  exchanged(hand, { sent: false, kind, text, detail });

/** Every task that's switched on, whether the job has room for it or not. */
const allOf = (plan: Plan) => [...plan.tasks, ...(plan.resting ?? [])];

/** `run` with another plan at `clock`: what's new comes soon, what went is forgotten. */
export function withPlan(run: BotTurns, plan: Plan, clock: number): BotTurns {
  const due: Record<string, number> = {};
  const ready: Record<string, number> = {};
  const settling = new Set<string>();
  const selling = sellsByItself(plan);
  const sold = sellsByItself(run.plan);
  for (const task of plan.resting ?? []) {
    // It goes on by the clock: what comes due meanwhile has its turn once its job is back.
    const was = run.due[task.key];
    const isKnown = same(find(run.plan, task.key), task) && was !== undefined;
    due[task.key] = isKnown ? was : nextDue(task, clock);
  }
  for (const task of plan.tasks) {
    const before = find(run.plan, task.key);
    const was = run.due[task.key];
    const could = run.plan.tasks.some((one) => one.key === task.key);
    ready[task.key] = could ? (run.ready[task.key] ?? 0) : clock;
    if (task.when.at === "asked") {
      continue;
    }
    if (task.when.at === "schedule") {
      due[task.key] = same(before, task) && was !== undefined ? was : nextDue(task, clock);
    } else if (task.kind === "payout" && !same(before, task)) {
      settling.add(task.key);
      due[task.key] = settled(task, before, was ?? clock, clock);
    } else if (was === undefined || before === undefined || before.when.at !== task.when.at) {
      due[task.key] = clock + firstWait(task);
    } else if (task.when.at !== "every" || before.when.at !== "every") {
      due[task.key] = was;
    } else {
      // Another time for a long one counts from now: "every 2 days" never comes tomorrow.
      const changed = task.when.minutes !== before.when.minutes && task.when.minutes > LONG;
      const next = clock + task.when.minutes * 60;
      due[task.key] = changed ? next : Math.min(was, next);
    }
  }
  const has = (key: string) => plan.tasks.some((task) => task.key === key);
  const isNewJob = JSON.stringify(plan.main) !== JSON.stringify(run.plan.main);
  return {
    ...run,
    plan,
    due,
    ready,
    // What was wrong with a sale may be right now, and gets its time again.
    needs: same(sold ?? undefined, selling) ? run.needs : null,
    sellsSince: same(sold ?? undefined, selling) ? run.sellsSince : clock,
    fault: isNewJob ? null : run.fault,
    held: run.held !== null && has(run.held.key) ? run.held : null,
    // Only being away from the new job's spot keeps it waiting.
    ...(plan.post === undefined ? { offAt: null, goesOnAt: null } : {}),
    turn: run.turn !== null && has(run.turn.key) ? run.turn : null,
    waiting: run.waiting.filter((one) => has(one.key) && (one.clicked || !settling.has(one.key))),
    nothing: {},
  };
}

/** `run` with a click on `key`: it takes its turn at the next step, or waits. The next is refused. */
export function askedNow(run: BotTurns, key: string): BotTurns {
  if (run.unsure?.key === key || run.waiting.some((one) => one.key === key && one.clicked)) {
    return run;
  }
  const clicks = run.waiting.filter((one) => one.clicked);
  const others = run.waiting.filter((one) => !one.clicked && one.key !== key);
  return { ...run, waiting: [...clicks, { key, clicked: true }, ...others] };
}

const find = (plan: Plan, key: string) => allOf(plan).find((one) => one.key === key);

/** How long `task` waits for its first turn: a short while, or its whole time where that's long. */
function firstWait(task: Task): number {
  if (task.when.at === "full") {
    return 0;
  }
  return task.when.at === "every" && task.when.minutes > LONG ? task.when.minutes * 60 : FIRST;
}

/** When a payout comes that was set up or changed at `clock`. Its own time goes on if that stayed. */
function settled(task: Task, before: Task | undefined, was: number, clock: number): number {
  const soon = clock + SETTLES;
  if (task.when.at !== "every") {
    return soon;
  }
  return before?.when.at === "every" && before.when.minutes === task.when.minutes
    ? Math.max(was, soon)
    : clock + task.when.minutes * 60;
}

/** Whether `one` and `other` say the same; both are plain values. */
const same = (one: Task | undefined, other: Task | null) =>
  JSON.stringify(one ?? null) === JSON.stringify(other);

/** When each task comes first. One with a long time keeps what it has waited, whatever came between. */
function firstDue(
  plan: Plan,
  clock: number,
  was: Readonly<Record<string, number>> = {},
): Record<string, number> {
  return Object.fromEntries(
    allOf(plan)
      .filter((task) => task.when.at !== "asked")
      .map((task, at) => {
        const wait = firstWait(task);
        if (task.when.at === "schedule") {
          // Also one that's over: what came due while the bot was off has its turn now, once.
          return [task.key, was[task.key] ?? nextDue(task, clock)];
        }
        if (task.when.at === "full") {
          return [task.key, clock];
        }
        return [
          task.key,
          wait === FIRST
            ? clock + FIRST + at * 30
            : Math.max(clock + FIRST, was[task.key] ?? clock + wait),
        ];
      }),
  );
}

/** Whether `task`'s time has come. */
function isDue(hand: Hand, task: Task): boolean {
  const at = hand.run.due[task.key];
  if (
    at === undefined ||
    hand.clock < at ||
    rests(hand.run, task.kind) ||
    hand.run.unsure?.key === task.key
  ) {
    return false;
  }
  if (task.kind === "sell" && hand.run.noSales) {
    return false;
  }
  switch (task.when.at) {
    case "level":
      return reached(hand.bot, task);
    case "full":
      return isFull(hand.bot);
    default:
      return true;
  }
}

/** Whether `bot` has what a task waits for that acts at a level. */
function reached(bot: Bot, task: Task): boolean {
  if (task.when.at !== "level") {
    return false;
  }
  const { value } = task.when;
  switch (task.kind) {
    case "payout":
      return bot.balance > value;
    case "eat":
      return bot.hunger < value;
    case "stars":
      return bot.stars >= value;
    default:
      return false;
  }
}

/** Why `task` would do nothing now; null if it has something to do. */
function idleReason(bot: Bot, task: Task): string | null {
  const has = (names: readonly string[]) => names.some((name) => countOf(bot.slots, name) > 0);
  switch (task.kind) {
    case "sell":
    case "auction":
    case "drop":
      return has(task.items)
        ? null
        : `none of its items to ${task.kind === "drop" ? "drop" : "sell"}`;
    case "eat":
      return has(FOOD) ? null : "no food in its inventory";
    case "payout":
      return bot.balance > 0 ? null : "nothing to pay out";
    case "stars":
      return bot.stars >= SPAWNER_STARS ? null : `fewer than ${SPAWNER_STARS} stars`;
    case "held":
      return bot.slots[bot.held] == null ? "nothing in its hand" : null;
    case "balance":
    case "vendor":
      return null;
  }
}

/** What's due joins the line, unless there's nothing for it to do. */
function queueDue(hand: Hand) {
  for (const task of hand.run.plan.tasks) {
    const { run } = hand;
    if (
      !isDue(hand, task) ||
      run.turn?.key === task.key ||
      run.waiting.some((one) => one.key === task.key)
    ) {
      continue;
    }
    const nothing = idleReason(hand.bot, task);
    if (nothing === null) {
      hand.run = { ...run, waiting: [...run.waiting, { key: task.key, clicked: false }] };
    } else {
      hand.run = {
        ...run,
        due: { ...run.due, [task.key]: nextDue(task, hand.clock) },
        nothing: { ...run.nothing, [task.key]: nothing },
      };
    }
  }
}

/** When `task`'s next turn may come after one at `clock`. */
export function nextDue({ when }: Pick<Task, "when">, clock: number): number {
  switch (when.at) {
    case "every":
      return clock + when.minutes * 60;
    case "schedule":
      return clockAt(nextRun(when.schedule, momentAt(clock)));
    case "full":
      return clock;
    default:
      return clock + REST;
  }
}

/** What makes `task` pay out now, so nobody takes one reason for another; null for any other task. */
function causeOf({ run, bot }: Hand, task: Task, clicked: boolean): string | null {
  const { when } = task;
  if (task.kind !== "payout") {
    return null;
  }
  if (clicked || when.at === "asked") {
    return PRESSED;
  }
  if (when.at === "level") {
    return `it had more than ${amount(when.value)}`;
  }
  if (when.at === "full") {
    return "its inventory was full";
  }
  if (when.at === "schedule") {
    const due = run.due[task.key] ?? 0;
    if (due < bot.since) {
      return "it was due while the bot was off";
    }
    if (due < (run.ready[task.key] ?? 0)) {
      return "it was due while the bot had another job";
    }
    const { zone } = when.schedule.at;
    const where = zone === PC_ZONE ? "" : ` (${cityOf(zone)})`;
    return `its schedule is ${scheduleWords(when.schedule)}${where}`;
  }
  const unit = unitOf(when.minutes);
  const many = when.minutes / UNITS[unit];
  return `${plural(many, unit.slice(0, -1))} ${many === 1 ? "was" : "were"} over`;
}

/** The first in the line gets the bot, once it's free. */
function beginNext(hand: Hand) {
  const { run } = hand;
  // What can't go on now lets the others past: a payout waits for its world, food doesn't.
  const next = run.waiting.find((one) => !rests(run, kindOf(run.plan, one.key)));
  if (run.turn !== null || next === undefined || isLookedThrough(hand)) {
    return;
  }
  const rest = run.waiting.filter((one) => one !== next);
  const task = hand.run.plan.tasks.find((one) => one.key === next.key);
  if (task === undefined) {
    hand.run = { ...hand.run, waiting: rest };
    return;
  }
  const hangs = task.kind === "payout" && hand.run.willHang;
  const quiet = task.when.at === "full" && !next.clicked;
  const drags = task.kind === "payout" && hand.run.slowPayout;
  const takes = hangs ? HANGS : drags ? DRAGS : quiet ? BRIEF : TAKES[task.kind];
  hand.run = {
    ...hand.run,
    waiting: rest,
    slowPayout: drags ? false : hand.run.slowPayout,
    turn: {
      key: task.key,
      kind: task.kind,
      why: causeOf(hand, task, next.clicked),
      startedAt: hand.clock,
      doneAt: hand.clock + takes * hand.speed,
      hangs,
      quiet,
      clicked: next.clicked,
      misfit:
        hand.server === null
          ? undefined
          : (misfitOf(task.kind, hand.server.known, hand.server.real) ?? undefined),
      knows: hand.server?.known,
      count: 0,
      money: 0,
    },
  };
  if (task.kind === "payout") {
    sent(hand, commandOf(hand, "balance", "/balance"));
  }
}

/** The balance changes by `amount`, which the page shows beside it for a moment. */
function pay(hand: Hand, amount: number) {
  const { moved } = hand.run;
  const same = moved !== null && moved.amount > 0 === amount > 0 && hand.clock - moved.at < REST;
  hand.bot = {
    ...hand.bot,
    balance: hand.bot.balance + amount,
    askedAt: hand.run.turn?.clicked === true ? hand.clock : hand.bot.askedAt,
  };
  hand.run = {
    ...hand.run,
    moved: { amount: amount + (same ? moved.amount : 0), at: hand.clock },
  };
}

/** A step in the middle of a turn: a sale takes its slots one after the other. */
function goOn(hand: Hand, turn: Turn) {
  const task = hand.run.plan.tasks.find((one) => one.key === turn.key);
  if (turn.kind !== "sell" || task === undefined || hand.clock <= turn.startedAt + hand.step) {
    return;
  }
  // Nothing is pressed in a menu it doesn't know. Its answer it only knows afterwards.
  if (turn.misfit !== undefined && turn.misfit.key !== "reply") {
    return;
  }
  const full = hand.bot.slots.filter((slot) => slot !== null && task.items.includes(slot.name));
  const steps = Math.max(1, Math.round((turn.doneAt - hand.clock) / hand.step));
  sellSlots(hand, turn, task, Math.ceil(full.length / steps));
}

/** Sells `many` of the slots `task` may sell. */
function sellSlots(hand: Hand, turn: Turn, task: Task, many: number) {
  let left = many;
  let sold = 0;
  let earned = 0;
  const slots = hand.bot.slots.map((slot) => {
    if (slot === null || left <= 0 || !task.items.includes(slot.name)) {
      return slot;
    }
    left -= 1;
    sold += slot.count;
    earned += slot.count * priceOf(slot.name);
    return null;
  });
  if (sold > 0) {
    hand.bot = { ...hand.bot, slots };
    pay(hand, earned);
    tallied(hand, task.key, { count: sold, money: earned, times: 0 });
    // What one turn sells is one sale, however many slots it takes one after the other.
    const before = hand.run.sales.filter((one) => one.at < turn.startedAt);
    const begun = hand.run.sales.find((one) => one.at >= turn.startedAt);
    hand.run = {
      ...hand.run,
      sales: [
        ...before.filter((one) => hand.clock - one.at <= HOUR),
        {
          at: hand.clock,
          count: sold + (begun?.count ?? 0),
          money: earned + (begun?.money ?? 0),
        },
      ],
      soldAt: hand.clock,
      sellsSince: hand.clock,
      needs: null,
      // Somebody sold by hand, and the server took it: whatever it was is over.
      noSales: false,
      turn: { ...turn, count: turn.count + sold, money: turn.money + earned },
    };
  }
}

const NONE: Tally = { count: 0, money: 0, times: 0 };

/** Adds to what was done today under `key`. */
function tallied(hand: Hand, key: string, more: Tally) {
  const was = hand.run.tally[key] ?? NONE;
  hand.run = {
    ...hand.run,
    tally: {
      ...hand.run.tally,
      [key]: {
        count: was.count + more.count,
        money: was.money + more.money,
        times: was.times + more.times,
      },
    },
  };
}

/** A turn's end: what it brought, what it says, and when it comes again. */
function endTurn(hand: Hand, turn: Turn) {
  const task = hand.run.plan.tasks.find((one) => one.key === turn.key);
  if (task === undefined) {
    hand.run = { ...hand.run, turn: null };
    return;
  }
  if (turn.hangs) {
    // Tried again even if it was a click on a task without a schedule: that's what the message says.
    const { [task.key]: _was, ...rest } = hand.run.outcome;
    hand.run = {
      ...hand.run,
      turn: null,
      willHang: false,
      outcome: rest,
      due: { ...hand.run.due, [task.key]: hand.clock + RETRY },
      problem: {
        ...hand.run.problem,
        [task.key]: "The server didn't answer /balance in time. Tried again in 5 minutes.",
      },
    };
    hand.happened.push({ kind: "payout", phrase: "couldn't pay out: the server didn't answer" });
    read(hand, "silence", "No answer in time");
    return;
  }
  if (turn.misfit !== undefined) {
    didNotFit(hand, turn, task, turn.misfit);
    return;
  }
  const { text, good } = effect(hand, turn, task);
  const { [task.key]: _solved, ...problem } = hand.run.problem;
  const { [task.key]: _busy, ...nothing } = hand.run.nothing;
  const { [task.key]: _over, ...due } = hand.run.due;
  hand.run = {
    ...hand.run,
    turn: null,
    problem,
    nothing,
    // One of many a minute isn't news: the button that asks for one more stays as it is.
    outcome:
      turn.quiet === true
        ? hand.run.outcome
        : {
            ...hand.run.outcome,
            [task.key]: { text, at: hand.clock, good, clicked: turn.clicked },
          },
    due: task.when.at === "asked" ? due : { ...due, [task.key]: nextDue(task, hand.clock) },
  };
}

/**
 * A turn that found something else than the bot's preset says. What the job itself does waits until the two
 * fit; what runs beside is tried again later, as when the server doesn't answer.
 */
function didNotFit(hand: Hand, turn: Turn, task: Task, misfit: Misfit) {
  const waits = ACTS.includes(task.kind);
  if (misfit.key === "reply") {
    // It has sold, and doesn't recognize the answer.
    effect(hand, turn, task);
  } else if (misfit.knows !== "") {
    const opens = misfit.key === "title" || misfit.key === "button";
    sent(hand, opens ? commandOf(hand, "sell", "/sell") : misfit.knows);
    read(hand, "misfit", "Something its preset doesn't know");
  }
  const words = misfitWords(misfit, hand.server?.name ?? "The server");
  const { [task.key]: _over, ...outcome } = hand.run.outcome;
  hand.run = {
    ...hand.run,
    turn: null,
    outcome,
    due: { ...hand.run.due, [task.key]: hand.clock + RETRY },
    ...(waits
      ? { waiting: [], held: { at: hand.clock, key: task.key, kind: task.kind, misfit } }
      : {
          problem: { ...hand.run.problem, [task.key]: `${words} Tried again in 5 minutes.` },
        }),
  };
  if (waits) {
    hand.happened.push({ kind: "bot", phrase: `waits with its job: ${words.replace(/\.$/, "")}` });
  }
}

/** What stands in the chat after a payout the server says nothing to: a player's line is no answer. */
const PLAYERS_LINE = { from: "NightOwl", text: "payment complete" };

/** What `task` does to the bot at its turn's end, and what it says then. */
function effect(hand: Hand, turn: Turn, task: Task): { text: string; good: boolean } {
  const nothing = turn.count === 0 ? idleReason(hand.bot, task) : null;
  if (nothing !== null) {
    return { text: `Nothing done: ${nothing}`, good: false };
  }
  switch (task.kind) {
    case "sell": {
      sellSlots(hand, turn, task, Number.POSITIVE_INFINITY);
      const done = hand.run.turn ?? turn;
      const what = task.items.length === 1 ? (task.items[0]?.toLowerCase() ?? "") : "items";
      const sums = hand.run.plan.sums === true;
      const text = repliedTo(hand.server?.real.reply || "You sold {count} {item} for {amount}", {
        count: done.count,
        what,
        money: done.money,
      });
      tallied(hand, task.key, { ...NONE, times: 1 });
      hand.happened.push({
        kind: "sale",
        phrase: `sold ${count(done.count)} ${what} for ${money(done.money)}`,
        sale: { what, count: done.count, money: done.money, sums },
      });
      hand.said.push({ text, sums });
      sent(hand, commandOf(hand, "sell", "/sell"));
      read(hand, "sold", text);
      return { text: `Sold ${count(done.count)} for ${money(done.money)}`, good: true };
    }
    case "payout": {
      const all = hand.bot.balance;
      const why = turn.why ?? PRESSED;
      pay(hand, -all);
      hand.run = {
        ...hand.run,
        paid: { ...hand.run.paid, [task.key]: { money: all, at: hand.clock, why } },
      };
      tallied(hand, task.key, { count: 1, money: all, times: 1 });
      hand.happened.push({
        kind: "payout",
        phrase: `paid out ${money(all)} to ${task.to}: ${why}`,
      });
      const answer = paidTo(hand.server?.real.paid || "You paid {player} {amount}", task.to, all);
      const isAnswered = !hand.run.noReceipt;
      const knowsAnswer = answersIn(knownBy(hand)?.paid ?? "").includes(
        hand.server?.real.paid ?? "",
      );
      hand.said.push(isAnswered ? { text: answer, sums: false } : { ...PLAYERS_LINE, sums: false });
      read(hand, "balance", "It read its balance", `Balance: ${money(all)}`);
      sent(
        hand,
        commandOf(hand, "pay", "/pay"),
        `${commandOf(hand, "pay", "/pay")} ${task.to} ${all}`,
      );
      if (hand.server !== null && (!isAnswered || !knowsAnswer)) {
        // The money is gone, and nobody can say whether it arrived. It's never sent again by itself.
        if (isAnswered) {
          read(hand, "unsure", "An answer to a payout its preset doesn't know", answer);
        } else {
          read(hand, "no-receipt", "No answer from the server to the payout");
        }
        hand.run = {
          ...hand.run,
          noReceipt: false,
          unsure: {
            key: task.key,
            at: hand.clock,
            money: all,
            to: task.to,
            said: isAnswered ? answer : PLAYERS_LINE.text,
            from: isAnswered ? null : PLAYERS_LINE.from,
            left: false,
          },
        };
        hand.happened.push({
          kind: "payout",
          phrase: isAnswered
            ? "stopped its payouts: the server's answer to the last one wasn't one its preset knows"
            : "stopped its payouts: no answer from the server to the last one was found",
        });
        return { text: isAnswered ? "The answer wasn't known" : "No answer found", good: false };
      }
      read(hand, "paid", "The server confirmed the payout", answer);
      return { text: `Paid out ${money(all)}`, good: true };
    }
    case "eat": {
      const food = FOOD.find((name) => countOf(hand.bot.slots, name) > 0) ?? "";
      const many = Math.min(
        countOf(hand.bot.slots, food),
        Math.max(1, Math.ceil((19 - hand.bot.hunger) / 5)),
      );
      hand.bot = {
        ...hand.bot,
        slots: without(hand.bot.slots, food, many),
        hunger: Math.min(20, hand.bot.hunger + many * 5),
      };
      tallied(hand, task.key, { count: many, money: 0, times: 1 });
      hand.happened.push({ kind: "bot", phrase: `ate ${many} ${food.toLowerCase()}` });
      return { text: `Ate ${many} ${food.toLowerCase()}`, good: true };
    }
    case "stars": {
      const many = Math.floor(hand.bot.stars / SPAWNER_STARS);
      hand.bot = {
        ...hand.bot,
        stars: hand.bot.stars - many * SPAWNER_STARS,
        slots: withMore(hand.bot.slots, SPAWNER, many).slots,
      };
      tallied(hand, task.key, { count: many, money: 0, times: 1 });
      const what = `${count(many)} ${many === 1 ? "spawner" : "spawners"}`;
      sent(hand, commandOf(hand, "stars", "/stars"));
      read(hand, "spawners", `You got ${what} for ${count(many * SPAWNER_STARS)} stars`);
      hand.happened.push({
        kind: "sale",
        phrase: `turned ${count(many * SPAWNER_STARS)} stars into ${what}`,
      });
      return { text: `Got ${what}`, good: true };
    }
    case "auction": {
      const listed = task.items.flatMap((name) => {
        const many = Math.min(64, countOf(hand.bot.slots, name));
        return many === 0 ? [] : [{ name, many, price: listingPrice(task, name, many) }];
      });
      for (const one of listed) {
        list(hand, one.name, one.many, one.price);
        sent(hand, commandOf(hand, "auction", "/ah"));
        read(hand, "listed", `${one.many} ${one.name.toLowerCase()} are up for auction`);
      }
      tallied(hand, task.key, { count: listed.length, money: 0, times: 1 });
      const what = `${listed.length} ${listed.length === 1 ? "listing" : "listings"}`;
      hand.happened.push({ kind: "sale", phrase: `put ${what} up for auction` });
      return { text: `Listed ${listed.length} of ${task.items.length}`, good: true };
    }
    case "held": {
      const held = hand.bot.slots[hand.bot.held];
      if (held == null) {
        return { text: "Nothing in its hand", good: false };
      }
      const price = listingPrice(task, held.name, held.count);
      list(hand, held.name, held.count, price, hand.bot.held);
      const what = `${held.count} ${held.name.toLowerCase()}`;
      hand.happened.push({
        kind: "sale",
        phrase: `put ${what} up for auction for ${money(price)}`,
      });
      return { text: `Listed ${what}`, good: true };
    }
    case "balance":
      sent(hand, commandOf(hand, "balance", "/balance"));
      read(hand, "balance", "It read its balance", `Balance: ${money(hand.bot.balance)}`);
      return { text: money(hand.bot.balance), good: true };
    case "drop": {
      const many = task.items.reduce((sum, name) => sum + countOf(hand.bot.slots, name), 0);
      hand.bot = {
        ...hand.bot,
        slots: hand.bot.slots.map((slot) =>
          slot !== null && task.items.includes(slot.name) ? null : slot,
        ),
      };
      tallied(hand, task.key, { count: many, money: 0, times: 1 });
      hand.happened.push({ kind: "bot", phrase: `dropped ${count(many)} items` });
      return { text: `Dropped ${count(many)}`, good: true };
    }
    case "vendor":
      hand.bot = { ...hand.bot, stars: hand.bot.stars + 12 };
      tallied(hand, task.key, { count: 12, money: 0, times: 1 });
      hand.happened.push({ kind: "sale", phrase: "collected 12 stars" });
      return { text: "Collected 12 stars", good: true };
  }
}

/** What `many` of `name` cost at auction together: the price that was set, or the shop's. */
function listingPrice(task: Task, name: string, many: number): number {
  return task.prices[name] ?? task.prices["*"] ?? priceOf(name) * many;
}

/** Puts `many` of `name` up for auction, out of slot `from` if it's given. */
function list(hand: Hand, name: string, many: number, price: number, from?: number) {
  const slots =
    from === undefined
      ? without(hand.bot.slots, name, many)
      : hand.bot.slots.map((slot, at) => (at === from ? null : slot));
  hand.bot = { ...hand.bot, slots };
  hand.run = {
    ...hand.run,
    listings: [
      ...hand.run.listings,
      {
        item: name,
        count: many,
        price,
        // One after the other, so the counters move while somebody watches.
        sellsAt: hand.clock + 6 * 60 + hand.run.listings.length * 4 * 60,
      },
    ],
  };
}

/** What somebody bought at auction by now. */
function sellListings(hand: Hand) {
  for (const sold of hand.run.listings.filter((one) => one.sellsAt <= hand.clock)) {
    pay(hand, sold.price);
    const task = hand.run.plan.tasks.find((one) => one.kind === "auction");
    if (task !== undefined) {
      tallied(hand, task.key, { count: 0, money: sold.price, times: 0 });
    }
    hand.happened.push({
      kind: "sale",
      phrase: `sold ${sold.count} ${sold.item.toLowerCase()} at auction for ${money(sold.price)}`,
    });
  }
  if (hand.run.listings.some((one) => one.sellsAt <= hand.clock)) {
    hand.run = {
      ...hand.run,
      listings: hand.run.listings.filter((one) => one.sellsAt > hand.clock),
    };
  }
}

/** The whole ones of what the main activity does at `pace` a second; the rest is for the next step. */
function whole(hand: Hand, pace: number): number {
  const made = hand.bot.part + pace * hand.step;
  const many = Math.floor(made);
  hand.bot = { ...hand.bot, part: made - many };
  return many;
}

/** What the farm gives: `usual`, or what the bot is to sell, one kind after the other. */
function crop({ run, clock }: Hand, usual: string | null): string | null {
  const items = run.plan.sums === true ? (sellsByItself(run.plan)?.items ?? []) : [];
  return usual === null ? null : (items[Math.floor(clock / 60) % items.length] ?? usual);
}

/** One step of the main activity. */
function doMain(hand: Hand) {
  const { main } = hand.run.plan;
  switch (main.kind) {
    case "stand": {
      const falls = crop(hand, hand.run.front.falls);
      if (falls !== null) {
        const pace = sellsByItself(hand.run.plan) === null ? undefined : hand.run.front.pace;
        const { slots } = withMore(hand.bot.slots, falls, whole(hand, pace ?? FALLS));
        hand.bot = { ...hand.bot, slots };
      }
      return;
    }
    case "click": {
      takeInHand(hand, main.holds);
      const use = crop(hand, hand.run.front.use);
      if (main.button === "right" && use !== null) {
        // What it holds down doesn't matter to a berry bush: it gives what has grown.
        const sells = sellsByItself(hand.run.plan) !== null;
        const many = whole(hand, (sells ? hand.run.front.pace : undefined) ?? HARVEST);
        const { slots, over } = withMore(hand.bot.slots, use, many);
        hand.bot = { ...hand.bot, slots };
        const times = main.everyMs === null ? 0 : Math.round((hand.step * 1000) / main.everyMs);
        tallied(hand, main.key, { count: many - over, money: 0, times });
      } else if (main.everyMs !== null) {
        tallied(hand, main.key, { count: 0, money: 0, times: whole(hand, 1000 / main.everyMs) });
      }
      return;
    }
    case "mine": {
      if (mainProblem(hand.bot, main, hand.run) !== null) {
        return;
      }
      const many = whole(hand, MINED);
      const { slots } = withMore(hand.bot.slots, hand.run.front.block, many);
      hand.run = { ...hand.run, tool: Math.max(0, hand.run.tool - many * WEAR) };
      hand.bot = { ...hand.bot, slots: worn(slots, hand.run.tool) };
      tallied(hand, main.key, { count: many, money: 0, times: 0 });
      return;
    }
    case "place": {
      const many = Math.min(whole(hand, 1 / main.everyS), countOf(hand.bot.slots, main.block));
      hand.bot = { ...hand.bot, slots: without(hand.bot.slots, main.block, many) };
      tallied(hand, main.key, { count: many, money: 0, times: 0 });
      return;
    }
  }
}

/** What a bot no longer does once its job broke: `Selling`, `Mining`. */
export function jobDoing({ main, tasks }: Plan): string {
  if (tasks.some((one) => one.kind === "sell")) {
    return "Selling";
  }
  if (tasks.some((one) => one.kind === "auction")) {
    return "Listing at auction";
  }
  switch (main.kind) {
    case "stand":
      return "The job";
    case "click":
      return "Clicking";
    case "mine":
      return "Mining";
    case "place":
      return "Placing";
  }
}

/** Why the main activity stands still, in plain words; null while it goes on. */
export function mainProblem(bot: Bot, main: Main, turns = bot.turns): string | null {
  if (turns === null) {
    return null;
  }
  switch (main.kind) {
    case "stand":
    case "click":
      return null;
    case "mine":
      if (main.sparesTool && turns.tool <= TOOL_WORN) {
        return "Its pickaxe is nearly used up. Give it a new one, and it goes on.";
      }
      return main.blocks.length > 0 && !main.blocks.includes(turns.front.block)
        ? `In front of it is ${turns.front.block.toLowerCase()}, which it may not mine.`
        : null;
    case "place":
      return countOf(bot.slots, main.block) === 0
        ? `It has no ${main.block.toLowerCase()} left to place.`
        : null;
  }
}

/** The tool in the slots shows what's left of it. */
function worn(slots: Bot["slots"], left: number): Bot["slots"] {
  const at = slots.findIndex((slot) => slot?.icon === "pickaxe");
  return slots.map((slot, index) =>
    index === at && slot !== null ? { ...slot, about: `${Math.round(left)} % left` } : slot,
  );
}

/** Takes `name` in hand: it selects its slot, or swaps it in from the bag. */
function takeInHand(hand: Hand, name: string | null) {
  const { slots, held } = hand.bot;
  if (name === null || slots[held]?.name === name) {
    return;
  }
  const at = slots.findIndex((slot) => slot?.name === name);
  if (at === -1) {
    return;
  }
  if (at < 9) {
    hand.bot = { ...hand.bot, held: at };
    return;
  }
  const next = [...slots];
  next[at] = slots[held] ?? null;
  next[held] = slots[at] ?? made(name, 1);
  hand.bot = { ...hand.bot, slots: next };
}

/** The turns of a bot with `plan`, before anything happened. */
export function freshTurns(
  given: Pick<BotTurns, "own" | "plan"> & Partial<BotTurns>,
  clock: number,
): BotTurns {
  return {
    before: null,
    turn: null,
    waiting: [],
    due: firstDue(given.plan, clock),
    ready: {},
    world: FARM_WORLD,
    away: null,
    offAt: null,
    goesOnAt: null,
    sales: [],
    soldAt: null,
    sellsSince: clock,
    noSales: false,
    needs: null,
    fault: null,
    held: null,
    unsure: null,
    lookedUntil: null,
    slowPayout: false,
    noReceipt: false,
    exchanges: [],
    tally: {},
    outcome: {},
    problem: {},
    nothing: {},
    listings: [],
    paid: {},
    at: { x: 128, y: 64, z: -312 },
    front: { use: "Sweet berries", block: "Stone", falls: "Sweet berries" },
    tool: 62,
    willHang: false,
    moved: null,
    ...given,
  };
}
