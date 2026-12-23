// The small changes everything in the fake world is made of: a bot replaced, an event more, chat lines
// more. Nothing here knows why.
import { timeOfDay } from "../format";
import type { Bot, EventKind, World } from "./types";

/** How many of the latest events and chat lines are kept: D3's bots are busy, and a day can be skipped. */
const EVENTS_KEPT = 500;
const LINES_KEPT = 60;

/** `world` with `change` made to the bot `name`. */
export function withBot(world: World, name: string, change: (bot: Bot) => Bot): World {
  return { ...world, bots: world.bots.map((bot) => (bot.name === name ? change(bot) : bot)) };
}

export interface Event {
  kind: EventKind;
  phrase: string;
  bot: string | null;
  /** The bot's own doing, not the signed-in user's. */
  byItself?: boolean;
}

/** `world` with one more event, now: the signed-in user's doing, or the bot's own. */
export function happened(world: World, event: Event): World {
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

/** `world` with `lines` more in the chat of each bot `reads` names, all of them said now. */
export function chatted(
  world: World,
  reads: (bot: Bot) => boolean,
  lines: readonly { from: string | null; text: string }[],
): World {
  if (lines.length === 0) {
    return world;
  }
  const time = timeOfDay(world.clock);
  const more = lines.map((line, at) => ({ ...line, id: world.nextId + at, time }));
  return {
    ...world,
    nextId: world.nextId + lines.length,
    bots: world.bots.map((bot) =>
      reads(bot) ? { ...bot, chat: [...bot.chat, ...more].slice(-LINES_KEPT) } : bot,
    ),
  };
}
