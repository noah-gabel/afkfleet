// What moves in the fake world without anybody's doing: the chat, health and hunger, a kick now and
// then, the servers' answer times and who was here last. All of it goes by real seconds, whatever the
// clock's speed: in fast time a schedule's waits shrink, but nobody chats fifteen times as fast. Only a
// skipped day goes by the clock.
import { span } from "../format";
import { chatted, happened, withBot } from "./change";
import { CHATTER } from "./chatter";
import { type Dice, diceAt } from "./dice";
import { factsOf } from "./facts";
import { countOf, FOOD, without } from "./items";
import { SERVERS } from "./jobs";
import { inLobby } from "./post";
import type { Bot, ServerId, World } from "./types";

/** How often, in real seconds, on average. */
const HUNGER = 75;
const HEAL = 14;
const HURT = 70;
const PING = 4;
const SEEN = 50;
/** The gaps in a chat, in real seconds: inside an exchange, and before the next one. */
const ANSWER = [2.5, 8] as const;
const QUIET = [11, 34] as const;
/** From one kick to the next, over the whole fleet, and how long the way back takes. */
const KICK = [140, 300] as const;
const BACK = [3, 6] as const;
/** From one restart of the server to the next, and how long its players wait in the lobby. */
const RESTART = [330, 520] as const;
const LOBBY = 14;
/** The same on a skipped day, in the clock's seconds. */
const DAY = { hunger: 3_600, chat: 700, kick: 16 * 3_600 };

/** What's kept between two steps. Times are real seconds since the start. */
export interface Life {
  /** Real seconds since the start. */
  now: number;
  dice: number;
  /** Each chat: when its next line comes, and which. */
  chats: Readonly<Record<ServerId, { at: number; talk: number; line: number }>>;
  kickAt: number;
  restartAt: number;
  pings: Readonly<Record<ServerId, number>>;
}

export const LIFE: Life = {
  now: 0,
  dice: 20_261_223,
  chats: {
    hugo: { at: 5, talk: 0, line: 0 },
    example: { at: 9, talk: 0, line: 0 },
    creative: { at: 30, talk: 0, line: 0 },
    other: { at: 12, talk: 0, line: 0 },
  },
  kickAt: 115,
  restartAt: 260,
  pings: { hugo: 24, example: 41, creative: 63, other: 38 },
};

/** Whether `bot`'s account has to be signed in again: such a bot couldn't come back from a kick. */
function cannotReturn(world: World, bot: Bot): boolean {
  return world.accounts.some((one) => one.name === bot.name && one.state === "sign-in");
}

/** `world` after `real` more seconds of its own life. */
export function live(world: World, real: number): World {
  const dice = diceAt(world.life.dice);
  const now = world.life.now + real;
  let next: World = { ...world, life: { ...world.life, now } };
  next = { ...next, bots: next.bots.map((bot) => body(bot, dice, real, mostOf(world, bot))) };
  for (const { id } of SERVERS) {
    next = talk(next, id, dice);
  }
  if (now >= world.life.kickAt) {
    next = kick(next, dice);
    next = { ...next, life: { ...next.life, kickAt: now + dice.between(...KICK) } };
  }
  if (now >= world.life.restartAt) {
    const restarted = restart(next);
    const again = restarted === null ? 4 : dice.between(...RESTART);
    next = restarted ?? next;
    next = { ...next, life: { ...next.life, restartAt: now + again } };
  }
  if (dice.within(real, PING)) {
    next = { ...next, life: { ...next.life, pings: wobbled(next.life.pings, dice) } };
  }
  if (dice.within(real, SEEN)) {
    const seen = dice.pick(next.people.filter((person) => person.seenAt !== null));
    next = {
      ...next,
      people: next.people.map((one) => (one === seen ? { ...one, seenAt: next.clock } : one)),
    };
  }
  return { ...next, life: { ...next.life, dice: dice.state() } };
}

/** `world` after `seconds` of a skipped day, by its clock. */
export function liveSkipping(world: World, seconds: number): World {
  const dice = diceAt(world.life.dice);
  let next = world;
  for (const { id } of SERVERS) {
    if (dice.within(seconds, DAY.chat)) {
      next = say(next, id);
    }
  }
  for (const bot of next.bots) {
    if (bot.state !== "online") {
      continue;
    }
    if (dice.within(seconds, DAY.hunger)) {
      next = withBot(next, bot.name, hungrier);
    }
    if (dice.within(seconds, DAY.kick) && !cannotReturn(next, bot)) {
      const away = Math.round(dice.between(31, 55));
      const one = { kind: "connection", bot: bot.name, byItself: true } as const;
      next = happened(next, { ...one, phrase: "was disconnected: the connection timed out" });
      next = happened(next, { ...one, phrase: `is back online after ${span(away)}` });
      next = withBot(next, bot.name, (now) => ({ ...now, since: next.clock }));
    }
  }
  return { ...next, life: { ...next.life, dice: dice.state() } };
}

const hungrier = (bot: Bot): Bot => fed({ ...bot, hunger: Math.max(3, bot.hunger - 1) });

/** D1's bots eat by themselves; in D3 that's something to set up. */
function fed(bot: Bot): Bot {
  const food = FOOD.find((name) => countOf(bot.slots, name) > 0);
  return bot.turns !== null || bot.hunger > 7 || food === undefined
    ? bot
    : { ...bot, hunger: bot.hunger + 5, slots: without(bot.slots, food, 1) };
}

/** Whether `bot` is among mobs or thorns, not only standing somewhere. */
function works(bot: Bot): boolean {
  return bot.turns === null ? bot.job !== "afk" : bot.turns.plan.main.kind !== "stand";
}

/** The most health the server gives `bot`; 0 while it's dead. */
function mostOf(world: World, bot: Bot): number {
  const facts = factsOf(world, bot.name);
  return facts === null ? 20 : facts.deadUntil !== null ? 0 : facts.most;
}

/** `bot` once it was online: from then on something is known of it. */
function seen({ unseen: _never, ...bot }: Bot): Bot {
  return bot;
}

/** Its hunger falls, a scratch now and then, and it heals while it isn't hungry. */
function body(before: Bot, dice: Dice, real: number, most: number): Bot {
  // Rolled for every bot, so one that's stopped doesn't change what happens to the others.
  const hungry = dice.within(real, HUNGER);
  const hurt = dice.within(real, HURT);
  const heals = dice.within(real, HEAL);
  const hit = dice.roll() < 0.5 ? 1 : 2;
  if (before.state !== "online") {
    return before;
  }
  const bot = before.unseen === true ? seen(before) : before;
  let { health } = bot;
  if (hurt && works(bot)) {
    health = Math.min(health, Math.max(12, health - hit));
  } else if (heals && bot.hunger > 9) {
    health = Math.min(most, health + 1);
  }
  const next = health === bot.health ? bot : { ...bot, health };
  return hungry ? hungrier(next) : next;
}

/** The next line of `server`'s chat, once its time has come. */
function talk(world: World, server: ServerId, dice: Dice): World {
  const chat = world.life.chats[server];
  if (world.life.now < chat.at) {
    return world;
  }
  const next = say(world, server);
  const goesOn = next.life.chats[server].line > 0;
  const [low, high] = goesOn ? ANSWER : QUIET;
  const at = next.life.now + dice.between(low, high);
  return withChat(next, server, { ...next.life.chats[server], at });
}

/** `server`'s next line, in every chat there that's read. */
function say(world: World, server: ServerId): World {
  const { talk: which, line, at } = world.life.chats[server];
  const talks = CHATTER[server];
  const now = talks[which % talks.length] ?? [];
  const said = now[line];
  const over = line + 1 >= now.length;
  const next = withChat(world, server, {
    at,
    talk: over ? which + 1 : which,
    line: over ? 0 : line + 1,
  });
  return said === undefined
    ? next
    : chatted(next, (bot) => bot.server === server && bot.state === "online", [
        { from: said[0], text: said[1] },
      ]);
}

function withChat(world: World, server: ServerId, chat: Life["chats"][ServerId]): World {
  return { ...world, life: { ...world.life, chats: { ...world.life.chats, [server]: chat } } };
}

/** Whether `bot` has a spot a restart takes it from: what D3's jobs are about. */
const isPlaced = (bot: Bot) =>
  bot.turns?.plan.sums === true && bot.server === "hugo" && bot.state === "online";

/**
 * The server restarts: its players stand in a lobby, another world, and are sent back a while later.
 * Null while a bot is in the middle of something: then it's tried again in a moment.
 */
function restart(world: World): World | null {
  const busy = world.bots.some(
    (bot) => isPlaced(bot) && bot.turns?.turn != null && bot.turns.turn.quiet !== true,
  );
  if (busy || !world.bots.some(isPlaced)) {
    return busy ? null : world;
  }
  const backAt = world.clock + LOBBY * world.speed;
  return chatted(
    {
      ...world,
      bots: world.bots.map((bot) =>
        isPlaced(bot) && bot.turns !== null ? { ...bot, turns: inLobby(bot.turns, backAt) } : bot,
      ),
    },
    isPlaced,
    [{ from: null, text: "The server restarts. Please wait in the lobby." }],
  );
}

const REASONS = [
  "was disconnected: the connection timed out",
  "was kicked: “Too many packets”",
  "was disconnected: the connection was reset",
] as const;

/** The bot `name` is kicked now, whatever it's doing: the prototype's bar asked for it. */
export function kicked(world: World, name: string, phrase: string = REASONS[1]): World {
  return away(world, name, phrase, BACK[1]);
}

/** The bot `name` goes with `phrase` and is back after `seconds`, by itself. */
function away(world: World, name: string, phrase: string, seconds: number): World {
  return happened(
    withBot(world, name, (one) => ({
      ...one,
      state: "reconnecting",
      since: world.clock,
      settlesAt: world.clock + seconds * world.speed,
    })),
    { kind: "connection", phrase, bot: name, byItself: true },
  );
}

/** One bot loses its connection; it's back a few seconds later, by itself. */
function kick(world: World, dice: Dice): World {
  const idle = (bot: Bot) =>
    bot.turns === null || (bot.turns.turn === null && bot.turns.waiting.length === 0);
  const busy = Object.values(world.running).flatMap((running) => running.bots);
  const bot = dice.pick(
    world.bots.filter(
      (one) =>
        one.state === "online" &&
        idle(one) &&
        !busy.includes(one.name) &&
        !cannotReturn(world, one),
    ),
  );
  const phrase = dice.pick(REASONS);
  const seconds = dice.between(...BACK);
  return bot === undefined || phrase === undefined ? world : away(world, bot.name, phrase, seconds);
}

function wobbled(pings: Life["pings"], dice: Dice): Life["pings"] {
  const near = (server: ServerId) =>
    Math.round(LIFE.pings[server] * dice.between(0.92, 1.16)) || pings[server];
  return {
    hugo: near("hugo"),
    example: near("example"),
    creative: near("creative"),
    other: near("other"),
  };
}
