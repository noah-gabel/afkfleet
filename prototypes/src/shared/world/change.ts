// The small changes everything in the fake world is made of: a bot replaced, an event more, chat lines
// more. Nothing here knows why.
import { count, money, timeOfDay } from "../format";
import type { Bot, ChatLine, EventKind, FleetEvent, World } from "./types";

/** How many of the latest events and chat lines are kept: D3's bots are busy, and a day can be skipped. */
const EVENTS_KEPT = 500;
const LINES_KEPT = 60;

/** `world` with `change` made to the bot `name`. */
export function withBot(world: World, name: string, change: (bot: Bot) => Bot): World {
  return { ...world, bots: world.bots.map((bot) => (bot.name === name ? change(bot) : bot)) };
}

/** Whether what `bots` have now came of something the person did, just now. */
export const wasAsked = ({ clock }: World, bots: readonly Bot[]) =>
  bots.some((bot) => bot.askedAt === clock);

/** `world` with what its bots have now marked as the person's doing. */
export const asked = (world: World): World => ({
  ...world,
  bots: world.bots.map((bot) => ({ ...bot, askedAt: world.clock })),
});

export interface Event {
  kind: EventKind;
  phrase: string;
  bot: string | null;
  /** The bot's own doing, not the signed-in user's. */
  byItself?: boolean;
  /** What did it, where that's neither a user nor a bot. */
  subject?: string;
  /** Who did it, where that's somebody else than the signed-in user. */
  who?: string;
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
        subject: event.subject ?? event.who ?? (own && event.bot !== null ? event.bot : world.me),
        phrase: event.phrase,
        who: own || event.subject !== undefined ? null : (event.who ?? world.me),
        bot: event.bot,
      },
      ...world.events.slice(0, EVENTS_KEPT),
    ],
  };
}

/** A number an admin can look up what happened by: short enough to read out. */
export function faultId(world: World): string {
  const hash = (world.nextId * 48_271 + Math.floor(world.clock) * 16_807) % 0xff_ff_ff;
  const [left, right] = [hash % 0xfff, Math.floor(hash / 0xfff) % 0xfff];
  const part = (value: number) => value.toString(16).toUpperCase().padStart(3, "0");
  return `F-${part(left)}-${part(right)}`;
}

/** The hour the clock is in, by its beginning. */
export const hourOf = (clock: number) => Math.floor(clock / 3_600) * 3_600;

interface Sold {
  what: string;
  count: number;
  money: number;
}

const soldWords = ({ what, ...sold }: Sold, when: string) =>
  `sold ${count(sold.count)} ${what} ${when} for ${money(sold.money)}`;

/**
 * `world` with one more sale of the bot `name`: an hour's sales are one line, which goes on and stands
 * where the latest of them would.
 */
export function soldMore(world: World, name: string, sale: Sold): World {
  const from = hourOf(world.clock);
  const line = world.events.find((one) => one.bot === name && one.sums?.from === from);
  const sums = {
    from,
    what: line?.sums === undefined || line.sums.what === sale.what ? sale.what : "items",
    count: (line?.sums?.count ?? 0) + sale.count,
    money: (line?.sums?.money ?? 0) + sale.money,
    last: world.clock,
  };
  const phrase = soldWords(sums, "this hour");
  if (line === undefined) {
    const next = happened(world, { kind: "sale", phrase, bot: name, byItself: true });
    return {
      ...next,
      events: next.events.map((one, at) => (at === 0 ? { ...one, sums } : one)),
    };
  }
  const now = { ...line, phrase, sums, time: timeOfDay(world.clock) };
  return { ...world, events: [now, ...world.events.filter((one) => one !== line)] };
}

/** Without a sale for longer than this, in seconds, selling had ended before its hour did. */
const ENDED = 10 * 60;

/** `world` once an hour is over: what was sold in it reads as the hours before do. */
export function hourOver(world: World): World {
  const over = ({ sums, ...event }: FleetEvent): FleetEvent => {
    if (sums === undefined) {
      return event;
    }
    const end = sums.from + 3_600;
    // The last hour of a day stays in that day.
    const isWhole = end - sums.last <= ENDED && end % (24 * 3_600) !== 0;
    return {
      ...event,
      phrase: soldWords(sums, "in an hour"),
      time: isWhole ? timeOfDay(end) : event.time,
    };
  };
  return world.events.some((one) => one.sums !== undefined)
    ? { ...world, events: world.events.map(over) }
    : world;
}

/** How many of an hour's lines can still be read one by one. */
const SINGLES_KEPT = 80;

/** `world` with the server's line for one more sale, put together with the hour's others. */
export function soldInChat(world: World, name: string, text: string): World {
  const from = hourOf(world.clock);
  const time = timeOfDay(world.clock);
  const more = (chat: readonly ChatLine[]): readonly ChatLine[] => {
    const line = chat.find((one) => one.many?.from === from);
    const lines = [...(line?.many?.lines ?? []), { time, text }].slice(-SINGLES_KEPT);
    // The last one goes on where it is; one that others were said after comes in anew under them.
    const id = line !== undefined && chat.at(-1) === line ? line.id : world.nextId;
    return [
      ...chat.filter((one) => one !== line),
      { id, time, from: null, text, many: { from, lines } },
    ].slice(-LINES_KEPT);
  };
  return withBot({ ...world, nextId: world.nextId + 1 }, name, (bot) => ({
    ...bot,
    chat: more(bot.chat),
  }));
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
