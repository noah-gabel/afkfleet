// D4: what's told of a bot from moment to moment (docs/ui-contract.md, "A bot's live facts"), and the move
// of an item, which is sent and answered. The world's bots keep what's true; here is what the page was told
// of it, slot by slot, and since when a part of it isn't known. Everything goes by real seconds.

import type { JobRule, ValueId } from "../../frame/page";
import { count, money } from "../format";
import { chatted, happened, withBot } from "./change";
import { diceAt } from "./dice";
import { countOf, made, without } from "./items";
import type { Bot, Item, World } from "./types";

/** The slots by their number: the hotbar, the 27 above it, then head, chest, legs, feet and the offhand. */
export const CELLS = 41;
export const BAG_FROM = 9;
export const WORN_FROM = 36;
export const OFFHAND = 40;
const STACK = 64;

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
  /** What holds while the job uses the inventory. */
  rule: JobRule;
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
  /** The server's most for its health. */
  most: number;
  /** Until when nothing is known at all: it changed worlds, or came back to life. */
  blindUntil: number;
  /** Until when single slots aren't known. */
  blind: Readonly<Record<number, number>>;
  /** A chest is open until then; null while none is. */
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
  /** How the last move ended. */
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

/** What a slot of the armor takes: by the picture that stands for it. */
const TAKES: Readonly<Record<number, { icon: Item["icon"]; only: string }>> = {
  36: { icon: "helmet", only: "Only a helmet goes on its head." },
  37: { icon: "chest", only: "Only a chestplate goes on its chest." },
  38: { icon: "legs", only: "Only leggings go on its legs." },
  39: { icon: "boots", only: "Only boots go on its feet." },
};

const fits = (at: number, item: Item | null) =>
  item === null || TAKES[at] === undefined || TAKES[at].icon === item.icon;

const stackOf = (item: Item) => item.stack ?? STACK;
/** Whether the two go into one stack: the same thing with nothing special about either. */
export const isSame = (one: Item | null | undefined, other: Item | null | undefined): boolean =>
  one != null &&
  other != null &&
  one.name === other.name &&
  one.title === other.title &&
  one.uses === undefined &&
  other.uses === undefined;

/** Why the item in `from` can't lie in `to`, before anything is sent; null if it can. */
export function cannotLie(
  slots: readonly (Item | null | undefined)[],
  from: number,
  to: number,
): string | null {
  const [item, there] = [slots[from] ?? null, slots[to] ?? null];
  if (!fits(to, item)) {
    return `${TAKES[to]?.only ?? ""} Nothing moved.`;
  }
  return fits(from, there)
    ? null
    : `${there?.name ?? "What lies there"} can't go on ${placeOf(from)}. Nothing moved.`;
}

/** `slots` after the move: onto the same thing it stacks, onto another one the two change places. */
function moved(slots: readonly (Item | null)[], from: number, to: number): (Item | null)[] {
  const next = [...slots];
  const [item, there] = [slots[from] ?? null, slots[to] ?? null];
  if (item !== null && isSame(item, there) && there !== null && there.count < stackOf(there)) {
    const all = item.count + there.count;
    const fit = Math.min(all, stackOf(there));
    next[to] = { ...there, count: fit };
    next[from] = all > fit ? { ...item, count: all - fit } : null;
    return next;
  }
  next[to] = item;
  next[from] = there;
  return next;
}

/** The facts of a bot nothing was told of yet. */
function noFacts(): BotFacts {
  return {
    told: Array.from({ length: CELLS }, () => undefined),
    gone: Array.from({ length: CELLS }, () => null),
    body: null,
    bodyGone: null,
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

/** Whether a chest or a menu is open, so nothing of the armor and the offhand is told. */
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

/** The move of `name` ends with `text` and nothing has moved. */
const refused = (world: World, name: string, text: string): World => ({
  ...withFacts(world, name, { move: null, refuses: false, said: said(world, false, text) }),
  nextId: world.nextId + 1,
});

/** Someone puts what lies in `from` into `to`: it's sent, and answered a moment later. */
export function sendMove(
  world: World,
  name: string,
  { from, to, rule }: Pick<Move, "from" | "to" | "rule">,
): World {
  const bot = world.bots.find((one) => one.name === name);
  const facts = factsOf(world, name);
  if (bot === undefined || facts === null || facts.move !== null || from === to) {
    return world;
  }
  if (world.facts?.lostSince != null) {
    return refused(world, name, "There's no connection to the fleet. Nothing moved.");
  }
  if (bot.state !== "online") {
    return refused(world, name, `${name} isn't online. Nothing moved.`);
  }
  const move: Move = { from, to, rule, sentAt: world.life.now, waits: false };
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
    return refused(world, name, `${name} wasn't there for it. Nothing moved.`);
  }
  if (now < move.sentAt + ANSWERS) {
    return world;
  }
  if (facts.refuses) {
    return refused(world, name, "The server put it back. Nothing moved.");
  }
  let paused = world;
  if (usesInventory(world, bot, facts)) {
    if (move.rule === "refuse") {
      return refused(world, name, `${name} was busy with its job. Nothing moved.`);
    }
    // A sale can't be cut in two; a chest is closed, and opened again after.
    const canPause = move.rule === "pause" && (bot.turns?.turn ?? null) === null;
    if (!canPause) {
      return now > move.sentAt + WAITS
        ? refused(world, name, `${name} was busy for too long. Nothing moved.`)
        : move.waits
          ? world
          : withFacts(world, name, { move: { ...move, waits: true } });
    }
    const again = facts.chestUntil !== null ? now + 3 : facts.chestAt;
    paused = withFacts(world, name, { chestUntil: null, usesUntil: 0, chestAt: again });
  }
  const all = carried(bot);
  const item = all[move.from] ?? null;
  const cannot = cannotLie(all, move.from, move.to);
  if (item === null || cannot !== null) {
    return refused(world, name, cannot ?? "That slot is empty by now. Nothing moved.");
  }
  const next = moved(all, move.from, move.to);
  const after = paused === world ? "" : ` ${name}'s job was paused for it.`;
  const where = `${TAKES[move.to] === undefined ? "in" : "on"} ${placeOf(move.to)}`;
  const line = `${item.title ?? item.name} is ${where} now.${after}`;
  return {
    ...withFacts(
      withBot(paused, name, (one) => ({
        ...one,
        slots: next.slice(0, WORN_FROM),
        worn: next.slice(WORN_FROM),
      })),
      name,
      { move: null, said: said(world, true, line) },
    ),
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
  if (bot.state !== "online") {
    return facts.move === null ? next : answered(next, name);
  }
  // Back to life: with all its health, and nothing is known until the server has told it anew.
  if (facts.deadUntil !== null && now >= facts.deadUntil) {
    const { most } = facts;
    next = withBot(next, name, (one) => ({ ...one, health: most, hunger: 20 }));
    next = withFacts(next, name, { deadUntil: null, blindUntil: now + 1 });
  }
  if (facts.chestUntil !== null && now >= facts.chestUntil) {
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
  | "job-uses"
  | "refuse-next";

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
  const bot = world.bots.find((one) => one.name === name);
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
    case "fleet-lost":
      return { ...world, facts: { ...(set({ move: null }).facts ?? facts), lostSince: now } };
    case "fleet-back":
      return { ...world, facts: { ...facts, lostSince: null } };
    case "unread":
      return set({ unread: "120,5 Mio. Coins (+2)" });
    case "no-stars":
      return set({ missing: "stars" });
    case "readable":
      return set({ unread: null, missing: null });
    case "job-uses":
      return set({ usesUntil: now + LASTS.uses });
    case "refuse-next":
      return set({ refuses: true });
  }
}

/** Why `what` can't happen to `name` now; null if it can. */
export function cannotMakeFact(world: World, what: MadeFact, name: string): string | null {
  const facts = factsOf(world, name);
  const bot = world.bots.find((one) => one.name === name);
  if (facts === null || bot === undefined) {
    return "Only in topic D4";
  }
  const isLost = world.facts?.lostSince != null;
  if (what === "fleet-back") {
    return isLost ? null : "It's there";
  }
  if (isLost) {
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
    case "no-stars":
      return bot.server === "hugo" ? null : "Only on HugoSMP";
    case "readable":
      return facts.unread === null && facts.missing === null ? "They can be read" : null;
    default:
      return null;
  }
}

/** What's known of a bot's health and hunger now, and whether that's only what it was a moment ago. */
export function bodyOf(
  world: World,
  bot: Bot,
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
    (bodyGone === null || world.life.now - bodyGone <= FADES_AFTER);
  return {
    health: isKnown ? body.health : null,
    hunger: isKnown ? body.hunger : null,
    most: body?.most ?? 20,
    isOld: bodyGone !== null || world.facts?.lostSince != null,
  };
}
