// How time passes in the fake world: a step of its clock, a whole day skipped at once, and the change
// from a slow clock to a fast one. Everything that's due on the way happens.
import { isMade } from "../../d10/shelf";
import { count, money, span, timeOfDay } from "../format";
import { bedrockTick } from "./bedrock";
import {
  asked,
  chatted,
  type Event,
  happened,
  hourOf,
  hourOver,
  soldInChat,
  soldMore,
  withBot,
} from "./change";
import { factsTick } from "./facts";
import { countOf, withMore, without } from "./items";
import { serverFor } from "./known";
import { live, liveSkipping } from "./life";
import { putBack } from "./post";
import { roomSkipped, roomTick } from "./room";
import { looking } from "./servers";
import { setupTick } from "./setup";
import { stepTurns } from "./turns";
import type { BotTurns } from "./turnTypes";
import type { ActionId, Bot, FleetEvent, Running, World } from "./types";
import { viewTick } from "./viewing";

const DAY = 24 * 3_600;
/** How long a quick action's result is known, in real seconds: the longest a button shows it. */
const SHOWS = 8;
/** How long the first of two shows its result before the one that waited begins, and how long one takes. */
const SHOWS_FIRST = 1;
const RUNS = 2;
/** The Sell job of D1: every minute one stack, which is what the farm gives in that time. */
export const SALE_EVERY = 60;
const STACK = 64;
const STACK_PRICE = 41_600;
/** What a payout takes at most in D1. */
const PAYOUT = 5_000_000;

/** `world` after `real` seconds at `speed`. */
export function tick(before: World, real: number, speed: number): World {
  if (before.facts?.lostSince != null) {
    // D4: without a connection to the fleet nothing new comes. What's shown is what came last.
    return { ...before, life: { ...before.life, now: before.life.now + real } };
  }
  const world = paced(before, speed);
  const seconds = real * speed;
  let next = viewTick(setupTick(live(onward(world, seconds, null), real)), world);
  next = bedrockTick(roomTick(factsTick(next), real));
  for (const [key, running] of Object.entries(world.running)) {
    const over = next.clock - running.doneAt;
    if (running.result === null && over >= 0) {
      next = finish(next, key, running);
    } else if (running.again !== null && running.result !== null && over >= SHOWS_FIRST * speed) {
      const again = beginQuick(running.action, running.again, next);
      next = { ...next, running: { ...next.running, [key]: again } };
    } else if (running.result !== null && running.doneAt + SHOWS * speed <= next.clock) {
      const { [key]: _over, ...rest } = next.running;
      next = { ...next, running: rest };
    }
  }
  return next;
}

/** A quick action of D1 as it begins at `world`'s clock. */
export const beginQuick = (
  action: ActionId,
  bots: readonly string[],
  { clock, speed }: Pick<World, "clock" | "speed">,
): Running => ({
  action,
  bots,
  startedAt: clock,
  doneAt: clock + RUNS * speed,
  result: null,
  again: null,
});

/** One minute of a skipped day at a time: fine enough for a sale every minute. */
const SKIPS = 60;

/** `world` a day later, with everything that came due on the way. */
export const skipDay = (world: World): World => asked(skipped(world, DAY));

/** How long before a payout a skip to it ends, in real seconds: so it's seen to happen. */
const BEFORE = 3;
/** No skip goes further, in days: nothing a person sets comes later. */
const FAR = 100;

/** `world` just before the next payout of the bot `name`, however far that is. */
export const skipToPayout = (world: World, name: string): World => asked(toPayout(world, name));

function toPayout(world: World, name: string): World {
  const due = nextPayout(world, name);
  if (due === null) {
    return world;
  }
  if (due.when === "schedule") {
    return skipped(world, Math.min(FAR * DAY, due.at - world.clock - BEFORE * world.speed));
  }
  // From an amount: an hour at a time, until it has paid.
  const paidAt = (one: World) =>
    one.bots.find((bot) => bot.name === name)?.turns?.paid[due.key]?.at ?? null;
  const before = paidAt(world);
  let next = world;
  for (let hours = 0; hours < 14 * 24 && paidAt(next) === before; hours += 1) {
    next = skipped(next, 3_600);
  }
  return next;
}

/**
 * The payout of the bot `name` that comes by itself; null if there's none. `rests`: it's set up, but the
 * bot's job has no payout, so it's kept and nothing is paid out.
 */
export function nextPayout(
  world: World,
  name: string,
): { key: string; when: "schedule" | "level"; at: number; rests: boolean } | null {
  const turns = world.bots.find((bot) => bot.name === name)?.turns;
  const resting = turns?.plan.resting ?? [];
  const task = [...(turns?.plan.tasks ?? []), ...resting].find(
    (one) => one.kind === "payout" && (one.when.at === "schedule" || one.when.at === "level"),
  );
  const at = task === undefined ? undefined : turns?.due[task.key];
  return task === undefined || at === undefined
    ? null
    : {
        key: task.key,
        when: task.when.at === "schedule" ? "schedule" : "level",
        at,
        rests: resting.includes(task),
      };
}

/** The bot `name` is stopped, and its payout comes due without it. */
export function stoppedOverPayout(world: World, name: string): World {
  const due = nextPayout(world, name);
  if (due === null || due.when !== "schedule") {
    return world;
  }
  const stopped = happened(
    withBot(world, name, (bot) => ({ ...bot, state: "stopped", since: world.clock })),
    { kind: "bot", phrase: `stopped ${name}`, bot: name },
  );
  return skipped(stopped, due.at - world.clock + 25 * 60);
}

/** `world` after `seconds` of its clock at once, with everything that came due on the way. */
export function skipped(world: World, seconds: number): World {
  if (seconds <= 0) {
    return world;
  }
  const first = world.nextId;
  // What's under way ends first, so nothing hangs in the air for a day.
  let next: World = {
    ...world,
    running: {},
    bots: world.bots.map((bot) => ({
      ...bot,
      settlesAt: Math.min(bot.settlesAt, world.clock),
      // A restart of the server is over long before.
      turns: bot.turns?.away?.backAt == null ? bot.turns : putBack(bot.turns),
    })),
  };
  let sales: readonly Sale[] = [];
  const keep = (sale: Sale) => {
    sales = [...sales, sale];
  };
  for (let passed = 0; passed < seconds; passed += SKIPS) {
    const hour = Math.floor(next.clock / 3_600);
    const step = Math.min(SKIPS, seconds - passed);
    next = liveSkipping(onward(next, step, keep), step);
    if (Math.floor(next.clock / 3_600) !== hour || passed + step >= seconds) {
      next = inAnHour(next, sales);
      sales = [];
    }
  }
  next = roomSkipped(next, seconds);
  const isNew = (event: FleetEvent) => event.id >= first;
  return {
    ...next,
    // An hour's sales are written down at its end: put back into their order.
    events: [
      ...next.events
        .filter(isNew)
        .toSorted((one, other) => one.day - other.day || other.time.localeCompare(one.time)),
      ...next.events.filter((event) => !isNew(event)),
    ],
  };
}

interface Sale {
  bot: string;
  time: string;
  what: string;
  count: number;
  money: number;
  phrase: string;
}

/** The sales of a skipped hour, one line for each bot: three hundred would hide everything else. */
function inAnHour(world: World, sales: readonly Sale[]): World {
  let next = world;
  for (const name of new Set(sales.map((sale) => sale.bot))) {
    const own = sales.filter((sale) => sale.bot === name);
    const [only, ...others] = own;
    if (only === undefined) {
      continue;
    }
    const total = (of: "count" | "money") => own.reduce((sum, sale) => sum + sale[of], 0);
    const phrase =
      others.length === 0
        ? only.phrase
        : `sold ${count(total("count"))} ${only.what} in an hour for ${money(total("money"))}`;
    next = happened(next, { kind: "sale", phrase, bot: name, byItself: true });
    if (others.length === 0) {
      const [event, ...rest] = next.events;
      next =
        event === undefined ? next : { ...next, events: [{ ...event, time: only.time }, ...rest] };
    }
  }
  return next;
}

/** `world` with its clock at `speed`: what's under way goes on from where it is. */
function paced(world: World, speed: number): World {
  if (world.speed === speed) {
    return world;
  }
  const { clock } = world;
  const at = (time: number) => clock + ((time - clock) * speed) / world.speed;
  const turnsAt = (turns: BotTurns): BotTurns => ({
    ...turns,
    turn:
      turns.turn === null
        ? null
        : { ...turns.turn, startedAt: at(turns.turn.startedAt), doneAt: at(turns.turn.doneAt) },
    goesOnAt: turns.goesOnAt === null ? null : at(turns.goesOnAt),
    lookedUntil: turns.lookedUntil === null ? null : at(turns.lookedUntil),
    away:
      turns.away === null || turns.away.backAt === null
        ? turns.away
        : { ...turns.away, backAt: at(turns.away.backAt) },
  });
  const look = world.presets?.look;
  return {
    ...world,
    speed,
    presets:
      world.presets === null || look == null
        ? world.presets
        : { ...world.presets, look: { ...look, opensAt: at(look.opensAt) } },
    bots: world.bots.map((bot) => ({
      ...bot,
      settlesAt: at(bot.settlesAt),
      turns: bot.turns === null ? null : turnsAt(bot.turns),
    })),
    running: Object.fromEntries(
      Object.entries(world.running).map(([key, one]) => [
        key,
        { ...one, startedAt: at(one.startedAt), doneAt: at(one.doneAt) },
      ]),
    ),
  };
}

/** One step of the clock: what the bots do in it. `keep` takes the sales of a skipped day. */
function onward(world: World, seconds: number, keep: ((sale: Sale) => void) | null): World {
  let next: World = { ...world, clock: world.clock + seconds };
  if (hourOf(next.clock) !== hourOf(world.clock)) {
    next = hourOver(next);
  }
  if (Math.floor(next.clock / DAY) !== Math.floor(world.clock / DAY)) {
    next = newDay(next);
  }
  for (const bot of world.bots) {
    next = settle(next, bot, keep !== null);
  }
  for (const bot of next.bots) {
    next = bot.turns === null ? work(next, bot, seconds) : takeTurns(next, bot, seconds, keep);
  }
  return looking(next);
}

/** At midnight today becomes yesterday, and what's counted by the day begins again. */
function newDay(world: World): World {
  let next: World = {
    ...world,
    events: world.events.map((event) => ({ ...event, day: event.day + 1 })),
    bots: world.bots.map((bot) => ({
      ...bot,
      done: 0,
      earned: 0,
      turns: bot.turns === null ? null : { ...bot.turns, tally: {} },
    })),
  };
  for (const bot of next.bots) {
    if (bot.state === "online" && bot.server === "hugo" && world.clock - bot.since > DAY / 2) {
      next = happened(
        withBot(next, bot.name, (one) => ({ ...one, stars: one.stars + 12 })),
        {
          kind: "sale",
          phrase: "collected 12 stars for playing a whole day",
          bot: bot.name,
          byItself: true,
        },
      );
    }
  }
  return next;
}

/** `bot` once a start, a stop or a way back is over. */
function settle(world: World, bot: Bot, skips: boolean): World {
  // What's in its way doesn't pass by itself here.
  if (bot.settlesAt > world.clock || (bot.state === "reconnecting" && bot.hitch !== undefined)) {
    return world;
  }
  const { clock } = world;
  switch (bot.state) {
    case "starting": {
      // StarCollector's agent is offline: it can't start, it can only wait.
      const state = bot.agent === "machine-2" ? "waiting" : "online";
      return withBot(world, bot.name, (one) => ({
        ...one,
        state,
        since: clock,
        nextSale: clock + SALE_EVERY,
      }));
    }
    case "stopping":
      return withBot(world, bot.name, (one) => ({ ...one, state: "stopped", since: clock }));
    case "reconnecting": {
      const away = span(Math.max(1, skips ? 40 : (clock - bot.since) / world.speed));
      return happened(
        withBot(world, bot.name, (one) => ({
          ...one,
          state: "online",
          since: clock,
          nextSale: clock + SALE_EVERY,
          problem: `Lost the connection at ${timeOfDay(bot.since)}. It was back after ${away}.`,
        })),
        {
          kind: "connection",
          phrase: `is back online after ${away}`,
          bot: bot.name,
          byItself: true,
        },
      );
    }
    default:
      return world;
  }
}

/** D3: `bot` one step further in what it does, with what that left in its timeline and its chat. */
function takeTurns(
  world: World,
  bot: Bot,
  seconds: number,
  keep: ((sale: Sale) => void) | null,
): World {
  const step = stepTurns(bot, {
    clock: world.clock,
    step: seconds,
    speed: world.speed,
    skips: keep !== null,
    server: serverFor(world, bot),
  });
  let next = withBot(world, bot.name, () => step.bot);
  for (const { text, sums, from = null } of step.said) {
    next = sums
      ? soldInChat(next, bot.name, text)
      : chatted(next, (one) => one.name === bot.name, [{ from, text }]);
  }
  for (const { sale, ...one } of step.happened) {
    if (sale?.sums === true) {
      next = soldMore(next, bot.name, sale);
    } else if (sale !== undefined && keep !== null) {
      keep({ ...sale, bot: bot.name, time: timeOfDay(world.clock), phrase: one.phrase });
    } else {
      next = happened(next, { ...one, bot: bot.name, byItself: true });
    }
  }
  return next;
}

/** What D1's jobs do in a second: collected, mined, placed or clicked. */
const PACE = {
  afk: 0,
  auction: 0,
  sell: STACK / 60,
  mine: 1.2,
  place: 0.5,
  click: 1 / 1.5,
} as const;

/** D1: one step of `bot`'s job. */
function work(world: World, bot: Bot, seconds: number): World {
  if (bot.state !== "online") {
    return world;
  }
  const { clock } = world;
  const made = bot.part + (isMade(bot.job) ? 0 : PACE[bot.job]) * seconds;
  const many = Math.floor(made);
  let next: Bot = { ...bot, part: made - many };
  switch (bot.job) {
    case "sell":
      next = { ...next, slots: withMore(next.slots, "Sweet berries", many).slots };
      if (bot.nextSale <= clock) {
        next = {
          ...next,
          nextSale: clock + SALE_EVERY,
          slots: without(next.slots, "Sweet berries", STACK),
          done: next.done + STACK,
          earned: next.earned + STACK_PRICE,
          balance: next.balance + STACK_PRICE,
        };
      }
      break;
    case "mine":
      next = { ...next, done: next.done + many, slots: withMore(next.slots, "Stone", many).slots };
      break;
    case "place": {
      const placed = Math.min(many, countOf(next.slots, "Stone"));
      next = { ...next, done: next.done + placed, slots: without(next.slots, "Stone", placed) };
      break;
    }
    case "click":
      next = { ...next, done: next.done + many };
      break;
    default:
      return world;
  }
  return withBot(world, bot.name, () => next);
}

/** What "Sell now" brings for `bot` in D1. */
function saleOf(bot: Bot): number {
  return bot.name === "BerryBot" ? 1_200_000 : 340_000;
}

/** D1: the quick action `running` is done: its effect on each bot, its events and its result. */
function finish(world: World, key: string, running: Running): World {
  let next = world;
  let total = 0;
  for (const name of running.bots) {
    const bot = next.bots.find((one) => one.name === name);
    if (bot === undefined || bot.state !== "online") {
      continue;
    }
    const own = { bot: name, byItself: true } satisfies Partial<Event>;
    switch (running.action) {
      case "sell": {
        const sold = saleOf(bot);
        total += sold;
        next = withBot(next, name, (one) => ({
          ...one,
          balance: one.balance + sold,
          askedAt: world.clock,
          earned: one.earned + sold,
        }));
        next = happened(next, {
          ...own,
          kind: "sale",
          phrase: `sold what it carried for ${money(sold)}`,
        });
        break;
      }
      case "payout": {
        const paid = Math.min(PAYOUT, bot.balance);
        total += paid;
        if (paid > 0) {
          next = withBot(next, name, (one) => ({
            ...one,
            balance: one.balance - paid,
            askedAt: world.clock,
          }));
          next = happened(next, { ...own, kind: "payout", phrase: `paid out ${money(paid)}` });
        }
        break;
      }
      case "balance":
        total += bot.balance;
        break;
    }
  }
  return {
    ...next,
    running: {
      ...next.running,
      [key]: { ...running, result: resultText(running.action, total), doneAt: world.clock },
    },
  };
}

function resultText(action: ActionId, total: number): string {
  switch (action) {
    case "sell":
      return total === 0 ? "Nothing sold" : `Sold ${money(total, 1)}`;
    case "payout":
      return total === 0 ? "Nothing to pay out" : `Paid out ${money(total, 1)}`;
    case "balance":
      return money(total);
  }
}
