// D4: what's told of a bot from moment to moment (docs/ui-contract.md, "A bot's live facts"), and the move
// of an item, which is sent and answered. The world's bots keep what's true; here is what the page was told
// of it, slot by slot, and since when a part of it isn't known. Everything goes by real seconds.
//
// A move is one the real bot could make: two slots change places and nothing is ever laid onto a stack, so
// nothing hangs on the cursor meanwhile. It waits until the job's hands are out of the inventory, and ends in
// one of three ways: it's there, nothing moved, or nobody can say.

import type { ValueId } from "../../frame/page";
import { count, money, span } from "../format";
import { chatted, happened, withBot } from "./change";
import { diceAt } from "./dice";
import { countOf, made, without } from "./items";
import { isOnSpot } from "./post";
import type { Bot, Item, World } from "./types";

/** The slots by their number: the hotbar, the 27 above it, then head, chest, legs, feet and the offhand. */
export const CELLS = 41;
export const BAG_FROM = 9;
export const WORN_FROM = 36;
export const OFFHAND = 40;

/** How long a slot that isn't known any more looks as it did. */
export const FADES_AFTER = 10;
/** How long the last move's line stays. */
export const SAYS_FOR = 8;

/** Health and hunger, and the most health it can have now. */
export interface Body {
  health: number;
  hunger: number;
  most: number;
}

/** A move on its way: from one slot to another. */
export interface Move {
  from: number;
  to: number;
  sentAt: number;
  /** The job uses the inventory: it goes on once that's over. */
  waits: boolean;
}

export interface BotFacts {
  /** Each slot as it was last told, `null` for an empty one; undefined where nothing ever came. */
  told: readonly (Item | null | undefined)[];
  /** Since when each slot isn't known; null while it is. */
  gone: readonly (number | null)[];
  /** Null while nothing ever came. */
  body: Body | null;
  bodyGone: number | null;
  /** Since when where it stands isn't known; null while it is. */
  placeGone: number | null;
  /** The server's most for its health. */
  most: number;
  /** Until when nothing is known at all: it changed worlds, or came back to life. */
  blindUntil: number;
  /** Until when single slots aren't known. */
  blind: Readonly<Record<number, number>>;
  /** It has a chest open until then; null while it hasn't. */
  chestUntil: number | null;
  /** When it opens the next one by itself. */
  chestAt: number;
  /** Its job uses the inventory until then, also without a chest. */
  usesUntil: number;
  /** It's dead until then. */
  deadUntil: number | null;
  /** The agent it runs on is too old to tell any of this. */
  tooOld: boolean;
  /** The rest of the sidebar's lines; `played` in minutes, `keyall` in seconds. */
  sidebar: {
    gems: number;
    kills: number;
    deaths: number;
    clan: string;
    ping: number;
    keyall: number;
    played: number;
  };
  /** The balance's line is in a form no preset can read; the server's own text. */
  unread: string | null;
  /** The sidebar has no line with this value's label. */
  missing: ValueId | null;
  move: Move | null;
  /** The bar's: the server takes the next move back. */
  refuses: boolean;
  /** The bar's: the answer to the next move gets lost on its way. */
  loses: boolean;
  /** How the last move ended. `good`: it's there. */
  said: { id: number; at: number; good: boolean; text: string } | null;
}

export interface FactsWorld {
  bots: Readonly<Record<string, BotFacts>>;
  /** Since when the app has no connection to the fleet; null while it has one. */
  lostSince: number | null;
  dice: number;
}

/** How long a chest stays open by itself, and how long until the next one. */
const CHEST = 4;
const BETWEEN_CHESTS = [48, 80] as const;
/** How long the server takes to answer a move, and how long one waits at most. */
const ANSWERS = 0.7;
const WAITS = 25;
/** How long the page waits for an answer that got lost. */
const LOST_AFTER = 2.5;
const KEYALL = 30 * 60;

/** Everything a bot carries and wears, by the slots' numbers. */
export const carried = ({ slots, worn }: Pick<Bot, "slots" | "worn">): readonly (Item | null)[] => [
  ...slots,
  ...worn,
];

/** Where the slot `at` is, in the middle of a sentence. */
export function placeOf(at: number): string {
  if (at < BAG_FROM) {
    return `hotbar ${at + 1}`;
  }
  if (at < WORN_FROM) {
    return `slot ${at - BAG_FROM + 1}`;
  }
  return ["its head", "its chest", "its legs", "its feet", "its offhand"][at - WORN_FROM] ?? "";
}

/** The slot `at` with its preposition: `in slot 22`, `on its head`. */
export const whereIs = (at: number): string =>
  `${at >= WORN_FROM && at < OFFHAND ? "on" : "in"} ${placeOf(at)}`;

/** Whether an item called `name` is one or several, as far as its last letters tell. */
const isMany = (name: string) => /[^us]s$/.test(name);
/** An item in the app's own sentences: its kind, never the name somebody gave it. */
export const isOrAre = ({ name }: Item): string => `${name} ${isMany(name) ? "are" : "is"}`;
export const itOrThem = ({ name }: Item): string => (isMany(name) ? "them" : "it");
export const inside = ({ name }: Item): string => `the ${name.toLowerCase()}`;

/**
 * What the made-up server lets lie on a slot of the armor, by the picture that stands for it. The app doesn't
 * know: it sends the move, and says what came of it.
 */
const TAKES: Readonly<Record<number, Item["icon"]>> = {
  36: "helmet",
  37: "chest",
  38: "legs",
  39: "boots",
};

const fits = (at: number, item: Item | null) =>
  item === null || TAKES[at] === undefined || TAKES[at] === item.icon;

/** `slots` once the two have changed places, also where both hold the same. */
function swapped(slots: readonly (Item | null)[], from: number, to: number): (Item | null)[] {
  const next = [...slots];
  next[to] = slots[from] ?? null;
  next[from] = slots[to] ?? null;
  return next;
}

/** The slot the job of `bot` has in its hand and uses all the time it runs; null while it uses none. */
export function jobsSlot({ state, turns, held }: Bot): number | null {
  const runs =
    state === "online" &&
    turns !== null &&
    turns.fault === null &&
    turns.held === null &&
    turns.offAt === null &&
    // Where its tool is missing from that slot, it waits until something is in it.
    turns.lacks === undefined &&
    isOnSpot(turns);
  return runs && turns.plan.main.kind !== "stand" ? held : null;
}

/**
 * Whether the page knows the slot `at` well enough to move something from or onto it. The five worn ones
 * aren't told while a menu is open: for as long as they still look as ever they count, since the move waits
 * for the menu's end anyway, and by then they're told again.
 */
function isKnownHere(world: World, bot: Bot, at: number): boolean {
  const facts = factsOf(world, bot.name);
  if (facts === null) {
    return true;
  }
  const { now } = world.life;
  const since = facts.gone[at] ?? null;
  const byMenu =
    at >= WORN_FROM &&
    isOpen(bot, facts) &&
    facts.blindUntil <= now &&
    (facts.blind[at] ?? 0) <= now;
  return facts.told[at] !== undefined && (since === null || (byMenu && now - since <= FADES_AFTER));
}

const JOBS_SLOT = (name: string) => `${name} is using that slot for its job.`;

/** Why what lies in `from` can't be taken now, by what the page itself knows; null if it can. */
export function cannotTake(world: World, bot: Bot, from: number): string | null {
  if (jobsSlot(bot) === from) {
    return JOBS_SLOT(bot.name);
  }
  return isKnownHere(world, bot, from)
    ? null
    : "What's in that slot isn't known right now, so it can't be moved.";
}

/** The same for putting it into `to`. */
export function cannotPut(world: World, bot: Bot, from: number, to: number): string | null {
  const cannot = cannotTake(world, bot, from);
  if (cannot !== null) {
    return cannot;
  }
  if (jobsSlot(bot) === to) {
    return JOBS_SLOT(bot.name);
  }
  return isKnownHere(world, bot, to)
    ? null
    : "What's in that slot isn't known right now, so nothing can go there.";
}

/** The facts of a bot nothing was told of yet. */
function noFacts(): BotFacts {
  return {
    told: Array.from({ length: CELLS }, () => undefined),
    gone: Array.from({ length: CELLS }, () => null),
    body: null,
    bodyGone: null,
    placeGone: null,
    most: 20,
    blindUntil: 0,
    blind: {},
    chestUntil: null,
    chestAt: Number.POSITIVE_INFINITY,
    usesUntil: 0,
    deadUntil: null,
    tooOld: false,
    sidebar: { gems: 12, kills: 0, deaths: 1, clan: "none", ping: 40, keyall: 0, played: 190 },
    unread: null,
    missing: null,
    move: null,
    refuses: false,
    loses: false,
    said: null,
  };
}

/** The facts of `bot` as they are when it's known; one that never was online has none. */
export function factsAtStart(bot: Bot, more: Partial<BotFacts> = {}): BotFacts {
  const { health, hunger } = bot;
  return bot.unseen === true
    ? { ...noFacts(), ...more }
    : { ...noFacts(), told: carried(bot), body: { health, hunger, most: 20 }, ...more };
}

const withFacts = (world: World, name: string, change: Partial<BotFacts>): World => {
  const { facts } = world;
  const was = facts?.bots[name];
  return facts === null || was === undefined
    ? world
    : { ...world, facts: { ...facts, bots: { ...facts.bots, [name]: { ...was, ...change } } } };
};

/** What's told of `bot` now; null in the topics without it. */
export const factsOf = ({ facts }: World, name: string): BotFacts | null =>
  facts?.bots[name] ?? null;

/** Whether the job of `bot` has its hands in the inventory: a chest, or a menu it sells in. */
function usesInventory(world: World, bot: Bot, facts: BotFacts): boolean {
  // In fast time a sale is over in half a second, which at the real pace it wouldn't be.
  const turn = bot.turns?.turn ?? null;
  return isOpen(bot, facts) || (turn !== null && !turn.quiet) || facts.usesUntil > world.life.now;
}

/** Whether it has a chest or a menu open, so nothing of the armor and the offhand is told. */
function isOpen(bot: Bot, { chestUntil }: BotFacts): boolean {
  const turn = bot.turns?.turn ?? null;
  const inMenu = turn !== null && !turn.quiet && ["sell", "auction", "stars"].includes(turn.kind);
  return chestUntil !== null || inMenu;
}

const said = (world: World, good: boolean, text: string) => ({
  id: world.nextId,
  at: world.life.now,
  good,
  text,
});

/** What helps where the bot, and not the person, was in the way. */
const AGAIN = "Nothing moved. Try again in a moment.";

/** The move of `name` ends with `text`, and it isn't there. */
const ended = (world: World, name: string, text: string): World => ({
  ...withFacts(world, name, {
    move: null,
    refuses: false,
    loses: false,
    said: said(world, false, text),
  }),
  nextId: world.nextId + 1,
});

/** Nobody can say whether `item`, which `bot` was to move, did: it was sent, and no answer came. */
function unclear(world: World, { name, state }: Bot, item: Item | null | undefined): World {
  const shows = isLost(world)
    ? "The inventory shows it once the connection is back."
    : state === "online"
      ? `The inventory shows what ${name} has now.`
      : `The inventory shows it once ${name} is back.`;
  return ended(
    world,
    name,
    `It isn't clear whether ${item == null ? "it" : inside(item)} moved. ${shows}`,
  );
}

/** Someone puts what lies in `from` into `to`: it's sent, and answered a moment later. */
export function sendMove(
  world: World,
  name: string,
  { from, to }: Pick<Move, "from" | "to">,
): World {
  const bot = world.bots.find((one) => one.name === name);
  const facts = factsOf(world, name);
  if (bot === undefined || facts === null || facts.move !== null || from === to) {
    return world;
  }
  if (isLost(world)) {
    return ended(world, name, `There's no connection to the fleet. ${AGAIN}`);
  }
  if (bot.state !== "online") {
    return ended(world, name, `${name} isn't online. Nothing moved.`);
  }
  const cannot = cannotPut(world, bot, from, to);
  if (cannot !== null) {
    return ended(world, name, cannot);
  }
  const move: Move = { from, to, sentAt: world.life.now, waits: false };
  return withFacts(world, name, { move, said: null });
}

/** The move on its way is answered, or goes on waiting. */
function answered(world: World, name: string): World {
  const bot = world.bots.find((one) => one.name === name);
  const facts = factsOf(world, name);
  const move = facts?.move;
  if (bot === undefined || facts == null || move == null) {
    return world;
  }
  const { now } = world.life;
  if (bot.state !== "online" || facts.deadUntil !== null) {
    // What still waited was never begun; anything else may have happened just before.
    return move.waits
      ? ended(world, name, `${name} wasn't there for it. ${AGAIN}`)
      : unclear(world, bot, carried(bot)[move.from]);
  }
  if (now < move.sentAt + ANSWERS) {
    return world;
  }
  // The job goes first, and the move waits for it (D4-5).
  if (usesInventory(world, bot, facts)) {
    return now > move.sentAt + WAITS
      ? ended(world, name, `${name} was busy for too long. ${AGAIN}`)
      : move.waits
        ? world
        : withFacts(world, name, { move: { ...move, waits: true } });
  }
  const all = carried(bot);
  const item = all[move.from] ?? null;
  if (item === null) {
    return ended(world, name, "That slot is empty by now. Nothing moved.");
  }
  const used = jobsSlot(bot);
  if (used === move.from || used === move.to) {
    return ended(world, name, JOBS_SLOT(name));
  }
  // The server's word, and the same one whatever its reason is: it doesn't say why.
  if (facts.refuses || !fits(move.to, item) || !fits(move.from, all[move.to] ?? null)) {
    return ended(world, name, "The server put it back.");
  }
  if (facts.loses && now < move.sentAt + LOST_AFTER) {
    return world;
  }
  const next = swapped(all, move.from, move.to);
  const there = withBot(world, name, (one) => ({
    ...one,
    slots: next.slice(0, WORN_FROM),
    worn: next.slice(WORN_FROM),
  }));
  if (facts.loses) {
    // It did move. Only nobody was told so.
    return unclear(there, bot, item);
  }
  return {
    ...withFacts(there, name, {
      move: null,
      said: said(world, true, `${isOrAre(item)} ${whereIs(move.to)} now.`),
    }),
    nextId: world.nextId + 1,
  };
}

/** What the bot does with a chest: it puts some of its seeds in, or takes them out again. */
const SEEDS = "Wheat seeds";
function withChestUsed(bot: Bot): Bot {
  const has = countOf(bot.slots, SEEDS);
  return has > 16
    ? { ...bot, slots: without(bot.slots, SEEDS, has - 16) }
    : {
        ...bot,
        slots: bot.slots.map((slot) => (slot?.name === SEEDS ? made(SEEDS, 48) : slot)),
      };
}

/** One bot, half a second on. */
function onward(world: World, name: string): World {
  const { now } = world.life;
  const bot = world.bots.find((one) => one.name === name);
  if (bot === undefined) {
    return world;
  }
  let next =
    factsOf(world, name) === null && world.facts !== null
      ? {
          ...world,
          facts: { ...world.facts, bots: { ...world.facts.bots, [name]: factsAtStart(bot) } },
        }
      : world;
  let facts = factsOf(next, name);
  if (facts === null) {
    return next;
  }
  const isPlayed = bot.state === "taken";
  if (isPlayed && world.view === null) {
    // Somebody plays as it: the job and what it has open have to wait, and what's told goes on.
    return facts.move === null ? next : answered(next, name);
  }
  if (bot.state !== "online" && !isPlayed) {
    // It has left its world, and the server keeps nothing of a bot that did.
    return withFacts(facts.move === null ? next : answered(next, name), name, {
      gone: facts.gone.map((since) => since ?? now),
      bodyGone: facts.bodyGone ?? now,
      placeGone: facts.placeGone ?? now,
      chestUntil: null,
      usesUntil: 0,
      deadUntil: null,
    });
  }
  // Back to life: with all its health, and nothing is known until the server has told it anew.
  if (facts.deadUntil !== null && now >= facts.deadUntil) {
    const { most } = facts;
    next = withBot(next, name, (one) => ({ ...one, health: most, hunger: 20 }));
    next = withFacts(next, name, { deadUntil: null, blindUntil: now + 1 });
  }
  if (isPlayed) {
    // In D7 the game that's played really changes what it has. The chest is for afterwards.
    next = withFacts(next, name, { chestUntil: null, chestAt: Math.max(facts.chestAt, now + 20) });
  } else if (facts.chestUntil !== null && now >= facts.chestUntil) {
    const dice = diceAt(next.facts?.dice ?? 0);
    const chestAt = now + dice.between(...BETWEEN_CHESTS);
    next = withFacts(withBot(next, name, withChestUsed), name, { chestUntil: null, chestAt });
    next = next.facts === null ? next : { ...next, facts: { ...next.facts, dice: dice.state() } };
  } else if (facts.chestUntil === null && now >= facts.chestAt && facts.move === null) {
    next =
      bot.turns?.turn == null
        ? withFacts(next, name, { chestUntil: now + CHEST })
        : withFacts(next, name, { chestAt: now + 2 });
  }
  next = answered(next, name);
  facts = factsOf(next, name) ?? facts;
  const is = next.bots.find((one) => one.name === name) ?? bot;
  if (facts.tooOld) {
    return withFacts(next, name, {
      told: noFacts().told,
      gone: noFacts().gone,
      body: null,
      bodyGone: null,
      placeGone: facts.placeGone ?? now,
    });
  }
  const { blindUntil, blind, sidebar } = facts;
  const open = isOpen(is, facts);
  const isGone = (at: number) =>
    blindUntil > now || (blind[at] ?? 0) > now || (open && at >= WORN_FROM);
  const all = carried(is);
  const was = facts;
  // Every second a new ping, and the countdown goes on.
  const isSecond = Math.floor(now) !== Math.floor(now - 0.5);
  return withFacts(next, name, {
    told: was.told.map((slot, at) => (isGone(at) ? slot : (all[at] ?? null))),
    gone: was.gone.map((since, at) => (isGone(at) ? (since ?? now) : null)),
    body:
      blindUntil > now
        ? was.body
        : { health: is.health, hunger: is.hunger, most: Math.max(facts.most, is.health) },
    bodyGone: blindUntil > now ? (was.bodyGone ?? now) : null,
    placeGone: blindUntil > now ? (was.placeGone ?? now) : null,
    ...(isSecond
      ? {
          sidebar: {
            ...sidebar,
            ping: 39 + ((Math.floor(now) * 7 + sidebar.ping) % 11),
            keyall: sidebar.keyall <= 0 ? KEYALL : sidebar.keyall - 1,
          },
        }
      : {}),
  });
}

/** `world` with what's told of its bots, after half a second more. */
export const factsTick = (world: World): World =>
  world.facts === null ? world : world.bots.reduce((next, { name }) => onward(next, name), world);

/** One line of the sidebar, as the page has it. */
export type Reading =
  | { id: ValueId; is: "read"; text: string }
  /** It couldn't be read for certain: the server's own text. */
  | { id: ValueId; is: "unread"; text: string }
  /** The sidebar has no line with its label. */
  | { id: ValueId; is: "missing" }
  /** Nothing ever came. */
  | { id: ValueId; is: "unknown" };

const two = (value: number) => String(value).padStart(2, "0");
/** `12m 08s` and `14d 6h`, as the server writes them. */
const countdownText = (seconds: number) => `${Math.floor(seconds / 60)}m ${two(seconds % 60)}s`;
const playedText = (minutes: number) =>
  `${Math.floor(minutes / 1_440)}d ${Math.floor((minutes % 1_440) / 60)}h`;

/** The sidebar's line `id` of `bot`, as its server writes it. */
export function readingOf(world: World, bot: Bot, id: ValueId): Reading {
  const facts = factsOf(world, bot.name);
  if (bot.unseen === true || facts?.tooOld === true) {
    return { id, is: "unknown" };
  }
  if (facts?.missing === id) {
    return { id, is: "missing" };
  }
  if (id === "balance" && facts?.unread != null) {
    return { id, is: "unread", text: facts.unread };
  }
  const { sidebar } = facts ?? noFacts();
  const text: Record<ValueId, string> = {
    balance: money(bot.balance),
    gems: count(sidebar.gems),
    stars: count(bot.stars),
    kills: count(sidebar.kills),
    deaths: count(sidebar.deaths),
    clan: sidebar.clan,
    ping: `${sidebar.ping}ms`,
    keyall: countdownText(sidebar.keyall),
    played: playedText(sidebar.played),
  };
  return { id, is: "read", text: text[id] };
}

/**
 * What the bar can make happen to the open bot in D4. Those that last have their way back beside them:
 * `less-health`, `new-enough`, `fleet-back` and `readable`.
 */
export type MadeFact =
  | "chest"
  | "hurt"
  | "dies"
  | "more-health"
  | "less-health"
  | "slot-lost"
  | "all-lost"
  | "too-old"
  | "new-enough"
  | "fleet-lost"
  | "fleet-back"
  | "unread"
  | "no-stars"
  | "readable"
  | "long-value"
  | "job-uses"
  | "refuse-next"
  | "lose-next";

/** What a server may write into one line of its sidebar, far more than a page has room for. */
const LONG_LINE =
  "120,5 Mio. Coins (+2,4 Mio. heute) · Bonus x1,5 noch 12 Minuten · Rang 18 von 2.344 Spielern";

/** How long each of them lasts, in real seconds: long enough to see a slot fade, which is after ten. */
const LASTS = { chest: 15, slot: 20, all: 14, uses: 12, dead: 2 };

/** The slot that isn't known any more: the bread's, or the first with something in it. */
function slotToLose(bot: Bot): number {
  const all = carried(bot);
  const bread = all.findIndex((slot) => slot?.name === "Bread");
  return bread === -1
    ? Math.max(
        0,
        all.findIndex((slot) => slot !== null),
      )
    : bread;
}

export function madeFact(world: World, what: MadeFact, name: string): World {
  const { facts } = world;
  const { now } = world.life;
  // The fleet's server is every bot's.
  if (facts !== null && what === "fleet-back") {
    const away = facts.lostSince === null ? 0 : Math.round(now - facts.lostSince);
    const back: World = { ...world, facts: { ...facts, lostSince: null } };
    // What a bot did meanwhile never came: its timeline says so, and doesn't look whole.
    return away < 1
      ? back
      : world.bots
          .filter(({ state }) => state === "online")
          .reduce(
            (next, one) =>
              happened(next, {
                kind: "connection",
                phrase: `${span(away)} without a connection: what it did then is missing here`,
                bot: one.name,
                byItself: true,
              }),
            back,
          );
  }
  const bot =
    world.bots.find((one) => one.name === name) ??
    (what === "fleet-lost" ? world.bots[0] : undefined);
  if (facts === null || bot === undefined) {
    return world;
  }
  const set = (change: Partial<BotFacts>) => withFacts(world, name, change);
  switch (what) {
    case "chest":
      return set({ chestUntil: now + LASTS.chest });
    case "hurt":
      return withBot(world, name, (one) => ({ ...one, health: Math.max(2, one.health - 7) }));
    case "dies":
      return happened(
        chatted(
          withFacts(
            withBot(world, name, (one) => ({ ...one, health: 0 })),
            name,
            { deadUntil: now + LASTS.dead, chestUntil: null },
          ),
          (one) => one.name === name,
          [{ from: null, text: `${name} was slain by a Zombie` }],
        ),
        { kind: "bot", phrase: "died and came back to life", bot: name, byItself: true },
      );
    case "more-health":
      return withFacts(
        withBot(world, name, (one) => ({ ...one, health: 31 })),
        name,
        { most: 40 },
      );
    case "less-health":
      return withFacts(
        withBot(world, name, (one) => ({ ...one, health: Math.min(20, one.health) })),
        name,
        { most: 20 },
      );
    case "slot-lost":
      return set({ blind: { [slotToLose(bot)]: now + LASTS.slot } });
    case "all-lost":
      return set({ blindUntil: now + LASTS.all });
    case "too-old":
      return set({ tooOld: true, move: null });
    case "new-enough":
      return set({ tooOld: false });
    case "fleet-lost": {
      const lost: World = { ...world, facts: { ...facts, lostSince: now } };
      // Whatever is on its way for any bot: nobody hears what becomes of it.
      return world.bots.reduce((next, one) => {
        const move = facts.bots[one.name]?.move ?? null;
        return move === null ? next : unclear(next, one, carried(one)[move.from]);
      }, lost);
    }
    case "fleet-back":
      return world;
    case "unread":
      return set({ unread: "120,5 Mio. Coins (+2)" });
    case "long-value":
      return set({ unread: LONG_LINE });
    case "no-stars":
      return set({ missing: "stars" });
    case "readable":
      return set({ unread: null, missing: null });
    case "job-uses":
      return set({ usesUntil: now + LASTS.uses });
    case "refuse-next":
      return set({ refuses: true, loses: false });
    case "lose-next":
      return set({ loses: true, refuses: false });
  }
}

/** Why `what` can't happen to `name` now; null if it can. */
export function cannotMakeFact(world: World, what: MadeFact, name: string): string | null {
  const facts = factsOf(world, name);
  const bot = world.bots.find((one) => one.name === name);
  if (facts === null || bot === undefined) {
    return "Only in topic D4";
  }
  const lost = isLost(world);
  if (what === "fleet-back") {
    return lost ? null : "It's there";
  }
  if (lost) {
    return "There's no connection to the fleet";
  }
  if (what === "fleet-lost") {
    return null;
  }
  if (bot.state !== "online") {
    return `${name} isn't online`;
  }
  if (what === "new-enough") {
    return facts.tooOld ? null : "It's new enough";
  }
  if (facts.tooOld) {
    return "Its machine is too old for it";
  }
  switch (what) {
    case "chest":
      return facts.chestUntil === null ? null : "One is open";
    case "dies":
    case "hurt":
      return facts.deadUntil === null ? null : "It's dead already";
    case "more-health":
      return facts.most === 20 ? null : "It has 40 already";
    case "less-health":
      return facts.most === 20 ? "It has 20" : null;
    case "unread":
    case "long-value":
    case "no-stars":
      return bot.server === "hugo" ? null : "Only on HugoSMP";
    case "readable":
      return facts.unread === null && facts.missing === null ? "They can be read" : null;
    default:
      return null;
  }
}

/**
 * What's known of a bot's health and hunger now, and whether that's only what it was a moment ago. `keeps`:
 * what a bot had when it left is shown for as long as it's gone.
 */
export function bodyOf(
  world: World,
  bot: Bot,
  keeps = false,
): { health: number | null; hunger: number | null; most: number; isOld: boolean } {
  const facts = factsOf(world, bot.name);
  if (facts === null) {
    const isNew = bot.unseen === true;
    return {
      health: isNew ? null : bot.health,
      hunger: isNew ? null : bot.hunger,
      most: 20,
      isOld: false,
    };
  }
  const { body, bodyGone } = facts;
  const isKnown =
    body !== null &&
    bot.unseen !== true &&
    (bodyGone === null ||
      world.life.now - bodyGone <= FADES_AFTER ||
      isLost(world) ||
      (keeps && bot.state !== "online"));
  return {
    health: isKnown ? body.health : null,
    hunger: isKnown ? body.hunger : null,
    most: body?.most ?? 20,
    isOld: bodyGone !== null || isLost(world),
  };
}

/** Whether where `bot` stands is known now. In a topic without live facts it always is. */
export const isPlaceKnown = (world: World, bot: Bot): boolean => {
  const facts = factsOf(world, bot.name);
  return facts === null || facts.placeGone === null;
};

/** Whether the app has no connection to the fleet: all it shows is what came last, and nothing can be sent. */
export const isLost = ({ facts }: World): boolean => facts?.lostSince != null;

/** Whether the values of `bot`'s sidebar are those of now. They fade as a slot does. */
export const areValuesKnown = (world: World, bot: Bot): boolean => {
  const since = factsOf(world, bot.name)?.placeGone ?? null;
  return since === null || world.life.now - since <= FADES_AFTER;
};

/** Whether the page has read the value `id` of `bot`, and not only the server's own text, and knows it now. */
export const isRead = (world: World, bot: Bot, id: ValueId): boolean =>
  readingOf(world, bot, id).is === "read" && areValuesKnown(world, bot);
