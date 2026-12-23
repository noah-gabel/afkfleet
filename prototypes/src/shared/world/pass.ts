// How time passes in the fake world: a step of its clock, a whole day skipped at once, and the change
// from a slow clock to a fast one. Everything that's due on the way happens.
import { count, money, span, timeOfDay } from "../format";
import { chatted, type Event, happened, withBot } from "./change";
import { countOf, withMore, without } from "./items";
import { live, liveSkipping } from "./life";
import { stepTurns } from "./turns";
import type { ActionId, Bot, FleetEvent, Running, World } from "./types";

const DAY = 24 * 3_600;
/** How long a quick action's result stays, in real seconds. */
const SHOWS = 4;
/** The Sell job of D1: every minute one stack, which is what the farm gives in that time. */
export const SALE_EVERY = 60;
const STACK = 64;
const STACK_PRICE = 41_600;
/** What a payout takes at most in D1. */
const PAYOUT = 5_000_000;

/** `world` after `real` seconds at `speed`. */
export function tick(before: World, real: number, speed: number): World {
  const world = paced(before, speed);
  const seconds = real * speed;
  let next = live(onward(world, seconds, null), real);
  for (const [key, running] of Object.entries(world.running)) {
    if (running.result === null && running.doneAt <= next.clock) {
      next = finish(next, key, running);
    } else if (running.result !== null && running.doneAt + SHOWS * speed <= next.clock) {
      const { [key]: _over, ...rest } = next.running;
      next = { ...next, running: rest };
    }
  }
  return next;
}

/** One minute of a skipped day at a time: fine enough for a sale every minute. */
const SKIPS = 60;

/** `world` a day later, with everything that came due on the way. */
export function skipDay(world: World): World {
  const first = world.nextId;
  // What's under way ends first, so nothing hangs in the air for a day.
  let next: World = {
    ...world,
    running: {},
    bots: world.bots.map((bot) => ({ ...bot, settlesAt: Math.min(bot.settlesAt, world.clock) })),
  };
  let sales: readonly Sale[] = [];
  const keep = (sale: Sale) => {
    sales = [...sales, sale];
  };
  for (let passed = 0; passed < DAY; passed += SKIPS) {
    const hour = Math.floor(next.clock / 3_600);
    next = liveSkipping(onward(next, SKIPS, keep), SKIPS);
    if (Math.floor(next.clock / 3_600) !== hour || passed + SKIPS >= DAY) {
      next = inAnHour(next, sales);
      sales = [];
    }
  }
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
  return {
    ...world,
    speed,
    bots: world.bots.map((bot) => ({
      ...bot,
      settlesAt: at(bot.settlesAt),
      turns:
        bot.turns === null || bot.turns.turn === null
          ? bot.turns
          : {
              ...bot.turns,
              turn: {
                ...bot.turns.turn,
                startedAt: at(bot.turns.turn.startedAt),
                doneAt: at(bot.turns.turn.doneAt),
              },
            },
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
  if (Math.floor(next.clock / DAY) !== Math.floor(world.clock / DAY)) {
    next = newDay(next);
  }
  for (const bot of world.bots) {
    next = settle(next, bot, keep !== null);
  }
  for (const bot of next.bots) {
    next = bot.turns === null ? work(next, bot, seconds) : takeTurns(next, bot, seconds, keep);
  }
  return next;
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
  if (bot.settlesAt > world.clock) {
    return world;
  }
  const { clock } = world;
  switch (bot.state) {
    case "starting": {
      // StarCollector's agent is offline: it can't start, it can only wait.
      const state = bot.agent === "agent-2" ? "waiting" : "online";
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
  });
  let next = withBot(world, bot.name, () => step.bot);
  next = chatted(
    next,
    (one) => one.name === bot.name,
    step.said.map((text) => ({ from: null, text })),
  );
  for (const { sale, ...one } of step.happened) {
    if (sale !== undefined && keep !== null) {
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
  const made = bot.part + PACE[bot.job] * seconds;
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
          next = withBot(next, name, (one) => ({ ...one, balance: one.balance - paid }));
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
