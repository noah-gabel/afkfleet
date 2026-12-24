// The fake fleet, live: one reducer with a clock of its own that ticks twice a second. Everything
// that takes a moment (a start, a quick action) ends on that clock, so it goes on whatever screen
// is open. Nothing leaves this file's memory, and nothing is ever fetched. How time passes is in
// pass.ts, and what happens by itself in life.ts.
import {
  createContext,
  type Dispatch,
  type ReactNode,
  useCallback,
  useContext,
  useEffect,
  useReducer,
  useState,
} from "react";
import type { Own } from "../../d3/own";
import { chatted, happened, withBot } from "./change";
import { jobOf, serverOf } from "./jobs";
import { type Made, made } from "./make";
import { beginQuick, SALE_EVERY, skipDay, skipToPayout, tick } from "./pass";
import type { DetailKey, Details } from "./presets";
import { newBot, nextName } from "./seed";
import { decided, type MadeToServer, madeToServer, readNotice, saved, triedWith } from "./servers";
import { type Shown, shown } from "./show";
import { askedNow, withPlan } from "./turns";
import type { Plan } from "./turnTypes";
import type { ActionId, Bot, Edition, JobId, ServerId, World } from "./types";

/** Everything the screens can make happen. */
export type Action =
  /** Half a real second more, at `speed`. */
  | { type: "tick"; speed: number }
  /** A day later at once. */
  | { type: "skip-day" }
  /** D3: to just before the bot's next payout. */
  | { type: "skip-to-payout"; bot: string }
  /** The page of this bot is open, or none. */
  | { type: "open"; bot: string | null }
  /** The prototype's bar makes something happen to a bot. */
  | { type: "make"; what: Made; bot: string }
  /** D3: a job that broke begins again. */
  | { type: "again"; bot: string }
  | { type: "start"; bot: string }
  | { type: "stop"; bot: string }
  /** D9: off and on again, so it takes what's new. */
  | { type: "restart"; bot: string }
  /** D9: the prototype's bar makes something happen to a server. */
  | { type: "make-server"; what: MadeToServer }
  /** D9: the person's own switch of a server's preset; HugoSMP's is the bar's choice. */
  | { type: "preset"; server: ServerId; on: boolean }
  /** D9, C: an admin keeps what's known of a server. */
  | { type: "save-details"; server: ServerId; details: Details }
  /** D9, C: the preset's value or the fleet's own, where a new version says it anew. */
  | { type: "decide"; server: ServerId; key: DetailKey; takes: boolean }
  /** D9, C: a bot opened the sell menu for an admin. */
  | { type: "tried"; server: ServerId; bot: string }
  /** D9: an admin has read what came. */
  | { type: "read-notice"; id: number }
  | { type: "job"; bot: string; job: JobId }
  | { type: "say"; bot: string; text: string }
  | { type: "quick"; target: string; bots: readonly string[]; action: ActionId }
  | { type: "link" }
  | { type: "sign-in-again"; account: string }
  | { type: "approve"; account: string }
  | { type: "decline"; account: string }
  | { type: "take-back"; invite: string }
  | { type: "first-run"; server: ServerId }
  /** D3: what a bot does, changed; `phrase` for the timeline, `from` when another bot's was taken. */
  | { type: "set-up"; bot: string; own: Own; plan: Plan; phrase?: string; from?: string }
  /** D3: takes back that it was set up like another bot. */
  | { type: "set-up-back"; bot: string }
  /** D3: "Do it now". */
  | { type: "now"; bot: string; task: string }
  /** A person moves a stack by hand; what lies in the other slot comes back. */
  | { type: "move-stack"; bot: string; from: number; to: number }
  /** The tuning panel shows a motion. */
  | { type: "show"; what: Shown; bot: string };

const TICK_MS = 500;
const TICK = TICK_MS / 1000;
/** How long a start or a stop takes, in real seconds. */
const SETTLES = 1.5;

function reduce(world: World, action: Action): World {
  switch (action.type) {
    case "tick":
      return tick(world, TICK, action.speed);
    case "skip-day":
      return skipDay(world);
    case "skip-to-payout":
      return skipToPayout(world, action.bot);
    case "open":
      return world.open === action.bot ? world : { ...world, open: action.bot };
    case "make":
      return made(world, action.what, action.bot);
    case "again":
      return happened(
        withBot(world, action.bot, (bot) =>
          bot.turns === null
            ? bot
            : { ...bot, turns: { ...bot.turns, fault: null, sellsSince: world.clock } },
        ),
        { kind: "job", phrase: `started ${action.bot}'s job again`, bot: action.bot },
      );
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
    case "restart":
      return happened(
        withBot(world, action.bot, (bot) => ({
          ...bot,
          state: "starting",
          settlesAt: world.clock + SETTLES * world.speed,
        })),
        { kind: "bot", phrase: `restarted ${action.bot}`, bot: action.bot },
      );
    case "make-server":
      return madeToServer(world, action.what);
    case "preset":
      return world.presets === null
        ? world
        : {
            ...world,
            presets: {
              ...world.presets,
              on: { ...world.presets.on, [action.server]: action.on },
            },
          };
    case "save-details":
      return saved(world, action.server, action.details);
    case "decide":
      return decided(world, action.server, action.key, action.takes);
    case "tried":
      return triedWith(world, action.server, action.bot);
    case "read-notice":
      return readNotice(world, action.id);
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
      return chatted(world, (bot) => bot.name === action.bot, [
        { from: action.bot, text: action.text },
      ]);
    case "quick": {
      // One press at a time runs, one more waits its turn, and every further one is refused.
      const key = runningKey(action.target, action.action);
      const under = world.running[key];
      const running =
        under !== undefined && (under.result === null || under.again !== null)
          ? { ...under, again: under.again ?? action.bots }
          : beginQuick(action.action, action.bots, world);
      return { ...world, running: { ...world.running, [key]: running } };
    }
    case "link": {
      const name = nextName(world);
      const made = {
        ...newBot(name, world.playsOn, world.clock, world.bots.length),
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
              edition: made.edition,
              tile: made.tile,
              state: "linked",
              sharedBy: null,
              sharedWith: [],
            },
          ],
        },
        {
          kind: "account",
          phrase: `linked the account ${name}`,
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
      return { ...world, ready: true, playsOn: action.server };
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
    case "move-stack":
      return withBot(world, action.bot, (bot) => ({
        ...bot,
        slots: bot.slots.map((slot, at) =>
          at === action.from
            ? (bot.slots[action.to] ?? null)
            : at === action.to
              ? (bot.slots[action.from] ?? null)
              : slot,
        ),
      }));
    case "show":
      return shown(world, action.what, action.bot);
  }
}

/** Where a quick action's progress is kept: by what it was started for, a bot or all of them. */
export function runningKey(target: string, action: ActionId): string {
  return `${target} ${action}`;
}

const EDITIONS: Record<Edition, string> = { java: "Java" };

/** The edition's name. */
export function editionName(edition: Edition): string {
  return EDITIONS[edition];
}

/**
 * Whether the preset of `bot`'s server reads its balance and stars and brings the quick actions, in the
 * topics where that never changes.
 */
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

type Worlds = Readonly<Record<string, World>>;

/** What makes each world, by its name. */
type Starts = Readonly<Record<string, () => World>>;

const madeOf = (starts: Starts): Worlds =>
  Object.fromEntries(Object.entries(starts).map(([name, start]) => [name, start()]));

/** The fake worlds by their names, and `act` in the one named `at`; or some of them new. */
function reduceAt(
  worlds: Worlds,
  step: { at: string; action: Action } | { restart: Worlds },
): Worlds {
  if ("restart" in step) {
    return { ...worlds, ...step.restart };
  }
  const world = worlds[step.at];
  return world === undefined ? worlds : { ...worlds, [step.at]: reduce(world, step.action) };
}

/**
 * Gives everything inside it the fake world named `at` out of those `starts` make, at `speed`. The
 * others keep their data and stand still until they're shown again. A world whose start is another
 * function than before is made anew.
 */
export function WorldProvider({
  starts,
  at,
  speed,
  children,
}: {
  starts: Starts;
  at: string;
  /** How many of the clock's seconds pass in a real one. */
  speed: number;
  children: ReactNode;
}) {
  const [worlds, step] = useReducer(reduceAt, starts, madeOf);
  const [madeBy, setMadeBy] = useState(starts);
  const others = Object.entries(starts).filter(([name, start]) => madeBy[name] !== start);
  if (others.length > 0) {
    setMadeBy(starts);
    step({ restart: madeOf(Object.fromEntries(others)) });
  }
  const act = useCallback((action: Action) => step({ at, action }), [at]);
  useEffect(() => {
    const timer = window.setInterval(() => act({ type: "tick", speed }), TICK_MS);
    return () => window.clearInterval(timer);
  }, [act, speed]);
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
