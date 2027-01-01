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
import type { JobSetup } from "../../d3/own";
import { asksFirst, type BedrockAction, bedrockDone, started } from "./bedrock";
import { chatted, happened, withBot } from "./change";
import { type MadeFact, type Move, madeFact, sendMove } from "./facts";
import { jobOf, serverOf } from "./jobs";
import { type Made, made } from "./make";
import { type MadeToServer, madeToServer } from "./makeServer";
import { beginQuick, SALE_EVERY, skipDay, skipped, skipToPayout, tick } from "./pass";
import { type PeopleAction, peopleDone } from "./people";
import type { DetailKey, PresetRef } from "./presets";
import { type ChatAction, chatDone, saidInRoom } from "./room";
import { newBot, nextName } from "./seed";
import {
  answered,
  corrected,
  type Draft,
  decided,
  deleted,
  kept,
  lookOver,
  madeOwn,
  menuLooked,
  picked,
  shared,
  sidebarLooked,
  stays,
  takenBack,
  tookOver,
} from "./servers";
import { gameOver, isPending, noLongerWaits, type SetupAction, setUp } from "./setup";
import { type Shown, shown } from "./show";
import {
  commandLeft,
  commandSuggested,
  commandTaken,
  commandTakenBack,
  payoutAnswered,
  repliesWaiting,
  replyAdded,
  replyDeclined,
} from "./suggest";
import { askedNow, withPlan } from "./turns";
import type { Plan } from "./turnTypes";
import type { ActionId, Bot, Edition, EventKind, JobId, ServerId, World } from "./types";
import { fleetTurned, stoppedGame, type ViewAction, viewDone } from "./viewing";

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
  /** D7: it leaves its server and joins again at once. */
  | { type: "restart"; bot: string }
  /** Something about a bot is so now: its server was changed, or the bar says so. `phrase` is for the timeline. */
  | { type: "machine-off"; machine: string }
  /** What the person did that only the audit log tells. */
  | { type: "said-so"; kind: EventKind; phrase: string }
  | {
      type: "bot-is";
      bot: string;
      change: Partial<Bot>;
      phrase?: string;
      /** Nobody did it. */
      byItself?: boolean;
    }
  /** D9: the prototype's bar makes something happen to a server or to a preset. */
  | { type: "make-server"; what: MadeToServer }
  /** D9: an admin corrects what bots read in a shipped preset, or takes that back. */
  | { type: "correct"; server: ServerId; key: DetailKey; text: string }
  | { type: "take-back-correction"; server: ServerId; key: DetailKey }
  /** D9: a new release's value or the corrected one, where it says something new about it. */
  | { type: "decide"; server: ServerId; key: DetailKey; takes: boolean }
  /** D9: an admin suggests another command, and someone with Manage accepts it for their bots. */
  | { type: "suggest-command"; server: ServerId; key: DetailKey; text: string }
  | { type: "take-command"; key: DetailKey; bots: readonly string[] }
  /** D9: an admin takes such a suggestion back, and someone with Manage goes back to the shipped command. */
  | { type: "take-back-suggestion"; server: ServerId; key: DetailKey }
  | { type: "leave-command"; key: DetailKey; bot: string }
  /** D9: a suggested answer to a payout is added to the preset it's for. */
  | { type: "add-reply"; preset: PresetRef; text: string }
  | { type: "decline-reply"; preset: PresetRef; text: string }
  /** D9: a preset of the person's own, new or changed. */
  | { type: "keep-preset"; preset: Draft }
  | { type: "delete-preset"; id: string }
  | { type: "share-preset"; id: string; on: boolean }
  /** D9: what a bot goes by: a preset, or with null the one that ships for its server. */
  | { type: "pick-preset"; bot: string; id: string | null }
  /** D9: the owner of a bot's preset changed it: taken, or not. */
  | { type: "answer-change"; bot: string; takes: boolean }
  /** D9: the owner of a bot's preset deleted it: the bot keeps it, or a copy under the name `id`. */
  | { type: "keep-deleted"; bot: string }
  | { type: "own-deleted"; bot: string; id: string }
  /** D9: a value of a copy's original that changed: taken over, or not. */
  | { type: "take-over"; id: string; key: DetailKey; takes: boolean }
  /** D9: whoever fills in a preset looks at a server through a bot. */
  | { type: "look-sidebar"; bot: string }
  | { type: "look-menu"; bot: string; command: string }
  | { type: "look-over" }
  /** D9: a payout whose answer nobody knew has arrived, or stays stopped. */
  | { type: "payout-answered"; bot: string; arrived: boolean }
  | { type: "job"; bot: string; job: JobId }
  | { type: "say"; bot: string; text: string }
  | { type: "quick"; target: string; bots: readonly string[]; action: ActionId }
  | { type: "link" }
  | { type: "approve"; account: string }
  | { type: "decline"; account: string }
  | { type: "take-back"; invite: string }
  /** What an admin does about a person, and who may use a bot. */
  | { type: "people"; step: PeopleAction }
  | { type: "first-run"; server: ServerId }
  /** D3: what a bot does, changed; `phrase` for the timeline, `from` when another bot's was taken. */
  | { type: "set-up"; bot: string; own: JobSetup; plan: Plan; phrase?: string; from?: string }
  /** D3: takes back that it was set up like another bot. */
  | { type: "set-up-back"; bot: string }
  /** D3: "Do it now". */
  | { type: "now"; bot: string; task: string }
  /** A person moves a stack by hand; what lies in the other slot comes back. */
  | { type: "move-stack"; bot: string; from: number; to: number }
  /** D4: the same, sent to the bot and answered. */
  | ({ type: "move-item"; bot: string } & Pick<Move, "from" | "to">)
  /** D4: the bar makes something happen to what's told of a bot. */
  | { type: "make-fact"; what: MadeFact; bot: string }
  /** D6: the first run, and what belongs to this PC. */
  | { type: "setup"; step: SetupAction }
  /** D5: what the chat's lines are, and what a person set for themself in it. */
  | { type: "chat"; step: ChatAction }
  /** D7: the live view, playing as the bot, and giving it back. */
  | { type: "view"; step: ViewAction }
  /** D8: an account's edition, and what happens to a Bedrock bot. */
  | { type: "bedrock"; step: BedrockAction }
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
    case "start": {
      // D8-1: its other edition is online on the same server, so the person is asked first.
      if (world.bedrock !== null && asksFirst(world, action.bot)) {
        return { ...world, bedrock: { ...world.bedrock, asks: action.bot } };
      }
      const next = setUp(started(world, action.bot), { do: "started", bot: action.bot });
      // D6: pressed while its account waits for an admin, it begins by itself after that.
      return isPending(world, action.bot)
        ? happened(
            withBot(next, action.bot, (bot) => ({ ...bot, state: "approval", since: world.clock })),
            {
              kind: "bot",
              phrase: `pressed Start for ${action.bot}, which waits for approval`,
              bot: action.bot,
            },
          )
        : happened(withBot(next, action.bot, startsAgain(world)), {
            kind: "bot",
            phrase: `started ${action.bot}`,
            bot: action.bot,
          });
    }
    case "bot-is": {
      const next = withBot(world, action.bot, (bot) => ({ ...bot, ...action.change }));
      return action.phrase === undefined
        ? next
        : happened(next, {
            kind: action.byItself === true ? "connection" : "bot",
            phrase: action.phrase,
            bot: action.bot,
            byItself: action.byItself === true,
          });
    }
    case "restart": {
      const { world: over, whose } = gameOver(world, action.bot);
      return happened(
        withBot(stoppedGame(over, action.bot, "restarted"), action.bot, startsAgain(world)),
        {
          kind: "bot",
          phrase: `restarted ${action.bot}${whose === null ? "" : `, which ended ${whose} game`}`,
          bot: action.bot,
        },
      );
    }
    case "stop": {
      // D6: with somebody playing as it, that ends their game, and the audit log says whose.
      const { world: over, whose } = gameOver(world, action.bot);
      const next = stoppedGame(over, action.bot);
      return happened(
        withBot(next, action.bot, (bot) => ({
          ...noLongerWaits(bot),
          state: "stopping",
          settlesAt: world.clock + SETTLES * world.speed,
        })),
        {
          kind: "bot",
          phrase: `stopped ${action.bot}${whose === null ? "" : `, which ended ${whose} game`}`,
          bot: action.bot,
        },
      );
    }
    case "make-server":
      return madeToServer(world, action.what);
    case "correct":
      return corrected(world, action.server, action.key, action.text);
    case "take-back-correction":
      return takenBack(world, action.server, action.key);
    case "decide":
      return decided(world, action.server, action.key, action.takes);
    case "suggest-command":
      return commandSuggested(world, action.server, action.key, action.text);
    case "take-command":
      return commandTaken(world, action.key, action.bots);
    case "take-back-suggestion":
      return commandTakenBack(world, action.server, action.key);
    case "leave-command":
      return commandLeft(world, action.key, action.bot);
    case "add-reply":
      return replyAdded(world, action);
    case "decline-reply":
      return replyDeclined(world, action);
    case "keep-preset":
      return kept(world, action.preset);
    case "delete-preset":
      return deleted(world, action.id);
    case "share-preset":
      return shared(world, action.id, action.on);
    case "pick-preset":
      return picked(world, action.bot, action.id);
    case "answer-change":
      return answered(world, action.bot, action.takes);
    case "keep-deleted":
      return stays(world, action.bot);
    case "own-deleted":
      return madeOwn(world, action.bot, action.id);
    case "take-over":
      return tookOver(world, action.id, action.key, action.takes);
    case "look-sidebar":
      return sidebarLooked(world, action.bot);
    case "look-menu":
      return menuLooked(world, action.bot, action.command);
    case "look-over":
      return lookOver(world);
    case "payout-answered":
      return payoutAnswered(world, action.bot, action.arrived);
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
      return saidInRoom(
        chatted(world, (bot) => bot.name === action.bot, [{ from: action.bot, text: action.text }]),
        action.bot,
        action.text,
      );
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
        },
        { kind: "account", phrase: `${verb} ${approval.by}'s account ${approval.name}`, bot: null },
      );
    }
    case "said-so":
      return happened(world, { kind: action.kind, phrase: action.phrase, bot: null });
    case "machine-off":
      return happened(world, {
        kind: "agent",
        phrase: `switched ${action.machine} off for good`,
        bot: null,
      });
    case "take-back":
      return happened(
        { ...world, invites: world.invites.filter((invite) => invite.id !== action.invite) },
        { kind: "people", phrase: "took back an invite", bot: null },
      );
    case "people":
      return peopleDone(world, action.step);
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
    case "move-item":
      return sendMove(world, action.bot, action);
    case "make-fact": {
      const next = madeFact(world, action.what, action.bot);
      const isLost = next.facts?.lostSince != null;
      // D7: whoever plays then loses the bot, and is told once the fleet's server is there again.
      return isLost === (world.facts?.lostSince != null) ? next : fleetTurned(next, isLost);
    }
    case "setup":
      return setUp(world, action.step);
    case "bedrock": {
      const next = bedrockDone(world, action.step);
      return action.step.do === "start-anyway"
        ? reduce(next, { type: "start", bot: action.step.bot })
        : next;
    }
    case "chat":
      return chatDone(world, action.step);
    case "view": {
      const { step } = action;
      // The minute in the background passes at once.
      const isMinute = step.do === "make" && step.what === "background";
      return viewDone(isMinute ? skipped(world, 60) : world, step);
    }
    case "show":
      return shown(world, action.what, action.bot);
  }
}

/** A bot that somebody starts, from `world`'s clock on, whatever it had stopped for. */
const startsAgain =
  ({ clock, speed }: World) =>
  ({ endedBy: _why, hitch: _hitch, ...bot }: Bot): Bot => ({
    ...bot,
    state: "starting",
    settlesAt: clock + SETTLES * speed,
  });

/** Where a quick action's progress is kept: by what it was started for, a bot or all of them. */
export function runningKey(target: string, action: ActionId): string {
  return `${target} ${action}`;
}

const EDITIONS: Record<Edition, string> = { java: "Java", bedrock: "Bedrock" };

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

/**
 * What waits for the person themselves: accounts to sign in again, links to approve, and in D9 answers to
 * a payout that somebody suggests for a preset they may change.
 */
export function waitingFor(world: World): { accounts: number; servers: number; admin: number } {
  return {
    accounts: world.accounts.filter((account) => account.state === "sign-in").length,
    servers: repliesWaiting(world),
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

/** What the app asks of a bot, and so what nobody may ask while somebody plays as it (D7). */
const OF_A_BOT: ReadonlySet<Action["type"]> = new Set([
  "again",
  "start",
  "stop",
  "restart",
  "take-command",
  "leave-command",
  "pick-preset",
  "answer-change",
  "keep-deleted",
  "own-deleted",
  "job",
  "say",
  "quick",
  "set-up",
  "set-up-back",
  "now",
  "move-stack",
  "move-item",
]);
/** Told on the page, for `check-d7.mjs`: it presses everything while somebody plays and reads what got through. */
function noteAsked({ type }: Action) {
  if (OF_A_BOT.has(type)) {
    const { dataset } = document.documentElement;
    dataset.asked = `${dataset.asked ?? ""} ${type}`.trim();
  }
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
  const act = useCallback(
    (action: Action) => {
      noteAsked(action);
      step({ at, action });
    },
    [at],
  );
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
