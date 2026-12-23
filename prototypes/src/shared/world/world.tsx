// The fake fleet, live: one reducer with a clock of its own that ticks twice a second. Everything
// that takes a moment (a start, a quick action) ends on that clock, so it goes on whatever screen
// is open. Nothing leaves this file's memory, and nothing is ever fetched.
import {
  createContext,
  type Dispatch,
  type ReactNode,
  useContext,
  useEffect,
  useReducer,
} from "react";
import { money, timeOfDay } from "../format";
import { jobOf, serverOf } from "./jobs";
import { newBot, nextName, seed } from "./seed";
import type {
  ActionId,
  Bot,
  Edition,
  EventKind,
  JobId,
  Persona,
  Running,
  ServerId,
  World,
} from "./types";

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
  | { type: "first-run"; server: ServerId; edition: Edition };

const TICK_MS = 500;
const TICK = TICK_MS / 1000;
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
      return tick({ ...world, clock: world.clock + TICK });
    case "start":
      return happened(
        withBot(world, action.bot, (bot) => ({
          ...bot,
          state: "starting",
          settlesAt: world.clock + SETTLES,
        })),
        { kind: "bot", phrase: `started ${action.bot}`, bot: action.bot },
      );
    case "stop":
      return happened(
        withBot(world, action.bot, (bot) => ({
          ...bot,
          state: "stopping",
          settlesAt: world.clock + SETTLES,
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
      const made = newBot(name, action.edition, world.playsOn, world.clock, world.bots.length);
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
  }
}

/** One step of the clock: what's due by now happens. */
function tick(world: World): World {
  const bots = world.bots.map((bot) => settle(bot, world.clock));
  let next: World = { ...world, bots };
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
  if (bot.state === "online" && bot.job === "sell" && bot.nextSale <= clock) {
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
      ...world.events,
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

/** Gives everything inside it the fake world of `who`. */
export function WorldProvider({ who, children }: { who: Persona; children: ReactNode }) {
  const [world, act] = useReducer(reduce, who, seed);
  useEffect(() => {
    const timer = window.setInterval(() => act({ type: "tick" }), TICK_MS);
    return () => window.clearInterval(timer);
  }, []);
  return <WorldContext value={{ world, act }}>{children}</WorldContext>;
}

/** The fake world, and how to act on it. */
export function useWorld() {
  const held = useContext(WorldContext);
  if (held === null) {
    throw new Error("outside the WorldProvider");
  }
  return held;
}
