// D7's part of the world: how the live view is doing, the person's own game while they play as the bot, and
// what came of it. The game is pretended, from a panel of the prototype's own, and really changes the made-up
// world: where the bot stands, what it carries, whether it lives. All times here are real seconds
// (`life.now`), whatever the clock's speed.
import { farmHeight } from "../../d7/land/land";
import { happened, withBot } from "./change";
import { kicked } from "./life";
import { FARM_WORLD, hereOf, inLobby, isOnSpot, putBack } from "./post";
import { type GameRun, isAwaited, setUp } from "./setup";
import { jobDoing } from "./turns";
import type { BotTurns, Spot } from "./turnTypes";
import type { Bot, Edition, World } from "./types";

/** The bot the topic is about, and what its job needs in its first slot. */
export const PLAYED = "BerryBot";
const TOOL = "Sweet berries";
/** Who does something as somebody else. */
const OTHER = "sam";
const OWNER = "alex";
const MEMBER = "kim";

/** How a game ended. `given`: the person gave the bot back, or left the game, which is the same. */
export type HowOver = "given" | "taken" | "stalled" | "died" | "kicked" | "stopped";

/** On the way from one place to another, for whoever sees it: where the bot counts as being is `turns.at`. */
export interface Walk {
  from: Spot;
  to: Spot;
  since: number;
  takes: number;
  /** It walks back to its spot by itself, and is there only at the end. */
  isHome: boolean;
}

export interface ViewWorld {
  /** The picture lags until then. */
  behindUntil: number | null;
  /** All of the machine's views are in use until then, or until the person tries again. */
  fullUntil: number | null;
  /** The person's own views are used up, by another window. */
  ownUntil: number | null;
  /** The bot is on its way into another world. */
  changingUntil: number | null;
  /** Its machine is too old for the view. */
  isOld: boolean;
  /** The window came back from the background then. */
  backAt: number | null;
  /** Since when a player is near, and a mob in the farm. */
  playerSince: number | null;
  mobSince: number | null;
  walk: Walk | null;
  /** The person's game, while they play. */
  play: {
    since: number;
    /** What the job was doing: `Selling`. */
    doing: string;
    /** When it had sold last, on the world's clock. */
    soldAt: number | null;
    stalledAt: number | null;
    isDead: boolean;
  } | null;
  /** What came of it, until it has been read. `isNewSpot`: the person took where it stood as its spot. */
  over: { how: HowOver; by: string | null; at: number; isNewSpot: boolean } | null;
  /** The game of the Owner, while the bar shows the page to somebody else. */
  kept: GameRun | null;
  /** From the tuning panel: a bot that's given back away from its spot walks back by itself. */
  walks: boolean;
}

export const freshView = (): ViewWorld => ({
  behindUntil: null,
  fullUntil: null,
  ownUntil: null,
  changingUntil: null,
  isOld: false,
  backAt: null,
  playerSince: null,
  mobSince: null,
  walk: null,
  play: null,
  over: null,
  kept: null,
  walks: false,
});

/** What the pretended game does. */
export type GameStep =
  | "joins"
  | "walk"
  | "walk-back"
  | "lobby"
  | "empty"
  | "die"
  | "respawn"
  | "leave"
  | "stall";

/** What the bar makes happen to the view and to who plays. */
export type MadeView =
  | "player"
  | "mob"
  | "behind"
  | "full"
  | "own-full"
  | "old"
  | "new"
  | "changes"
  | "background"
  | "held"
  | "held-over"
  | "taken"
  | "kicked"
  | "version";

export type ViewAction =
  | { do: "game"; what: GameStep }
  | { do: "make"; what: MadeView }
  | { do: "give-back" }
  /** Whoever plays as it loses it to the signed-in person. */
  | { do: "take-back" }
  /** What came of the game has been read. */
  | { do: "read" }
  /** Where it stands has just become its spot. */
  | { do: "new-spot" }
  /** The view is asked for once more. */
  | { do: "try-again" }
  | { do: "walks"; on: boolean }
  | { do: "edition"; edition: Edition }
  /** The bar's "Your right": the Owner, or a Member the bot is shared with. */
  | { do: "become"; isOwner: boolean };

/** How long each lasts, in real seconds. */
const LASTS = {
  behind: 9,
  full: 25,
  own: 12,
  changing: 2.5,
  /** In the lobby, when the server puts it there. */
  lobby: 20,
  /** Until a connection that says nothing is given up. */
  stall: 5,
  player: 90,
  mob: 60,
};
export const LAGS_FOR = LASTS.behind;
const AWAY = 40;
/** As fast as a player walks, in blocks a second. */
const PACE = 4.3;
/** A bot finds its way back only where it isn't far. */
const WALKS_BACK = 64;

const withView = (world: World, change: Partial<ViewWorld>): World =>
  world.view === null ? world : { ...world, view: { ...world.view, ...change } };

const withTurns = (world: World, change: (turns: BotTurns) => BotTurns): World =>
  withBot(world, PLAYED, (bot) =>
    bot.turns === null ? bot : { ...bot, turns: change(bot.turns) },
  );

const botOf = (world: World): Bot | undefined => world.bots.find(({ name }) => name === PLAYED);

/** How far `bot` is from its spot, in whole blocks. */
export function blocksOff({ turns }: Bot): number {
  const post = turns?.plan.post;
  if (turns === null || post === undefined) {
    return 0;
  }
  const { spot } = hereOf(turns, post.block);
  return Math.round(Math.hypot(spot.x - post.spot.x, spot.z - post.spot.z));
}

/** How a bot is that somebody has given back: where, and whether its job can go on. */
export type After = "spot" | "walking" | "off" | "world" | "tool" | "gone" | "stopped";

export function afterOf(bot: Bot, view: ViewWorld): After {
  const { turns } = bot;
  if (bot.state !== "online" || turns === null) {
    return bot.state === "stopped" || bot.state === "stopping" ? "stopped" : "gone";
  }
  if (turns.world !== (turns.plan.post?.world ?? turns.world)) {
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
  if (view === null || setup === null || bot === undefined) {
    return "Only in D7";
  }
  if (view.kept !== null) {
    return `It's ${OWNER}'s game. Set “Your right” to Manage to go on with it`;
  }
  if (what === "joins") {
    return isAwaited(setup.game) ? null : "Press “Play as this bot” in the app first";
  }
  if (view.play === null) {
    return "Only while you play";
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
        : blocksOff(bot) > 0
          ? "You're away already"
          : null;
    case "walk-back":
      return bot.turns?.away == null ? "It is on its spot" : null;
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
  if (view === null || setup === null || bot === undefined) {
    return "Only in D7";
  }
  const isOn = bot.state === "online" || bot.state === "taken";
  const isFree = bot.state === "online" ? null : `${PLAYED} has to be online, with nobody playing`;
  const lasts = (until: number | null) => (until !== null && life.now < until ? "It is" : null);
  switch (what) {
    case "player":
      return view.playerSince === null ? null : "One is there";
    case "mob":
      return view.mobSince === null ? null : "One is there";
    case "behind":
      return lasts(view.behindUntil);
    case "full":
      return lasts(view.fullUntil);
    case "own-full":
      return lasts(view.ownUntil);
    case "old":
      return view.isOld ? "It is" : null;
    case "new":
      return view.isOld ? null : "It isn't too old";
    case "changes":
      return !isOn
        ? `${PLAYED} isn't online`
        : bot.turns?.world === FARM_WORLD
          ? null
          : "It's in the lobby, and comes back by itself";
    case "background":
      return null;
    case "held":
      return isFree;
    case "held-over":
      return bot.playedBy === OTHER ? null : `Only while ${OTHER} plays`;
    case "taken":
      return view.play === null ? "Only while you play" : null;
    case "kicked":
      return isOn ? null : `${PLAYED} isn't online`;
    case "version":
      return null;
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
    setup: { ...setup, game: null },
    view: {
      ...view,
      play: null,
      kept: null,
      over: { how, by, at: world.life.now, isNewSpot: false },
      // It counts as where the walk led from its first step, so it's also seen there.
      walk: null,
    },
  };
  next = withBot(next, PLAYED, ({ playedBy: _by, ...one }) =>
    one.state === "taken" ? { ...one, state: "online", since: world.clock } : one,
  );
  if (view.play.isDead) {
    // Left at the death screen it comes back to life by itself, where the server lets everybody begin (S1).
    next = atSpawn(next);
  }
  return checkedTool(homewards(next));
}

/** With the switch on, a bot that isn't far from its spot goes back to it by itself. */
function homewards(world: World): World {
  const { view } = world;
  const turns = botOf(world)?.turns;
  const post = turns?.plan.post;
  if (view === null || !view.walks || turns == null || post === undefined || turns.away === null) {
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
    { walk: null },
  );
};

/** Its job can't go on without its berries in the first slot, and goes on by itself once they're there. */
function checkedTool(world: World): World {
  const bot = botOf(world);
  if (world.view === null || bot === undefined || bot.turns === null) {
    return world;
  }
  const isThere = bot.slots[0]?.name === TOOL;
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
          takes: Math.hypot(to.x - from.x, to.z - from.z) / PACE,
          isHome: false,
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
    case "joins": {
      const next = setUp(world, { do: "end", is: setup.end });
      if (next.setup?.game?.state !== "playing") {
        return next;
      }
      // Somebody who was near stays near. A walk back ends where it had got to.
      const walk = view.walk;
      const at = walk === null ? null : walkedTo(walk, world.life.now);
      return withView(at === null ? next : withTurns(next, (now) => ({ ...now, at })), {
        walk: null,
        over: null,
        play: {
          since: world.clock,
          doing: turns == null ? "" : jobDoing(turns.plan),
          soldAt: turns?.soldAt ?? null,
          stalledAt: null,
          isDead: false,
        },
      });
    }
    case "walk": {
      if (turns == null) {
        return world;
      }
      const to = { ...turns.at, z: turns.at.z + AWAY };
      return withTurns(walks(world, to), (now) => ({
        ...now,
        away: now.away ?? { world: now.world, at: now.at, backAt: null },
        at: { ...to, y: farmHeight(to.x, to.z) + 1 },
      }));
    }
    case "walk-back": {
      const { away } = turns ?? {};
      if (away == null) {
        return world;
      }
      const isNear = turns?.world === away.world && blocksOffBy(turns, away.at) <= 200;
      return withTurns(isNear ? walks(world, away.at) : withView(world, { walk: null }), putBack);
    }
    case "lobby":
      return withView(
        withTurns(world, (now) => {
          const { away, ...there } = inLobby(now, 0);
          // Nobody brings it back: it's in the lobby because a person went there.
          return { ...there, away: away === null ? null : { ...away, backAt: null } };
        }),
        { walk: null },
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
      return givenBack(world, `left the game and gave ${PLAYED} back`);
    case "stall":
      return withView(world, {
        play: view.play === null ? null : { ...view.play, stalledAt: world.life.now },
      });
  }
}

const blocksOffBy = ({ at }: BotTurns, to: Spot): number => Math.hypot(at.x - to.x, at.z - to.z);

const givenBack = (world: World, phrase: string): World =>
  happened(gameEnds(world, world.view?.play?.isDead === true ? "died" : "given"), {
    kind: "bot",
    phrase,
    bot: PLAYED,
  });

function madeToView(world: World, what: MadeView): World {
  const { view, setup } = world;
  const { now } = world.life;
  if (view === null || setup === null || cannotMakeView(world, what) !== null) {
    return world;
  }
  switch (what) {
    case "player":
      return withView(world, { playerSince: now });
    case "mob":
      return withView(world, { mobSince: now });
    case "behind":
      return withView(world, { behindUntil: now + LASTS.behind });
    case "full":
      return withView(world, { fullUntil: now + LASTS.full });
    case "own-full":
      return withView(world, { ownUntil: now + LASTS.own });
    case "old":
      return withView(world, { isOld: true });
    case "new":
      return withView(world, { isOld: false });
    case "changes":
      return withView(
        withTurns(world, (turns) => inLobby(turns, world.clock + LASTS.lobby * world.speed)),
        { changingUntil: world.life.now + LASTS.changing },
      );
    case "background":
      // The minute itself is skipped by pass.ts.
      return withView(world, { backAt: now });
    case "held":
      return setUp(withView(world, { walk: null, over: null }), {
        do: "held",
        bot: PLAYED,
        by: OTHER,
      });
    case "held-over":
      return setUp(world, { do: "held", bot: PLAYED, by: null });
    case "taken":
      return happened(gameEnds(world, "taken", OTHER), {
        kind: "bot",
        phrase: `took ${PLAYED} back from ${OWNER}`,
        bot: PLAYED,
        who: OTHER,
      });
    case "kicked": {
      const next = view.play === null ? world : gameEnds(world, "kicked");
      const isHeld = botOf(next)?.state === "taken";
      return kicked(isHeld ? setUp(next, { do: "held", bot: PLAYED, by: null }) : next, PLAYED);
    }
    case "version":
      return setUp(world, { do: "end", is: "version" });
  }
}

/** What the person sees is another one's page: the Owner's, or a Member's the bots are shared with. */
function become(world: World, isOwner: boolean): World {
  const { view, setup } = world;
  const me = isOwner ? OWNER : MEMBER;
  if (view === null || setup === null || world.me === me) {
    return world;
  }
  const own = (by: string | undefined): string | undefined =>
    isOwner ? (by === OWNER ? undefined : by) : (by ?? OWNER);
  return {
    ...world,
    persona: isOwner ? "admin" : "user",
    me,
    bots: world.bots.map(({ playedBy, ...bot }) => {
      const by = bot.state === "taken" ? own(playedBy) : undefined;
      return {
        ...bot,
        sharedBy: isOwner
          ? bot.sharedBy === OWNER
            ? null
            : bot.sharedBy
          : (bot.sharedBy ?? OWNER),
        ...(by === undefined ? {} : { playedBy: by }),
      };
    }),
    setup: {
      ...setup,
      role: isOwner ? "Owner" : "Member",
      game: isOwner ? view.kept : null,
    },
    view: { ...view, kept: isOwner ? null : setup.game },
  };
}

export function viewDone(world: World, action: ViewAction): World {
  const { view, setup } = world;
  if (view === null || setup === null) {
    return world;
  }
  switch (action.do) {
    case "game":
      return played(world, action.what);
    case "make":
      return madeToView(world, action.what);
    case "give-back":
      return view.play === null ? world : givenBack(world, `gave ${PLAYED} back`);
    case "take-back":
      return checkedTool(
        // The Owner's game, taken back by somebody else the bar shows the page to.
        view.play !== null && view.kept !== null
          ? happened(gameEnds(world, "taken", world.me), {
              kind: "bot",
              phrase: `took ${PLAYED} back from ${OWNER}`,
              bot: PLAYED,
            })
          : setUp(world, { do: "take-back", bot: PLAYED }),
      );
    case "read":
      return withView(world, { over: null });
    case "new-spot":
      return withView(
        withTurns(world, (turns) => ({ ...turns, away: null })),
        {
          over: view.over === null ? null : { ...view.over, isNewSpot: true },
        },
      );
    case "try-again":
      return withView(world, {
        fullUntil:
          view.fullUntil !== null && world.life.now >= view.fullUntil ? null : view.fullUntil,
        ownUntil: view.ownUntil !== null && world.life.now >= view.ownUntil ? null : view.ownUntil,
      });
    case "walks":
      return withView(world, { walks: action.on });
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

/** Stop ended the person's game, by their own hand or by somebody else's. */
export const stoppedGame = (world: World, bot: string): World =>
  bot !== PLAYED || world.view?.play == null
    ? world
    : gameEnds(world, "stopped", world.view.kept === null ? null : world.me);

/** What the view's own waits come to as time goes on. `before`: the world a moment ago. */
export function viewTick(world: World, before: World): World {
  const { view } = world;
  if (view === null) {
    return world;
  }
  const { now } = world.life;
  const [bot, was] = [botOf(world), botOf(before)];
  let next = world;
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
    mobSince: over(view.mobSince, LASTS.mob),
    changingUntil:
      view.changingUntil !== null && now >= view.changingUntil
        ? null
        : (next.view?.changingUntil ?? null),
  });
  return checkedTool(next);
}
