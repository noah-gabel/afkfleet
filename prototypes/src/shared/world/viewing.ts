// D7's part of the world: how the live view is doing, the person's own game while they play as the bot, and
// what came of it. The game is pretended, from a panel of the prototype's own, and really changes the made-up
// world: where the bot stands, what it carries, whether it lives. All times here are real seconds
// (`life.now`), whatever the clock's speed.
import { planOfJobs } from "../../d3/a/plan";
import { farmHeight } from "../../d7/land/land";
import { happened, withBot } from "./change";
import { countOf, without } from "./items";
import { kicked } from "./life";
import { isTyped, lessWords, typedNow, withGame } from "./played";
import { FARM_WORLD, hereOf, inLobby, isOnSpot, putBack } from "./post";
import { type GameRun, isAwaited, JOINS, NO_ROOM, noLongerWaits, setUp, withSetup } from "./setup";
import { askedNow, jobDoing, withPlan } from "./turns";
import type { BotTurns, Spot, Task } from "./turnTypes";
import type { Bot, World } from "./types";
import type {
  Busy,
  GameStep,
  HowOver,
  MadeView,
  ViewAction,
  ViewRules,
  ViewWorld,
  Walk,
} from "./viewTypes";

export type {
  GameStep,
  HowOver,
  MadeView,
  Over,
  Play,
  ViewAction,
  ViewRules,
  ViewWorld,
} from "./viewTypes";

/** The bot the topic is about, and what its job needs in its first slot. */
export const PLAYED = "BerryBot";
const TOOL = "Sweet berries";
/** What the person's Minecraft is signed in with: the app knows the name it joined with, and no more. */
export const GAME_NAME = "Robin_2";
/** Who does something as somebody else. */
const OTHER = "sam";
const OWNER = "alex";
const MEMBER = "kim";
/** What the server writes when it lets the bot in no more. */
export const BAN_SAYS = "Automated play isn't allowed here.";

export const RULES: ViewRules = {
  walks: false,
  asksAfter: 10,
  isSpotless: false,
  paysAnywhere: false,
  remindsAfterAnHour: false,
  tellsChanges: false,
  isBedrockOut: true,
};

/** Whether `bot` is one that has no live view in this version and can't be played as (T-9). */
export const isNotYet = ({ edition }: Pick<Bot, "edition">, view: ViewWorld | null): boolean =>
  view?.rules.isBedrockOut === true && edition === "bedrock";
export const NOT_PLAYED = "A Bedrock bot can't be played as in this version";
/** What happens to a bot whether it has them or not; the rest is about a picture or a game. */
const HAPPENS_ANYWAY: ReadonlySet<string> = new Set<MadeView>([
  "changes",
  "no-place",
  "a-place",
  "passing",
  "login",
  "ban",
  "payout-due",
  "right-view",
  "right-gone",
  "right-back",
]);
/** Whether `what` ever happens to the bot as it is; what it waits for now is `cannotMakeView`'s. */
export function comesUp(world: World, what: string): boolean {
  const bot = botOf(world) ?? world.view?.unshared;
  return bot == null || !isNotYet(bot, world.view) || HAPPENS_ANYWAY.has(what);
}

export const freshView = (): ViewWorld => ({
  behindUntil: null,
  fullUntil: null,
  isElsewhere: false,
  changingUntil: null,
  isOld: false,
  backAt: null,
  silentSince: null,
  lost: { times: 0, isForGood: false },
  openSince: null,
  touchedAt: 0,
  asksSince: null,
  isStopped: false,
  isAlone: false,
  playerSince: null,
  mobSince: null,
  hiddenSince: null,
  odd: [],
  walk: null,
  isAtSpawn: false,
  joining: null,
  nextWaits: null,
  joins: 0,
  play: null,
  over: null,
  shows: null,
  closing: null,
  kept: null,
  unshared: null,
  oldSpot: null,
  played: [],
  typed: 0,
  before: null,
  rules: RULES,
});

/** How long each lasts, in real seconds. */
const LASTS = {
  behind: 9,
  full: 25,
  changing: 2.5,
  /** Longer than the ten seconds after which it's said. */
  silent: 22,
  /** In the lobby, when the server puts it there. */
  lobby: 20,
  /** Until a connection that says nothing is given up. */
  stall: 5,
  player: 90,
  mob: 60,
  /** How long it's asked whether somebody's there. */
  asks: 30,
  /** How long a new spot can be taken back. */
  undo: 120,
  /** The rest of a sale, and the most a payout is waited for. */
  sale: 3,
  payout: 20,
};
export const LAGS_FOR = LASTS.behind;
const AWAY = 40;
const DEEP = 20;
/** As fast as a player walks, in blocks a second. */
const PACE = 4.3;
/** A bot finds its way back only where it isn't far. */
const WALKS_BACK = 64;
const HOUR = 3_600;

const withView = (world: World, change: Partial<ViewWorld>): World =>
  world.view === null ? world : { ...world, view: { ...world.view, ...change } };

const withTurns = (world: World, change: (turns: BotTurns) => BotTurns): World =>
  withBot(world, PLAYED, (bot) =>
    bot.turns === null ? bot : { ...bot, turns: change(bot.turns) },
  );

const botOf = (world: World): Bot | undefined => world.bots.find(({ name }) => name === PLAYED);

/** How far `bot` is from its spot in whole blocks: over the ground, and under it (or over it, below 0). */
export function offOf({ turns }: Pick<Bot, "turns">): { flat: number; down: number } {
  const post = turns?.plan.post;
  if (turns === null || post === undefined) {
    return { flat: 0, down: 0 };
  }
  const { spot } = hereOf(turns, post.block);
  return {
    flat: Math.round(Math.hypot(spot.x - post.spot.x, spot.z - post.spot.z)),
    down: Math.round(post.spot.y - spot.y),
  };
}

/** Whether it's in the hole of the pretended game's. */
const isInHole = (bot: Bot): boolean =>
  bot.turns?.world === FARM_WORLD && bot.turns.at.y < farmHeight(bot.turns.at.x, bot.turns.at.z);

/**
 * How a bot is that somebody has given back: where, and whether its job can go on. `none`: its job has no spot,
 * so it goes on anywhere.
 */
export type After = "spot" | "none" | "walking" | "off" | "world" | "tool" | "gone" | "stopped";

export function afterOf(bot: Bot, view: ViewWorld): After {
  const { turns } = bot;
  if (bot.state !== "online" || turns === null) {
    return bot.state === "stopped" || bot.state === "stopping" ? "stopped" : "gone";
  }
  const { post } = turns.plan;
  if (post === undefined) {
    return turns.lacks === undefined ? "none" : "tool";
  }
  if (turns.world !== post.world) {
    return "world";
  }
  if (view.walk?.isHome === true) {
    return "walking";
  }
  if (!isOnSpot(turns)) {
    return "off";
  }
  return turns.lacks === undefined ? "spot" : "tool";
}

/**
 * Whether where `bot` stands may be offered as its spot: in its own world, with its tool, and never where the
 * server brought it back to life, which nobody has chosen (D3-10).
 */
export const offersHere = (bot: Bot, view: ViewWorld | null): boolean =>
  view === null ||
  (afterOf(bot, view) === "off" && !view.isAtSpawn && bot.turns?.lacks === undefined);

/** The payout that comes by itself, if its job has one. */
const payoutOf = (turns: BotTurns | null | undefined): Task | undefined =>
  turns?.plan.tasks.find(({ kind, when }) => kind === "payout" && when.at !== "asked");

/** Whether its payout's time has come and it wasn't made yet. */
function isPayoutDue({ turns, balance }: Bot, clock: number): boolean {
  const task = payoutOf(turns);
  if (turns === null || task === undefined) {
    return false;
  }
  return task.when.at === "level"
    ? balance > task.when.value
    : (turns.due[task.key] ?? Number.POSITIVE_INFINITY) <= clock;
}

/** Whether a payout waits until the bot is back in its world. */
export const isPayoutWaiting = (bot: Bot, clock: number): boolean =>
  bot.turns !== null &&
  bot.turns.paysAnywhere !== true &&
  bot.turns.world !== (bot.turns.plan.post?.world ?? bot.turns.world) &&
  isPayoutDue(bot, clock);

/** Where the bot is on its way at `now`. */
export function walkedTo({ from, to, since, takes }: Walk, now: number): Spot {
  const part = Math.min(1, Math.max(0, (now - since) / takes));
  const between = (one: number, other: number) => one + (other - one) * part;
  const [x, z] = [between(from.x, to.x), between(from.z, to.z)];
  return { x, y: farmHeight(x, z) + 1, z };
}

/** Why `what` can't be done in the pretended game now; null if it can. */
export function cannotPlay(world: World, what: GameStep): string | null {
  const { view, setup } = world;
  const bot = botOf(world);
  if (view === null || setup === null) {
    return "Only in D7";
  }
  if (bot === undefined) {
    return `Nobody shares ${PLAYED} with you now`;
  }
  if (isNotYet(bot, view)) {
    return NOT_PLAYED;
  }
  if (view.kept !== null) {
    return `It's ${view.kept.whose}'s game. Set “Your right” back to go on with it`;
  }
  if (what === "joins") {
    return !isAwaited(setup.game)
      ? "Press “Play as this bot” in the app first"
      : view.joining === null
        ? bot.state === "online"
          ? null
          : `${PLAYED} isn't online`
        : `It's at the door, and waits for the ${view.joining.what}`;
  }
  if (view.play === null) {
    return "Only while you play";
  }
  if (view.play.isLost) {
    return "The fleet's server can't be reached";
  }
  if (view.play.stalledAt !== null) {
    return "The connection has stalled";
  }
  const isInLobby = bot.turns?.world !== FARM_WORLD;
  switch (what) {
    case "respawn":
      return view.play.isDead ? null : "It lives";
    case "leave":
    case "stall":
      return null;
    default:
  }
  if (view.play.isDead) {
    return "It's dead: respawn, or leave the game";
  }
  switch (what) {
    case "walk":
      return isInLobby
        ? "Only in the farm world"
        : isInHole(bot)
          ? "You're in the hole"
          : bot.turns?.away != null
            ? "You're away already"
            : null;
    case "fall":
      return isInLobby ? "Only in the farm world" : isInHole(bot) ? "You're in it" : null;
    case "walk-back":
      return bot.turns?.away == null ? "It is where it stood" : null;
    case "lobby":
      return isInLobby ? "You're in the lobby" : null;
    case "empty":
      return bot.slots[0]?.name === TOOL ? null : "There are none in it";
    default:
      return null;
  }
}

/** Why `what` can't be made to happen now; null if it can. */
export function cannotMakeView(world: World, what: MadeView): string | null {
  const { view, setup, life } = world;
  const bot = botOf(world);
  if (view === null || setup === null) {
    return "Only in D7";
  }
  if (!comesUp(world, what)) {
    return "A Bedrock bot has neither in this version";
  }
  if (what === "right-back") {
    return view.unshared === null ? `${PLAYED} is shared with you` : null;
  }
  if (bot === undefined) {
    return `Nobody shares ${PLAYED} with you now`;
  }
  const isOn = bot.state === "online" || bot.state === "taken";
  const isFree = bot.state === "online" ? null : `${PLAYED} has to be online, with nobody playing`;
  const isThere = (since: number | null) => (since === null ? null : "One is there");
  const isAwaitedNow = isAwaited(setup.game) && view.kept === null;
  switch (what) {
    case "mouse-goes":
      return view.isAlone ? "It has gone" : null;
    case "mouse-comes":
      return view.isAlone ? null : "It's there";
    case "player":
      return isThere(view.playerSince);
    case "hidden-player":
      return isThere(view.hiddenSince);
    case "mob":
      return isThere(view.mobSince);
    case "odd-words":
      return view.odd.includes("words") ? "One is there" : null;
    case "odd-long":
      return view.odd.includes("long") ? "One is there" : null;
    case "odd-crowd":
      return view.odd.includes("crowd") ? "They're there" : null;
    case "odd-gone":
      return view.odd.length === 0 ? "None is there" : null;
    case "behind":
      return view.behindUntil !== null && life.now < view.behindUntil ? "It is" : null;
    case "silent":
      return view.silentSince === null ? null : "It is";
    case "lost":
    case "lost-for-good":
      return view.openSince === null ? "Only while a live view is open" : null;
    case "untouched":
      return view.openSince === null
        ? "Only while a live view is open"
        : view.asksSince !== null || view.isStopped
          ? "It is so"
          : null;
    case "full":
      return view.fullUntil !== null && life.now < view.fullUntil ? "It is" : null;
    case "elsewhere":
      return view.isElsewhere ? "It is" : null;
    case "old":
      return view.isOld ? "It is" : null;
    case "new":
      return view.isOld ? null : "It isn't too old";
    case "no-place":
      return isFree;
    case "a-place":
      return bot.noRoom === true ? null : "It doesn't wait for one";
    case "changes":
      return !isOn
        ? `${PLAYED} isn't online`
        : bot.turns?.world === FARM_WORLD
          ? null
          : "It's in the lobby, and comes back by itself";
    case "in-a-sale":
    case "in-a-payout":
      return view.play === null ? null : "Only before you play";
    case "faster":
      return isAwaitedNow ? null : "Only while your Minecraft is on its way";
    case "held":
      return isFree;
    case "held-over":
      return bot.playedBy === OTHER ? null : `Only while ${OTHER} plays`;
    case "taken":
    case "closes":
    case "updates":
      return view.play === null || view.kept !== null
        ? "Only while you play"
        : view.play.isLost
          ? "The fleet's server can't be reached"
          : null;
    case "passing":
    case "login":
    case "ban":
      return isOn ? null : `${PLAYED} isn't online`;
    case "payout-due":
      return payoutOf(bot.turns) === undefined
        ? "Its job has no payout"
        : isPayoutDue(bot, world.clock)
          ? "One is due"
          : null;
    case "right-view":
    case "right-gone":
      return bot.sharedBy === null
        ? `It's your own bot. Set “Your right” to “Manage (a friend)”`
        : null;
    case "background":
    case "version":
      return null;
  }
}

/** What the person's own Minecraft shows as its game is ended from outside. The server's own words are quoted. */
function shownInTheirs(how: HowOver, by: string | null, bot: Bot): string | null {
  const { name } = bot;
  const owner = bot.sharedBy ?? OWNER;
  switch (how) {
    case "given":
    case "died":
      return null;
    case "not-mine":
      return `You gave ${name} back.`;
    case "taken":
      return by === owner ? `${by} took ${name} back.` : `${by} ended your game as ${name}.`;
    case "stalled":
      return `The connection to afkfleet has timed out. ${name} was given back.`;
    case "passing":
      return "HugoSMP: “Server is restarting”";
    case "login":
      return "HugoSMP: “You logged in from another location”";
    case "ban":
      return `HugoSMP: “${BAN_SAYS}”`;
    case "stopped":
      return `${name} was stopped.`;
    case "restarted":
      return `${name} was restarted.`;
    case "right":
      return `Your right to play as ${name} was taken away.`;
    case "fleet":
      return `afkfleet's server can't be reached. ${name} was given back.`;
    case "closed":
      return `afkfleet was closed. ${name} was given back.`;
    case "updated":
      return `afkfleet was updated. ${name} was given back.`;
    case "faster":
      return `${by} began to play as ${name} a moment before you.`;
  }
}

/** The game's bot is in the hands of nobody again, and that's told as `how`. */
function gameEnds(world: World, how: HowOver, by: string | null = null): World {
  const { view, setup } = world;
  const bot = botOf(world);
  if (view === null || view.play === null || setup === null || bot === undefined) {
    return world;
  }
  let next: World = {
    ...world,
    setup: { ...setup, game: view.kept === null ? null : setup.game },
    view: {
      ...view,
      play: null,
      kept: null,
      closing: null,
      over: { how, by, at: world.life.now, whose: view.play.whose, readBy: [] },
      shows: shownInTheirs(how, by, bot),
      // It counts as where the walk led from its first step, so it's also seen there.
      walk: null,
    },
  };
  next = withBot(next, PLAYED, ({ playedBy: _by, isCut: _cut, ...one }) =>
    one.state === "taken" ? { ...one, state: "online", since: world.clock } : one,
  );
  if (view.play.isDead) {
    // Left at the death screen it comes back to life by itself, where the server lets everybody begin (S1).
    next = atSpawn(next);
  }
  return checkedTool(rested(homewards(next)));
}

/** Left away from its spot its job rests at once: no line may say for a moment that it goes on. */
function rested(world: World): World {
  const bot = botOf(world);
  const turns = bot?.turns;
  return bot?.state !== "online" || turns == null || turns.offAt !== null || isOnSpot(turns)
    ? world
    : happened(
        withTurns(world, (run) => ({ ...run, offAt: world.clock, goesOnAt: null })),
        {
          kind: "bot",
          phrase: "paused its job: it isn't on its spot",
          bot: PLAYED,
          byItself: true,
        },
      );
}

/** With the switch on, a bot that isn't far from its spot goes back to it by itself. */
function homewards(world: World): World {
  const { view } = world;
  const turns = botOf(world)?.turns;
  const post = turns?.plan.post;
  if (
    view === null ||
    !view.rules.walks ||
    turns == null ||
    post === undefined ||
    turns.away === null
  ) {
    return world;
  }
  const { at, away } = turns;
  const far = Math.hypot(at.x - away.at.x, at.z - away.at.z);
  return turns.world !== post.world || away.world !== post.world || far > WALKS_BACK || far < 1
    ? world
    : withView(world, {
        walk: { from: at, to: away.at, since: world.life.now, takes: far / PACE, isHome: true },
      });
}

const atSpawn = (world: World): World => {
  const next = withTurns(world, (turns) => ({
    ...turns,
    away: turns.away ?? { world: turns.world, at: turns.at, backAt: null },
    world: FARM_WORLD,
    at: { x: 0.5, y: farmHeight(0, 0) + 1, z: 0.5 },
  }));
  return withView(
    withBot(next, PLAYED, (bot) => ({ ...bot, health: 20, hunger: 20 })),
    { walk: null, isAtSpawn: true },
  );
};

/** Its job can't go on without its berries in the first slot, and goes on by itself once they're there. */
function checkedTool(world: World): World {
  const bot = botOf(world);
  if (world.view === null || bot === undefined || bot.turns === null) {
    return world;
  }
  // A job that only stands there needs nothing in its hand.
  const isThere = bot.slots[0]?.name === TOOL || bot.turns.plan.main.kind === "stand";
  const { lacks, ...turns } = bot.turns;
  if (isThere) {
    return lacks === undefined
      ? world
      : happened(
          withBot(world, PLAYED, (one) => ({ ...one, turns })),
          {
            kind: "bot",
            phrase: "goes on with its job: sweet berries are in its first slot again",
            bot: PLAYED,
            byItself: true,
          },
        );
  }
  return lacks !== undefined || bot.state !== "online"
    ? world
    : withTurns(world, (now) => ({ ...now, turn: null, lacks: TOOL }));
}

/** The person walks from where the bot is to `to`: it counts as there at once, and is seen on the way. */
function walks(world: World, to: Spot): World {
  const from = botOf(world)?.turns?.at;
  return from === undefined
    ? world
    : withView(world, {
        walk: {
          from,
          to,
          since: world.life.now,
          takes: Math.max(0.1, Math.hypot(to.x - from.x, to.z - from.z) / PACE),
          isHome: false,
        },
      });
}

/** What the job is in the middle of, if a game that's there now has to wait for it. */
function busyWith(world: World): Busy | null {
  const { view } = world;
  const bot = botOf(world);
  if (view === null || bot === undefined || bot.turns === null) {
    return null;
  }
  if (view.nextWaits !== null) {
    return view.nextWaits;
  }
  if (bot.turns.turn?.kind === "payout") {
    return "payout";
  }
  // One time in two, and only where it's really selling.
  const { offAt, fault, held, lacks } = bot.turns;
  const sells = offAt === null && fault === null && held === null && lacks === undefined;
  return sells && view.joins % 2 === 0 && jobDoing(bot.turns.plan) === "Selling" ? "sale" : null;
}

/** The person's game is there: it joins, or waits at the door for as long as the job needs. */
function comes(world: World): World {
  const { view, setup } = world;
  if (view === null || setup === null) {
    return world;
  }
  const busy = setup.end === "works" ? busyWith(world) : null;
  if (busy === null) {
    return joins(world);
  }
  const key = payoutOf(botOf(world)?.turns)?.key;
  const isPaying = botOf(world)?.turns?.turn?.kind === "payout";
  return withView(
    busy === "payout" && !isPaying && key !== undefined
      ? withTurns(world, (turns) => askedNow(turns, key))
      : world,
    { joining: { what: busy, since: world.life.now }, nextWaits: null },
  );
}

/** Whether what the game at the door waits for is over. */
function isDoor(world: World): boolean {
  const { joining } = world.view ?? {};
  const turns = botOf(world)?.turns;
  if (joining == null) {
    return false;
  }
  const waited = world.life.now - joining.since;
  if (joining.what === "sale") {
    return waited >= LASTS.sale;
  }
  const isPaying =
    turns?.turn?.kind === "payout" ||
    turns?.waiting.some(({ key }) => key === payoutOf(turns)?.key) === true;
  return waited >= LASTS.payout || (waited >= 1 && !isPaying);
}

/** The person's game has joined, and they have the bot; or it can't, and that's said. */
function joins(world: World): World {
  const { view, setup } = world;
  if (view === null || setup === null) {
    return world;
  }
  const turns = botOf(world)?.turns;
  const next = setUp(withView(world, { joining: null }), { do: "end", is: setup.end });
  if (next.setup?.game?.state !== "playing") {
    return next;
  }
  // Somebody who was near stays near. A walk back ends where it had got to.
  const walk = view.walk;
  const at = walk === null ? null : walkedTo(walk, world.life.now);
  return withView(at === null ? next : withTurns(next, (now) => ({ ...now, at })), {
    walk: null,
    over: null,
    oldSpot: null,
    shows: null,
    joins: view.joins + 1,
    typed: 0,
    play: {
      since: world.clock,
      whose: world.me,
      doing: turns == null ? "" : jobDoing(turns.plan),
      // The sale it waited for is the last one.
      soldAt: view.joining?.what === "sale" ? world.clock : (turns?.soldAt ?? null),
      stalledAt: null,
      isDead: false,
      isLost: false,
    },
  });
}

function played(world: World, what: GameStep): World {
  const { view, setup } = world;
  if (view === null || setup === null || cannotPlay(world, what) !== null) {
    return world;
  }
  const turns = botOf(world)?.turns;
  switch (what) {
    case "joins":
      return comes(world);
    case "walk": {
      if (turns == null) {
        return world;
      }
      const to = { ...turns.at, z: turns.at.z + AWAY };
      return withTurns(withView(walks(world, to), { isAtSpawn: false }), (now) => ({
        ...now,
        away: now.away ?? { world: now.world, at: now.at, backAt: null },
        at: { ...to, y: farmHeight(to.x, to.z) + 1 },
      }));
    }
    case "fall":
      return withTurns(withView(world, { walk: null, isAtSpawn: false }), (now) => ({
        ...now,
        away: now.away ?? { world: now.world, at: now.at, backAt: null },
        at: { ...now.at, y: now.at.y - DEEP },
      }));
    case "walk-back": {
      const { away } = turns ?? {};
      if (away == null) {
        return world;
      }
      const isNear =
        turns?.world === away.world &&
        Math.hypot(turns.at.x - away.at.x, turns.at.z - away.at.z) <= 200;
      return withView(
        withTurns(isNear ? walks(world, away.at) : withView(world, { walk: null }), putBack),
        { isAtSpawn: false },
      );
    }
    case "lobby":
      return withView(
        withTurns(world, (now) => {
          const { away, ...there } = inLobby(now, 0);
          // Nobody brings it back: it's in the lobby because a person went there.
          return { ...there, away: away === null ? null : { ...away, backAt: null } };
        }),
        { walk: null, isAtSpawn: false },
      );
    case "empty":
      // Into the chest beside it.
      return withBot(world, PLAYED, (bot) => ({
        ...bot,
        slots: bot.slots.map((slot, at) => (at === 0 ? null : slot)),
      }));
    case "die":
      return withView(
        withBot(world, PLAYED, (bot) => ({ ...bot, health: 0 })),
        { play: view.play === null ? null : { ...view.play, isDead: true }, walk: null },
      );
    case "respawn":
      return withView(atSpawn(world), {
        play: view.play === null ? null : { ...view.play, isDead: false },
      });
    case "leave":
      return givenBack(world, "given", `left the game and gave ${PLAYED} back`);
    case "stall":
      return withView(world, {
        play: view.play === null ? null : { ...view.play, stalledAt: world.life.now },
      });
  }
}

/** The person has given the bot back, one way or the other. */
const givenBack = (
  world: World,
  how: "given" | "not-mine" | "closed" | "updated",
  phrase: string,
) =>
  happened(gameEnds(world, how === "given" && world.view?.play?.isDead === true ? "died" : how), {
    kind: "bot",
    phrase,
    bot: PLAYED,
  });

/** What sam did with the bot's things while he had it: a stack is gone, and some bread is eaten. */
const usedUp = (world: World): World =>
  withBot(world, PLAYED, (bot) => ({
    ...bot,
    slots: without(
      without(bot.slots, TOOL, countOf(bot.slots.slice(9), TOOL) >= 64 ? 64 : 0),
      "Bread",
      4,
    ),
  }));

/** Somebody else plays as the bot, and the person's own game, if one was on its way, comes too late. */
function othersBegin(world: World): World {
  const { setup, view } = world;
  const bot = botOf(world);
  if (setup === null || view === null || bot === undefined) {
    return world;
  }
  const isLate = isAwaited(setup.game) && view.kept === null;
  const next = setUp(isLate ? withSetup(world, { game: null }) : world, {
    do: "held",
    bot: PLAYED,
    by: OTHER,
  });
  return withView(next, {
    walk: null,
    joining: null,
    typed: 0,
    before: { balance: bot.balance, slots: bot.slots },
    over: isLate
      ? {
          how: "faster",
          by: OTHER,
          at: world.life.now,
          whose: world.me,
          readBy: [],
        }
      : null,
    shows: isLate ? shownInTheirs("faster", OTHER, bot) : null,
  });
}

/** Somebody else's game as the bot is over, whoever ended it: where the panel says so, what's missing is told. */
export function othersEnd(world: World): World {
  const { view } = world;
  if (view === null || view.before === null) {
    return world;
  }
  const next = withView(usedUp(world), { before: null });
  const bot = botOf(next);
  const less = bot === undefined ? null : lessWords(view.before.slots, bot.slots);
  return checkedTool(
    view.rules.tellsChanges && less !== null
      ? happened(next, {
          kind: "bot",
          phrase: `has ${less} than before ${OTHER} played`,
          bot: PLAYED,
          byItself: true,
        })
      : next,
  );
}

/** The bot is out of its server, and only a person's Start brings it back. */
const staysOut = (world: World, why: "login" | "ban", phrase: string): World =>
  happened(
    withBot(world, PLAYED, (bot) => ({
      ...bot,
      state: "stopped",
      since: world.clock,
      endedBy: why,
    })),
    { kind: "connection", phrase, bot: PLAYED, byItself: true },
  );

function kickedOut(world: World, how: "passing" | "login" | "ban"): World {
  const mine = world.view?.play != null;
  let next = mine ? gameEnds(world, how) : world;
  if (botOf(next)?.state === "taken") {
    next = othersEnd(setUp(next, { do: "held", bot: PLAYED, by: null }));
  }
  switch (how) {
    case "passing":
      return kicked(next, PLAYED, "was disconnected: HugoSMP restarted");
    case "login":
      return staysOut(next, how, "was disconnected: somebody joined with its account");
    case "ban":
      return staysOut(next, how, `was refused by HugoSMP: “${BAN_SAYS}”`);
  }
}

/** The person's right on the bot is lowered to View, or nobody shares it with them any more. */
function rightTaken(world: World, isGone: boolean): World {
  const { view } = world;
  const owner = botOf(world)?.sharedBy ?? OWNER;
  if (view === null) {
    return world;
  }
  const mine = view.play !== null && view.kept === null;
  let next = happened(mine ? gameEnds(world, "right", owner) : world, {
    kind: "access",
    phrase: isGone
      ? `stopped sharing ${PLAYED} with ${world.me}`
      : `gave ${world.me} View on ${PLAYED} instead of more`,
    bot: PLAYED,
    who: owner,
  });
  const late = next.setup?.game;
  if (late != null && late.bot === PLAYED && next.view?.kept === null) {
    next = withView(withSetup(next, { game: null }), { joining: null });
  }
  const bot = botOf(next);
  return !isGone || bot === undefined
    ? next
    : withView(
        { ...next, bots: next.bots.filter(({ name }) => name !== PLAYED) },
        { unshared: bot, openSince: null },
      );
}

/** The bot is shared with the person again, where it stood among the others. */
function sharedAgain(world: World): World {
  const bot = world.view?.unshared;
  return bot == null
    ? world
    : withView({ ...world, bots: [bot, ...world.bots] }, { unshared: null, over: null });
}

function madeToView(world: World, what: MadeView): World {
  const { view, setup } = world;
  const { now } = world.life;
  const bot = botOf(world);
  if (view === null || setup === null || cannotMakeView(world, what) !== null) {
    return world;
  }
  switch (what) {
    case "mouse-goes":
      return withView(world, { isAlone: true });
    case "mouse-comes":
      return withView(world, { isAlone: false });
    case "player":
      return withView(world, { playerSince: now });
    case "hidden-player":
      return withView(world, { hiddenSince: now });
    case "mob":
      return withView(world, { mobSince: now });
    case "odd-words":
      return withView(world, { odd: [...view.odd, "words"] });
    case "odd-long":
      return withView(world, { odd: [...view.odd, "long"] });
    case "odd-crowd":
      return withView(world, { odd: [...view.odd, "crowd"] });
    case "odd-gone":
      return withView(world, { odd: [] });
    case "behind":
      return withView(world, { behindUntil: now + LASTS.behind });
    case "silent":
      return withView(world, { silentSince: now });
    case "lost":
    case "lost-for-good":
      return withView(world, {
        lost: { times: view.lost.times + 1, isForGood: what === "lost-for-good" },
      });
    case "untouched":
      return withView(world, { asksSince: now });
    case "full":
      return withView(world, { fullUntil: now + LASTS.full });
    case "elsewhere":
      return withView(world, { isElsewhere: true });
    case "old":
      return withView(world, { isOld: true });
    case "new":
      return withView(world, { isOld: false });
    case "no-place":
      return withBot(world, PLAYED, (bot) => ({
        ...bot,
        state: "waiting",
        since: world.clock,
        noRoom: true,
        problem: NO_ROOM,
      }));
    case "a-place":
      return withBot(world, PLAYED, (bot) => ({
        ...noLongerWaits(bot),
        state: "starting",
        since: world.clock,
        settlesAt: world.clock + JOINS * world.speed,
      }));
    case "changes":
      return withView(
        withTurns(world, (turns) => inLobby(turns, world.clock + LASTS.lobby * world.speed)),
        { changingUntil: world.life.now + LASTS.changing },
      );
    case "background":
      // The minute itself is skipped by pass.ts.
      return withView(world, { backAt: now });
    case "in-a-sale":
      return withView(world, { nextWaits: "sale" });
    case "in-a-payout":
      return withView(world, { nextWaits: "payout" });
    case "faster":
    case "held":
      return othersBegin(world);
    case "held-over":
      return othersEnd(setUp(world, { do: "held", bot: PLAYED, by: null }));
    case "taken":
      return happened(gameEnds(world, "taken", OTHER), {
        kind: "bot",
        phrase: `ended ${view.play?.whose ?? OWNER}'s game as ${PLAYED}`,
        bot: PLAYED,
        who: OTHER,
      });
    case "passing":
    case "login":
    case "ban":
      return kickedOut(world, what);
    case "payout-due": {
      const task = payoutOf(bot?.turns);
      if (task === undefined) {
        return world;
      }
      const { key, when } = task;
      return when.at === "level"
        ? withBot(world, PLAYED, (one) => ({ ...one, balance: when.value + 4_200_000 }))
        : withTurns(world, (turns) => ({ ...turns, due: { ...turns.due, [key]: world.clock } }));
    }
    case "right-view":
      return rightTaken(world, false);
    case "right-gone":
      return rightTaken(world, true);
    case "right-back":
      return sharedAgain(world);
    case "closes":
      return withView(world, { closing: "close" });
    case "updates":
      return withView(world, { closing: "update" });
    case "version":
      return setUp(world, { do: "end", is: "version" });
  }
}

/** What the person sees is another one's page: the Owner's, or a Member's the bots are shared with. */
function become(before: World, isOwner: boolean): World {
  // Whoever the bar shows now has the bot, also after it was taken from the one before.
  const world = before.me === (isOwner ? OWNER : MEMBER) ? before : sharedAgain(before);
  const { view, setup } = world;
  const me = isOwner ? OWNER : MEMBER;
  if (view === null || setup === null || world.me === me) {
    return world;
  }
  const { kept } = view;
  const game: GameRun | null = kept?.whose === me ? kept.game : null;
  return {
    ...world,
    persona: isOwner ? "admin" : "user",
    me,
    bots: world.bots.map(({ playedBy, ...bot }) => {
      const by = bot.state === "taken" ? (playedBy ?? world.me) : undefined;
      return {
        ...bot,
        sharedBy: isOwner
          ? bot.sharedBy === OWNER
            ? null
            : bot.sharedBy
          : (bot.sharedBy ?? OWNER),
        ...(by === undefined || by === me ? {} : { playedBy: by }),
      };
    }),
    setup: { ...setup, role: isOwner ? "Owner" : "Member", game },
    view: { ...view, kept: setup.game === null ? null : { whose: world.me, game: setup.game } },
  };
}

/** With no spot it's an AFK job, which only stands there; and with one it sells again. */
function withRules(world: World, rules: ViewRules): World {
  const { view } = world;
  const turns = botOf(world)?.turns;
  const next = withView(
    withTurns(world, (now) => ({ ...now, paysAnywhere: rules.paysAnywhere })),
    { rules },
  );
  if (view === null || turns == null || view.rules.isSpotless === rules.isSpotless) {
    return next;
  }
  if (turns.own.face !== "a") {
    return next;
  }
  const own = { ...turns.own, job: rules.isSpotless ? ("afk" as const) : ("sell" as const) };
  return checkedTool(
    withTurns(next, (now) => ({ ...withPlan(now, planOfJobs(own), world.clock), own })),
  );
}

function done(world: World, action: ViewAction): World {
  const { view, setup } = world;
  if (view === null || setup === null) {
    return world;
  }
  const { now } = world.life;
  switch (action.do) {
    case "game":
      return played(world, action.what);
    case "make":
      return madeToView(world, action.what);
    case "give-back":
      return view.play === null ? world : givenBack(world, "given", `gave ${PLAYED} back`);
    case "not-mine":
      return view.play === null
        ? world
        : givenBack(world, "not-mine", `gave ${PLAYED} back: ${GAME_NAME} wasn't their Minecraft`);
    case "take-back":
      return othersEnd(
        checkedTool(
          // The game of somebody the bar showed before, taken back by the one it shows now.
          view.play !== null && view.kept !== null
            ? happened(gameEnds(world, "taken", world.me), {
                kind: "bot",
                phrase: `took ${PLAYED} back from ${view.play.whose}`,
                bot: PLAYED,
              })
            : setUp(world, { do: "take-back", bot: PLAYED }),
        ),
      );
    case "read":
      return withView(world, {
        over:
          view.over === null
            ? null
            : { ...view.over, readBy: [...new Set([...view.over.readBy, world.me])] },
      });
    case "keep-spot": {
      const turns = botOf(world)?.turns;
      if (turns == null) {
        return world;
      }
      const { own, plan, away, offAt, front } = turns;
      const { isAtSpawn } = view;
      return withView(world, { oldSpot: { at: now, own, plan, away, offAt, front, isAtSpawn } });
    }
    case "new-spot":
      return withView(
        withTurns(world, (turns) => ({
          ...turns,
          away: null,
          isNewSpot: true,
          // The bushes stay in the farm: what the bot has with it is all it can sell here.
          front: { ...turns.front, use: null, falls: null },
        })),
        { isAtSpawn: false },
      );
    case "undo-spot": {
      const { oldSpot } = view;
      if (oldSpot === null) {
        return world;
      }
      const { own, plan, away, offAt, front, isAtSpawn } = oldSpot;
      return happened(
        withView(
          withTurns(world, (turns) => ({
            ...withPlan(turns, plan, world.clock),
            own,
            away,
            front,
            offAt: offAt ?? world.clock,
            goesOnAt: null,
            isNewSpot: false,
          })),
          { oldSpot: null, isAtSpawn },
        ),
        { kind: "job", phrase: `put ${PLAYED}'s old spot back`, bot: PLAYED },
      );
    }
    case "try-again":
      return withView(world, {
        fullUntil: view.fullUntil !== null && now >= view.fullUntil ? null : view.fullUntil,
      });
    case "use-here":
      return withView(world, { isElsewhere: false, backAt: null });
    case "watch-again":
      return withView(world, { isStopped: false, asksSince: null, touchedAt: now });
    case "open":
      return withView(world, {
        openSince: action.is ? now : null,
        lost: { ...view.lost, isForGood: false },
        asksSince: null,
        isStopped: false,
        touchedAt: now,
      });
    case "touched":
      // Once it asks, only the answer counts: a question that goes as the pointer nears it can't be read.
      return view.asksSince === null ? withView(world, { touchedAt: now }) : world;
    case "close": {
      const what = view.closing;
      if (what === null || !action.yes) {
        return withView(world, { closing: null });
      }
      return what === "close"
        ? givenBack(world, "closed", `closed afkfleet, which gave ${PLAYED} back`)
        : givenBack(world, "updated", `updated afkfleet, which gave ${PLAYED} back`);
    }
    case "rules":
      return withRules(world, action.rules);
    case "edition":
      return {
        ...withBot(world, PLAYED, (bot) => ({ ...bot, edition: action.edition })),
        accounts: world.accounts.map((one) =>
          one.name === PLAYED ? { ...one, edition: action.edition } : one,
        ),
      };
    case "become":
      return become(world, action.isOwner);
  }
}

/** Since when and by whom it's played, kept in step with the bot itself. */
function withPlayed(world: World): World {
  const { view } = world;
  if (view === null || view.unshared !== null) {
    return world;
  }
  const next = withGame(view.played, botOf(world), world);
  return next === view.played ? world : withView(world, { played: next });
}

export const viewDone = (world: World, action: ViewAction): World =>
  withPlayed(done(world, action));

/** Stop or Restart ended the person's game, by their own hand or by somebody else's; or it ended sam's. */
export const stoppedGame = (
  world: World,
  bot: string,
  how: "stopped" | "restarted" = "stopped",
): World =>
  bot !== PLAYED || world.view === null
    ? world
    : world.view.play === null
      ? othersEnd(world)
      : gameEnds(world, how, world.view.kept === null ? null : world.me);

/** The connection to the fleet went in the middle of a game, or is back: then what came of it is known. */
export function fleetTurned(world: World, isLost: boolean): World {
  const { view } = world;
  if (view === null || view.play === null || view.play.isLost === isLost) {
    return world;
  }
  return isLost
    ? withBot(
        withView(world, {
          play: { ...view.play, isLost: true },
          shows: `afkfleet's server can't be reached. ${PLAYED} was given back.`,
        }),
        PLAYED,
        (bot) => ({ ...bot, isCut: true }),
      )
    : withPlayed(
        happened(gameEnds(world, "fleet"), {
          kind: "bot",
          phrase: "was given back by itself: the fleet's server couldn't be reached",
          bot: PLAYED,
          byItself: true,
        }),
      );
}

/** Whether somebody's there who watches: asked after a while without a touch, and then the view ends. */
function watched(world: World): World {
  const { view } = world;
  const { now } = world.life;
  if (view === null || view.openSince === null || view.isStopped) {
    return world;
  }
  if (botOf(world)?.state !== "online") {
    return view.asksSince === null ? world : withView(world, { asksSince: null });
  }
  if (view.asksSince !== null) {
    return now - view.asksSince >= LASTS.asks
      ? withView(world, { asksSince: null, isStopped: true })
      : world;
  }
  return now - Math.max(view.touchedAt, view.openSince) >= view.rules.asksAfter * 60
    ? withView(world, { asksSince: now })
    : world;
}

/** The switch: whoever owns it is told once more when it has stood away from its spot for an hour. */
function reminded(world: World): World {
  const bot = botOf(world);
  const turns = bot?.turns;
  if (world.view === null || turns == null) {
    return world;
  }
  const isLong =
    world.view.rules.remindsAfterAnHour &&
    bot?.state === "online" &&
    turns.offAt !== null &&
    turns.goesOnAt === null &&
    world.clock - turns.offAt >= HOUR;
  if (!isLong && turns.needs?.key === "spot") {
    return withTurns(world, (now) => ({ ...now, needs: null }));
  }
  return !isLong || turns.needs !== null
    ? world
    : happened(
        withTurns(world, (now) => ({
          ...now,
          needs: {
            key: "spot",
            text: `${PLAYED} has stood away from its spot for an hour. Its job waits until somebody brings it back.`,
            at: world.clock,
          },
        })),
        {
          kind: "bot",
          phrase: "has stood away from its spot for an hour",
          bot: PLAYED,
          byItself: true,
        },
      );
}

/** What the view's own waits come to as time goes on. `before`: the world a moment ago. */
export function viewTick(world: World, before: World): World {
  const { view } = world;
  if (view === null) {
    return world;
  }
  const { now } = world.life;
  const [bot, was] = [botOf(world), botOf(before)];
  let next = world;
  if (view.joining !== null && !isAwaited(world.setup?.game ?? null) && view.kept === null) {
    next = withView(next, { joining: null });
  } else if (isDoor(world) && bot?.state === "online") {
    next = joins(next);
  }
  if (view.play?.stalledAt != null && now - view.play.stalledAt >= LASTS.stall) {
    next = happened(gameEnds(next, "stalled"), {
      kind: "bot",
      phrase: "was given back by itself: the game's connection stalled",
      bot: PLAYED,
      byItself: true,
    });
  }
  const { walk } = view;
  if (walk?.isHome === true && bot?.state !== "online") {
    // It was stopped or taken on the way: it stands where it had got to.
    const at = walkedTo(walk, now);
    next = withView(
      withTurns(next, (turns) => ({ ...turns, at })),
      { walk: null },
    );
  } else if (walk !== null && now >= walk.since + walk.takes) {
    next = withView(walk.isHome ? withTurns(next, putBack) : next, { walk: null });
  }
  if (bot?.turns?.world !== was?.turns?.world) {
    next = withView(next, { changingUntil: now + LASTS.changing });
  }
  const over = (since: number | null, stays: number) =>
    since !== null && now - since >= stays ? null : since;
  next = withView(next, {
    playerSince: over(view.playerSince, LASTS.player),
    hiddenSince: over(view.hiddenSince, LASTS.player),
    mobSince: over(view.mobSince, LASTS.mob),
    silentSince: over(view.silentSince, LASTS.silent),
    oldSpot: view.oldSpot !== null && now - view.oldSpot.at >= LASTS.undo ? null : view.oldSpot,
    changingUntil:
      view.changingUntil !== null && now >= view.changingUntil
        ? null
        : (next.view?.changingUntil ?? null),
  });
  next = withPlayed(reminded(watched(checkedTool(next))));
  return withTyped(next);
}

/** What whoever plays writes and is told, line by line. */
function withTyped(world: World): World {
  const { view, clock, speed } = world;
  const open = view?.played.at(-1);
  if (view === null || open === undefined || open.until !== null) {
    return world;
  }
  const seconds = (clock - open.since) / speed;
  return isTyped(seconds, view.typed)
    ? withView(typedNow(world, PLAYED, seconds, view.typed), { typed: view.typed + 1 })
    : world;
}
