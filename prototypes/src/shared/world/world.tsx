// The fake fleet, live: one reducer with a clock of its own that ticks twice a second. Everything
// that takes a moment (a start, a quick action) ends on that clock, so it goes on whatever screen
// is open. Nothing leaves this file's memory, and nothing is ever fetched.
import {
  createContext,
  type Dispatch,
  type ReactNode,
  useCallback,
  useContext,
  useEffect,
  useReducer,
} from "react";
import type { Own } from "../../d3/own";
import { money, timeOfDay } from "../format";
import { jobOf, serverOf } from "./jobs";
import { newBot, nextName } from "./seed";
import { askedNow, stepTurns, withPlan } from "./turns";
import type { Plan } from "./turnTypes";
import type { ActionId, Bot, Edition, EventKind, JobId, Running, ServerId, World } from "./types";

/** Everything the screens can make happen. */
export type Action =
  | { type: "tick" }
  | { type: "start"; bot: string }
  | { type: "stop"; bot: string }
  | { type: "job"; bot: string; job: JobId }
  | { type: "say"; bot: string; text: string }
  | { type: "quick"; target: string; bots: readonly string[]; action: ActionId }
  | { type: "link"; edition: Edition }
  | { type: "sign-in-again"; account: string }
  | { type: "approve"; account: string }
  | { type: "decline"; account: string }
  | { type: "take-back"; invite: string }
  | { type: "first-run"; server: ServerId; edition: Edition }
  /** D3: what a bot does, changed; `phrase` for the timeline, `from` when another bot's was taken. */
  | { type: "set-up"; bot: string; own: Own; plan: Plan; phrase?: string; from?: string }
  /** D3: takes back that it was set up like another bot. */
  | { type: "set-up-back"; bot: string }
  /** D3: "Do it now". */
  | { type: "now"; bot: string; task: string };

const TICK_MS = 500;
const TICK = TICK_MS / 1000;
/** How many of the latest events and chat lines are kept: D3's bots are busy. */
const EVENTS_KEPT = 300;
const LINES_KEPT = 60;
/** How long a start or a stop takes, and a quick action, and how long its result stays. */
const SETTLES = 1.5;
const RUNS = 2;
const SHOWS = 4;
/** The Sell job: every minute one stack. */
const SALE_EVERY = 60;
const STACK = 64;
const STACK_PRICE = 41_600;
/** What a payout takes at most. */
const PAYOUT = 5_000_000;

/** What "Sell now" brings for `bot`. */
function saleOf(bot: Bot): number {
  return bot.name === "BerryBot" ? 1_200_000 : 340_000;
}

function reduce(world: World, action: Action): World {
  switch (action.type) {
    case "tick":
      return tick({ ...world, clock: world.clock + TICK * world.speed });
    case "start":
      return happened(
        withBot(world, action.bot, (bot) => ({
          ...bot,
          state: "starting",
          settlesAt: world.clock + SETTLES * world.speed,
        })),
        { kind: "bot", phrase: `started ${action.bot}`, bot: action.bot },
      );
    case "stop":
      return happened(
        withBot(world, action.bot, (bot) => ({
          ...bot,
          state: "stopping",
          settlesAt: world.clock + SETTLES * world.speed,
        })),
        { kind: "bot", phrase: `stopped ${action.bot}`, bot: action.bot },
      );
    case "job": {
      const before = world.bots.find((bot) => bot.name === action.bot);
      if (before === undefined || before.job === action.job) {
        return world;
      }
      return happened(
        withBot(world, action.bot, (bot) => ({
          ...bot,
          job: action.job,
          done: 0,
          earned: 0,
          nextSale: world.clock + SALE_EVERY,
        })),
        {
          kind: "job",
          phrase: `changed ${action.bot}'s job from ${jobOf(before.job).name} to ${jobOf(action.job).name}`,
          bot: action.bot,
        },
      );
    }
    case "say":
      return withBot({ ...world, nextId: world.nextId + 1 }, action.bot, (bot) => ({
        ...bot,
        chat: [
          ...bot.chat,
          {
            id: world.nextId,
            time: timeOfDay(world.clock),
            from: gameName(bot),
            text: action.text,
          },
        ],
      }));
    case "quick":
      return {
        ...world,
        running: {
          ...world.running,
          [runningKey(action.target, action.action)]: {
            action: action.action,
            bots: action.bots,
            startedAt: world.clock,
            doneAt: world.clock + RUNS,
            result: null,
          },
        },
      };
    case "link": {
      const name = nextName(world);
      const made = {
        ...newBot(name, action.edition, world.playsOn, world.clock, world.bots.length),
        ...world.fresh,
      };
      return happened(
        {
          ...world,
          bots: [...world.bots, made],
          accounts: [
            ...world.accounts,
            {
              name,
              edition: action.edition,
              tile: made.tile,
              state: "linked",
              sharedBy: null,
              sharedWith: [],
            },
          ],
        },
        {
          kind: "account",
          phrase: `linked the ${editionName(action.edition)} account ${name}`,
          bot: name,
        },
      );
    }
    case "sign-in-again":
      return happened(
        {
          ...world,
          accounts: world.accounts.map((account) =>
            account.name === action.account ? { ...account, state: "linked" } : account,
          ),
        },
        {
          kind: "account",
          phrase: `signed ${action.account} in again at Microsoft`,
          bot: action.account,
        },
      );
    case "approve":
    case "decline": {
      const approval = world.approvals.find((one) => one.name === action.account);
      if (approval === undefined) {
        return world;
      }
      const verb = action.type === "approve" ? "approved" : "declined";
      return happened(
        {
          ...world,
          approvals: world.approvals.filter((one) => one !== approval),
          people: world.people.map((person) =>
            person.name === approval.by && action.type === "approve"
              ? { ...person, bots: `Owns ${approval.name}` }
              : person,
          ),
        },
        { kind: "account", phrase: `${verb} ${approval.by}'s account ${approval.name}`, bot: null },
      );
    }
    case "take-back":
      return happened(
        { ...world, invites: world.invites.filter((invite) => invite.id !== action.invite) },
        { kind: "people", phrase: "took back an invite", bot: null },
      );
    case "first-run":
      return { ...world, ready: true, playsOn: action.server, edition: action.edition };
    case "set-up": {
      const changed = withBot(world, action.bot, (bot) => {
        if (bot.turns === null) {
          return bot;
        }
        const { own, plan } = bot.turns;
        const { from } = action;
        const before = from === undefined ? null : { own, plan, from };
        return {
          ...bot,
          turns: {
            ...withPlan(bot.turns, action.plan, world.clock),
            own: action.own,
            before,
          },
        };
      });
      return action.phrase === undefined
        ? changed
        : happened(changed, { kind: "job", phrase: action.phrase, bot: action.bot });
    }
    case "set-up-back":
      return happened(
        withBot(world, action.bot, (bot) => {
          const before = bot.turns?.before;
          return bot.turns === null || before == null
            ? bot
            : {
                ...bot,
                turns: {
                  ...withPlan(bot.turns, before.plan, world.clock),
                  own: before.own,
                  before: null,
                },
              };
        }),
        { kind: "job", phrase: `took back what ${action.bot} was set up like`, bot: action.bot },
      );
    case "now":
      return withBot(world, action.bot, (bot) =>
        bot.turns === null || bot.state !== "online"
          ? bot
          : { ...bot, turns: askedNow(bot.turns, action.task) },
      );
  }
}

/** One step of the clock: what's due by now happens. */
function tick(world: World): World {
  let next: World = { ...world, bots: world.bots.map((bot) => settle(bot, world.clock)) };
  for (const bot of next.bots) {
    next = takeTurns(next, bot);
  }
  for (const [key, running] of Object.entries(world.running)) {
    if (running.result === null && running.doneAt <= world.clock) {
      next = finish(next, key, running);
    } else if (running.result !== null && running.doneAt + SHOWS <= world.clock) {
      const { [key]: _over, ...rest } = next.running;
      next = { ...next, running: rest };
    }
  }
  return next;
}

/** D3: `bot` one step further in what it does, with what that left in its timeline and its chat. */
function takeTurns(world: World, bot: Bot): World {
  if (bot.turns === null) {
    return world;
  }
  const step = stepTurns(bot, world.clock, TICK * world.speed, world.speed);
  const time = timeOfDay(world.clock);
  const said = step.said.map((text, at) => ({ id: world.nextId + at, time, from: null, text }));
  let next: World = { ...world, nextId: world.nextId + said.length };
  next = withBot(next, bot.name, () => ({
    ...step.bot,
    chat: said.length === 0 ? step.bot.chat : [...step.bot.chat, ...said].slice(-LINES_KEPT),
  }));
  for (const one of step.happened) {
    next = happened(next, { ...one, bot: bot.name, byItself: true });
  }
  return next;
}

/** `bot` at `clock`: a start or a stop that's done, a sale that's due. */
function settle(bot: Bot, clock: number): Bot {
  if (bot.state === "starting" && bot.settlesAt <= clock) {
    // StarCollector's agent is offline: it can't start, it can only wait.
    const state = bot.agent === "agent-2" ? "waiting" : "online";
    return { ...bot, state, since: clock, nextSale: clock + SALE_EVERY };
  }
  if (bot.state === "stopping" && bot.settlesAt <= clock) {
    return { ...bot, state: "stopped", since: clock };
  }
  if (bot.turns === null && bot.state === "online" && bot.job === "sell" && bot.nextSale <= clock) {
    return {
      ...bot,
      nextSale: clock + SALE_EVERY,
      done: bot.done + STACK,
      earned: bot.earned + STACK_PRICE,
      balance: bot.balance + STACK_PRICE,
    };
  }
  return bot;
}

/** The quick action `running` is done: its effect on each bot, its events and its result. */
function finish(world: World, key: string, running: Running): World {
  let next = world;
  let total = 0;
  for (const name of running.bots) {
    const bot = next.bots.find((one) => one.name === name);
    if (bot === undefined || bot.state !== "online") {
      continue;
    }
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
          kind: "sale",
          phrase: `sold what it carried for ${money(sold)}`,
          bot: name,
          byItself: true,
        });
        break;
      }
      case "payout": {
        const paid = Math.min(PAYOUT, bot.balance);
        total += paid;
        if (paid > 0) {
          next = withBot(next, name, (one) => ({ ...one, balance: one.balance - paid }));
          next = happened(next, {
            kind: "payout",
            phrase: `paid out ${money(paid)}`,
            bot: name,
            byItself: true,
          });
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

/** `world` with `change` made to the bot `name`. */
function withBot(world: World, name: string, change: (bot: Bot) => Bot): World {
  return { ...world, bots: world.bots.map((bot) => (bot.name === name ? change(bot) : bot)) };
}

/** `world` with one more event, now: the signed-in user's doing, or the bot's own. */
function happened(
  world: World,
  event: { kind: EventKind; phrase: string; bot: string | null; byItself?: boolean },
): World {
  const own = event.byItself === true && event.bot !== null;
  return {
    ...world,
    nextId: world.nextId + 1,
    events: [
      {
        id: world.nextId,
        day: 0,
        time: timeOfDay(world.clock),
        kind: event.kind,
        subject: own && event.bot !== null ? event.bot : world.me,
        phrase: event.phrase,
        who: own ? null : world.me,
        bot: event.bot,
      },
      ...world.events.slice(0, EVENTS_KEPT),
    ],
  };
}

/** Where a quick action's progress is kept: by what it was started for, a bot or all of them. */
export function runningKey(target: string, action: ActionId): string {
  return `${target} ${action}`;
}

/** The edition's name. */
export function editionName(edition: Edition): string {
  return edition === "java" ? "Java" : "Bedrock";
}

/** The bot's name as players see it: a Bedrock player's begins with a dot. */
export function gameName(bot: Pick<Bot, "name" | "edition">): string {
  return bot.edition === "bedrock" ? `.${bot.name}` : bot.name;
}

/** Whether the preset of `bot`'s server reads its balance and stars and brings the quick actions. */
export function hasPreset(bot: Pick<Bot, "server">): boolean {
  return serverOf(bot.server).preset;
}

/** What waits for the person themselves: accounts to sign in again, links to approve. */
export function waitingFor(world: World): { accounts: number; admin: number } {
  return {
    accounts: world.accounts.filter((account) => account.state === "sign-in").length,
    admin: world.persona === "admin" ? world.approvals.length : 0,
  };
}

const WorldContext = createContext<{ world: World; act: Dispatch<Action> } | null>(null);

/** Every fake world of a person by its name, and `act` in the one named `at`. */
function reduceAt(
  worlds: Readonly<Record<string, World>>,
  { at, action }: { at: string; action: Action },
): Readonly<Record<string, World>> {
  const world = worlds[at];
  return world === undefined ? worlds : { ...worlds, [at]: reduce(world, action) };
}

/**
 * Gives everything inside it the fake world named `at` out of those `start` makes. The others keep
 * their data and stand still until they're shown again.
 */
export function WorldProvider({
  start,
  at,
  children,
}: {
  start: () => Readonly<Record<string, World>>;
  at: string;
  children: ReactNode;
}) {
  const [worlds, actAt] = useReducer(reduceAt, null, start);
  const act = useCallback((action: Action) => actAt({ at, action }), [at]);
  useEffect(() => {
    const timer = window.setInterval(() => act({ type: "tick" }), TICK_MS);
    return () => window.clearInterval(timer);
  }, [act]);
  const world = worlds[at];
  return world === undefined ? null : (
    <WorldContext value={{ world, act }}>{children}</WorldContext>
  );
}

/** The fake world, and how to act on it. */
export function useWorld() {
  const held = useContext(WorldContext);
  if (held === null) {
    throw new Error("outside the WorldProvider");
  }
  return held;
}
