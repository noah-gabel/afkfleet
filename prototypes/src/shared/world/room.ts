// D5: the chat of each bot as its room shows it, line by line as it came, what's known of a server's lines,
// and what people do about both. The lines come from hugoChat.ts, and from what a bot's job really sends and
// reads. What the app makes of a line is in chatRules.ts, and nothing here decides it.
import { money, timeOfDay } from "../format";
import { happened, withBot } from "./change";
import {
  type ChatClass,
  type ChatRule,
  classOf,
  fixedStart,
  inWords,
  NO_RULES,
  type RoomLine,
  type RuleSet,
} from "./chatRules";
import {
  advert,
  byPlugin,
  type Coming,
  comingUp,
  HEARD_BY,
  LIKE_THE_SERVER,
  PAID_TO,
  VOTE,
} from "./hugoChat";
import { serverOf } from "./jobs";
import type { Exchange } from "./turnTypes";
import type { Bot, Edition, Persona, ServerId, World } from "./types";

/** How many of a bot's lines are kept: more than two hours of a very busy server. */
const KEPT = 4_000;
const HOUR = 3_600;

/** What somebody without the right says a line is, until an admin takes it or not. */
export interface Suggested {
  id: string;
  server: ServerId;
  rule: ChatRule;
  who: string;
  at: number;
}

/** What a person has set for themself, on this PC. */
export interface Mine {
  /** Options B and D: the chip that's chosen. */
  chip: string;
  /** Options C and D: the kinds of line that aren't folded for them. */
  unfolded: readonly string[];
  /** The newest line that was there when they last looked, for each chip. */
  looked: Readonly<Record<string, number>>;
  /** The lines said to the bot that were in sight. */
  seen: readonly number[];
  /** They put away what a line without a name means. */
  knowsNameless: boolean;
  /** Which start of the app the first two are of. */
  opened: number;
  /** The mended chat: the folds that are open, kept while the app is open (D5-14). */
  openFolds?: readonly string[];
}

/** How a kind of line looks: one of four ways (D5-2). */
export type KindLook = "loud" | "normal" | "quiet" | "away";

/** What can be set of a kind: its chip's name, its colour, its icon and how its lines look. */
export interface KindStyle {
  name: string;
  colour: number;
  icon: string;
  look: KindLook;
}

/**
 * What somebody changed of a server's kinds: the fleet's default, or a person's own over it (D5-3). Looks
 * only: nothing here is asked by a job, a script or a payout (D5-7).
 */
export interface KindLooks {
  /** What's changed of a kind there is, by its id. */
  styles: Readonly<Record<string, Partial<KindStyle>>>;
  /** Kinds of their own. */
  kinds: readonly ({ id: string } & KindStyle)[];
  /** Which lines are of which kind for them: by how a line begins. The newest first. */
  rules: readonly { id: string; pattern: string; kind: string }[];
}
export const NO_LOOKS: KindLooks = { styles: {}, kinds: [], rules: [] };

/** Whose looks of `server`: the fleet's, or `who`'s own. */
export const looksKey = (server: ServerId, who: string | null): string =>
  `${who === null ? "fleet" : `of ${who}`} ${server}`;

export interface ChatWorld {
  /** What each bot has read, the oldest first. */
  rooms: Readonly<Record<string, readonly RoomLine[]>>;
  /** What's known of the servers' lines. */
  sets: Readonly<Partial<Record<ServerId, RuleSet>>>;
  suggested: readonly Suggested[];
  /** What the vote adverts begin with now. */
  prefix: string;
  /** The bar's: so many adverts still come, one every second and a half. */
  burst: number;
  /** The bar's, and answers of the server's: what comes at its time on the chat's own clock. */
  soon: readonly Coming[];
  /** How much further the chat's own time is than the seconds since the start: a skipped day moves it. */
  ahead: number;
  /** The newest thing each bot's job sent or read that's in its room. */
  told: Readonly<Record<string, number>>;
  mine: Readonly<Record<string, Mine>>;
  /** The line up to which a person had looked before the prototype opened. */
  lookedAt: number;
  /** What the app has loaded of each bot's lines, where it has pages; without an entry it's the first one. */
  pages: Readonly<Record<string, Pages>>;
  /** The mended chat: the kinds' looks, by `looksKey`. */
  looks?: Readonly<Record<string, KindLooks>>;
}

/** How many lines the app loads at a time, as today. */
export const PAGE = 50;
export interface Pages {
  /** The newest line when the app was opened: every one after it came while it's open, and is there. */
  opened: number;
  /** How many pages of those before it were loaded. */
  count: number;
}

/** Of `lines` those the app has: what came while it's open, and the pages that were loaded before it. */
export function loadedOf<T extends { id: number }>(
  chat: ChatWorld,
  bot: string,
  lines: readonly T[],
): readonly T[] {
  const { opened, count } = pagesOf(chat, bot);
  const newer = lines.findIndex(({ id }) => id > opened);
  const before = newer === -1 ? lines.length : newer;
  return lines.slice(Math.max(0, before - count * PAGE));
}

const pagesOf = (chat: ChatWorld, bot: string): Pages =>
  chat.pages[bot] ?? { opened: chat.rooms[bot]?.at(-1)?.id ?? 0, count: 1 };

/** The first page of each bot's lines, as the app has them right after it was opened. */
export const firstPages = (rooms: ChatWorld["rooms"]): ChatWorld["pages"] =>
  Object.fromEntries(
    Object.entries(rooms).map(([bot, lines]) => [bot, { opened: lines.at(-1)?.id ?? 0, count: 1 }]),
  );

/** What the bar makes happen in the chat. */
export type MadeChat =
  | "payout"
  | "whisper"
  | "plugin"
  | "named"
  | "forty"
  | "forged"
  | "prefix"
  | "suggested"
  | "reopen";

/** What people do about the chat's lines, and what the prototype's bar does to them. */
export type ChatAction =
  | { do: "make"; what: MadeChat }
  | { do: "keep-class"; server: ServerId; one: ChatClass }
  | { do: "delete-class"; server: ServerId; id: string }
  /** A new rule comes last among its kind; `brings` is the class it gives, where that's new too. */
  | { do: "keep-rule"; server: ServerId; one: ChatRule; brings?: ChatClass }
  | { do: "move-rule"; server: ServerId; id: string; by: 1 | -1 }
  | { do: "delete-rule"; server: ServerId; id: string }
  /** Somebody without the right says what lines are: only by a start, and only a class there is. */
  | { do: "suggest"; server: ServerId; rule: ChatRule }
  | { do: "answer"; id: string; takes: boolean }
  /** Loads so many more pages of a bot's lines. */
  | { do: "load"; bot: string; pages: number }
  | { do: "mine"; isKept: boolean; change: Partial<Mine> }
  /** The mended chat: the fleet's looks of a server's kinds, or a person's own. */
  | { do: "looks"; key: string; looks: KindLooks }
  | { do: "edition"; bot: string; edition: Edition }
  /** The bar's "Your right": the same bots, seen by the Owner or by a Member. */
  | { do: "become"; persona: Persona };

const withChat = (world: World, change: Partial<ChatWorld>): World =>
  world.chat === null ? world : { ...world, chat: { ...world.chat, ...change } };

/** The chat's own time, in seconds. */
const nowIn = (world: World, chat: ChatWorld): number => world.life.now + chat.ahead;

export const setOf = (world: World, server: ServerId): RuleSet =>
  world.chat?.sets[server] ?? NO_RULES;

const FIRST_TIME = (chat: ChatWorld, opened: number): Mine => ({
  chip: "all",
  unfolded: [],
  looked: Object.fromEntries(
    ["all", "bot", "replies", "payments", "players", "away"].map((chip) => [chip, chat.lookedAt]),
  ),
  seen: [],
  knowsNameless: false,
  opened,
});

/** What the signed-in person set. `isKept`: also over a new start of the app. */
export function mineOf(world: World, isKept: boolean): Mine {
  const opened = world.setup?.opened ?? 0;
  const chat = world.chat;
  if (chat === null) {
    return { chip: "all", unfolded: [], looked: {}, seen: [], knowsNameless: false, opened };
  }
  const own = chat.mine[world.me] ?? FIRST_TIME(chat, opened);
  return isKept || own.opened === opened
    ? own
    : { ...own, chip: "all", unfolded: [], openFolds: [], opened };
}

/** `coming` as lines of a bot's room; `clockAt` is the clock's time at a moment of the chat's. */
function linesOf(
  coming: readonly Coming[],
  first: number,
  ahead: number,
  clockAt: (t: number) => number,
): readonly (RoomLine & { only?: string | undefined })[] {
  return coming.map(({ t, level, kind, from, text, only }, at) => ({
    id: first + at,
    at: clockAt(t),
    real: t - ahead,
    time: timeOfDay(clockAt(t)),
    kind,
    from,
    text,
    level,
    only,
  }));
}

/** What the server says to what a bot's job sent, as the chat has it; none where that isn't in it. */
function saidFor({ sent, kind, text, detail }: Exchange): readonly Pick<Coming, "kind" | "text">[] {
  if (sent) {
    return [{ kind: "own", text: detail ?? text }];
  }
  switch (kind) {
    case "sold":
      return [{ kind: "system", text: `[Shop] ${text}` }];
    case "paid":
    case "unsure": {
      const answer = detail ?? text;
      const [, to = "", amount = ""] = /^You paid (\S+) (.+)$/.exec(answer) ?? [];
      return [
        ...(to === ""
          ? []
          : [{ kind: "system", text: `[Bank] Sending ${amount} to ${to}…` } as const]),
        { kind: "system", text: `[Bank] ${answer}` },
      ];
    }
    case "spawners":
      return [{ kind: "system", text: `[Shop] ${text}` }];
    case "listed":
      return [{ kind: "system", text: `[AH] Your ${text}` }];
    default:
      return [];
  }
}

/** What `bot`'s job sent and read after the exchange `after` as lines, the oldest first. */
export function jobsLines(
  bot: Bot,
  after: number,
  since: number,
  realAt: (clock: number) => number,
): readonly Omit<RoomLine, "id">[] {
  return (bot.turns?.exchanges ?? [])
    .filter((one) => one.id > after && one.at > since)
    .toReversed()
    .flatMap((one) =>
      saidFor(one).map((said) => ({
        ...said,
        at: one.at,
        real: realAt(one.at),
        time: timeOfDay(one.at),
        from: null,
        level: 1 as const,
      })),
    );
}

const newestOf = (bot: Bot): number => bot.turns?.exchanges[0]?.id ?? 0;

/** Puts `lines` into the rooms `reads` says, in one go. */
function heard(
  world: World,
  lines: readonly (RoomLine & { only?: string | undefined })[],
  reads: (bot: Bot) => boolean,
): World {
  const { chat } = world;
  if (chat === null || lines.length === 0) {
    return world;
  }
  const rooms = { ...chat.rooms };
  for (const bot of world.bots.filter(reads)) {
    const more = lines.filter(({ only }) => only === undefined || only === bot.name);
    if (more.length > 0) {
      rooms[bot.name] = [...(rooms[bot.name] ?? []), ...more].slice(-KEPT);
    }
  }
  return withChat({ ...world, nextId: world.nextId + lines.length }, { rooms });
}

const isOnHugo = (bot: Bot) => bot.server === "hugo";
const readsHugo = (bot: Bot) => isOnHugo(bot) && bot.state === "online";

/** One step of the chat's life, `real` seconds long. */
export function roomTick(before: World, real: number): World {
  const { chat } = before;
  if (chat === null) {
    return before;
  }
  const now = nowIn(before, chat);
  const clockAt = (t: number) => before.clock - (now - t) * before.speed;
  let world = before;
  // What the jobs sent and read just now comes first: the server answers it.
  for (const bot of before.bots.filter(isOnHugo)) {
    const lines = jobsLines(bot, chat.told[bot.name] ?? 0, 0, () => before.life.now);
    world = heard(
      world,
      lines.map((line, at) => ({ ...line, id: world.nextId + at })),
      (one) => one.name === bot.name,
    );
  }
  const due = chat.soon.filter(({ t }) => t <= now);
  const adverts: readonly Coming[] =
    chat.burst > 0 && Math.floor(now / 1.5) !== Math.floor((now - real) / 1.5)
      ? [
          {
            t: now,
            level: 1,
            kind: "system",
            from: null,
            text: advert(chat.burst, chat.prefix),
          },
        ]
      : [];
  const coming = [...comingUp(now - real, now, chat.prefix), ...adverts, ...due];
  world = heard(world, linesOf(coming, world.nextId, chat.ahead, clockAt), readsHugo);
  // The other servers' chats go on as in every other topic.
  for (const bot of before.bots.filter((one) => !isOnHugo(one))) {
    const last = (world.chat?.rooms[bot.name] ?? []).at(-1)?.id ?? 0;
    const more = bot.chat.filter(({ id }) => id > last);
    world =
      more.length === 0
        ? world
        : withChat(world, {
            rooms: {
              ...world.chat?.rooms,
              [bot.name]: [
                ...(world.chat?.rooms[bot.name] ?? []),
                ...plainLines(bot, more, world),
              ].slice(-KEPT),
            },
          });
  }
  const told = toldBy(before);
  const isSame = before.bots.every((bot) => chat.told[bot.name] === told[bot.name]);
  return adverts.length === 0 && due.length === 0 && isSame
    ? world
    : withChat(world, {
        told: isSame ? chat.told : told,
        burst: chat.burst - adverts.length,
        soon: due.length === 0 ? chat.soon : chat.soon.filter((one) => !due.includes(one)),
      });
}

/** The lines of a chat no preset knows, as D1 has them. */
export function plainLines(
  bot: Bot,
  lines: Bot["chat"],
  { clock, life }: Pick<World, "clock" | "life">,
): readonly RoomLine[] {
  return lines.map(({ id, time, from, text }) => ({
    id,
    at: clock,
    real: life.now,
    time,
    kind: from === null ? "system" : from === bot.name ? "own" : "chat",
    from: from === bot.name ? null : from,
    text,
  }));
}

/** An hour of the chat before `world`'s clock, for every bot on HugoSMP. `own`: lines beside the usual ones. */
export function hourBefore(world: World, own: readonly Coming[]): World {
  const { chat } = world;
  if (chat === null) {
    return world;
  }
  const now = nowIn(world, chat);
  const clockAt = (t: number) => world.clock - (now - t);
  const quiet = own.length === 0 ? null : { from: now - HOUR, to: now };
  const usual = [...comingUp(now - HOUR, now, chat.prefix, quiet), ...own];
  let next = world;
  for (const bot of world.bots.filter(readsHugo)) {
    // The sales are in there from its job, each at its own time.
    const jobs = jobsLines(bot, 0, world.clock - HOUR, (clock) => clock - world.clock + now);
    const lines = [
      ...jobs,
      ...linesOf(
        usual.filter(({ only }) => only === undefined || only === bot.name),
        0,
        chat.ahead,
        clockAt,
      ).map(({ only: _only, ...line }) => line),
    ]
      // Alike at the same moment they keep their order: a command before its answer.
      .toSorted((one, other) => one.at - other.at)
      .map((line, at) => ({
        ...line,
        real: line.at - world.clock + world.life.now,
        id: next.nextId + at,
      }));
    next = withChat(
      { ...next, nextId: next.nextId + lines.length },
      { rooms: { ...next.chat?.rooms, [bot.name]: lines } },
    );
  }
  return withChat(next, { told: toldBy(world) });
}

/** `world` after `seconds` of its clock were skipped: from an hour on, the last one is all that's kept. */
export function roomSkipped(world: World, seconds: number): World {
  const { chat } = world;
  if (chat === null) {
    return world;
  }
  // Further on in its own time, so it isn't the same hour again.
  const next = withChat(world, { ahead: chat.ahead + seconds, soon: [], burst: 0 });
  return seconds >= HOUR ? hourBefore(next, []) : goneOn(next, seconds);
}

/** The rooms after a skip that's shorter than what they hold: what they had, and what came meanwhile. */
function goneOn(world: World, seconds: number): World {
  const { chat } = world;
  if (chat === null) {
    return world;
  }
  const now = nowIn(world, chat);
  const clockAt = (t: number) => world.clock - (now - t);
  const realAt = (clock: number) => clock - world.clock + world.life.now;
  const came = comingUp(now - seconds, now, chat.prefix);
  let next = world;
  for (const bot of world.bots.filter(readsHugo)) {
    const more = [
      ...jobsLines(bot, chat.told[bot.name] ?? 0, 0, realAt),
      ...linesOf(
        came.filter(({ only }) => only === undefined || only === bot.name),
        0,
        chat.ahead,
        clockAt,
      ).map(({ only: _only, ...line }) => line),
    ]
      .toSorted((one, other) => one.at - other.at)
      .map((line, at) => ({ ...line, id: next.nextId + at }));
    const had = (chat.rooms[bot.name] ?? []).map((line) => ({
      ...line,
      real: line.real - seconds,
    }));
    next = withChat(
      { ...next, nextId: next.nextId + more.length },
      { rooms: { ...next.chat?.rooms, [bot.name]: [...had, ...more].slice(-KEPT) } },
    );
  }
  return withChat(next, { told: toldBy(world) });
}

const toldBy = ({ bots }: World): ChatWorld["told"] =>
  Object.fromEntries(bots.map((bot) => [bot.name, newestOf(bot)]));

const REFUSED = (command: string): string => `[Server] You may not use ${command} here.`;

/** What the server answers what a person had `bot` send; null for what isn't a command. */
function answerTo(bot: Bot, text: string): string | null {
  const [command = ""] = text.split(" ");
  if (!command.startsWith("/") || command.length < 2) {
    return null;
  }
  return command === "/sell"
    ? "[Shop] There's nothing to sell right now."
    : command === "/balance" || command === "/bal"
      ? `[Bank] You have ${money(bot.balance)}`
      : REFUSED(command);
}

/** A person had the bot `name` say `text`. */
export function saidInRoom(world: World, name: string, text: string): World {
  const { chat } = world;
  const bot = world.bots.find((one) => one.name === name);
  if (chat === null || bot === undefined || !isOnHugo(bot)) {
    return world;
  }
  const line: RoomLine = {
    id: world.nextId,
    at: world.clock,
    real: world.life.now,
    time: timeOfDay(world.clock),
    kind: "own",
    from: null,
    text,
    by: world.me,
    level: 1,
  };
  const next = heard(world, [line], (one) => one.name === name);
  const answer = answerTo(bot, text);
  if (answer !== null) {
    return later(next, 1, "system", null, answer, name);
  }
  // What isn't a command the server sends to everybody, the bot itself among them.
  return text.startsWith("/") ? next : later(next, 0.4, "chat", name, text, name);
}

/** `world` with one more line that comes in `seconds`. */
function later(
  world: World,
  seconds: number,
  kind: Coming["kind"],
  from: string | null,
  text: string,
  only?: string,
): World {
  const { chat } = world;
  return chat === null
    ? world
    : withChat(world, {
        soon: [
          ...chat.soon,
          {
            t: nowIn(world, chat) + seconds,
            level: 1,
            kind,
            from,
            text,
            ...(only === undefined ? {} : { only }),
          },
        ],
      });
}

const PAYS = 300_000_000;

/** Why `what` can't be made to happen now; null if it can. */
export function cannotMakeChat(world: World, what: MadeChat): string | null {
  const bot = world.bots.find((one) => one.name === HEARD_BY);
  if (what === "suggested") {
    return setOf(world, "hugo").classes.some(({ id }) => id === "announcement") &&
      world.chat?.suggested.length === 0
      ? null
      : "Something is suggested already";
  }
  return what === "reopen" || what === "prefix" || bot?.state === "online"
    ? null
    : `${HEARD_BY} isn't online`;
}

/** The bar makes something happen in the chat. */
function madeInChat(world: World, what: MadeChat): World {
  const { chat } = world;
  if (chat === null) {
    return world;
  }
  switch (what) {
    case "payout": {
      const amount = money(PAYS);
      const own = `/pay ${PAID_TO} ${PAYS}`;
      const next = [
        [0, "own", own] as const,
        [0.5, "system", `[Bank] Sending ${amount} to ${PAID_TO}…`] as const,
        [1, "system", `[Bank] You paid ${PAID_TO} ${amount}`] as const,
      ].reduce((now, [after, kind, text]) => later(now, after, kind, null, text, HEARD_BY), world);
      return happened(next, {
        kind: "payout",
        phrase: `paid out ${amount} to ${PAID_TO}: it had more than ${amount}`,
        bot: HEARD_BY,
        byItself: true,
      });
    }
    case "whisper":
      return later(world, 0, "whisper", "Fieldmouse", "hello? are you there?", HEARD_BY);
    case "plugin":
      return later(world, 0, "system", null, byPlugin("Fieldmouse", "are you a bot?"), HEARD_BY);
    case "named":
      return later(world, 0, "chat", "NightOwl", "is BerryBot still afk?");
    case "forty":
      return withChat(world, { burst: 40 });
    case "forged":
      return LIKE_THE_SERVER.reduce(
        (now, { kind, from, text }, at) => later(now, at * 0.5, kind, from, text, HEARD_BY),
        world,
      );
    case "prefix":
      return withChat(world, { prefix: chat.prefix === VOTE ? "[Voting]" : VOTE });
    case "suggested":
      return suggested(world, "hugo", {
        rule: { id: "", how: "start", pattern: `${chat.prefix} {any}`, gives: "announcement" },
        who: world.me === "kim" ? "robin" : "kim",
      });
    case "reopen":
      return world.setup === null
        ? world
        : withChat(
            { ...world, setup: { ...world.setup, opened: world.setup.opened + 1 } },
            { pages: firstPages(chat.rooms) },
          );
  }
}

/** What a person would call the lines `rule` is about. */
const linesAt = ({ how, pattern }: ChatRule): string =>
  how === "form"
    ? `players' lines like “${inWords(pattern)}”`
    : how === "whole"
      ? `lines like “${inWords(pattern)}”`
      : `lines that begin with “${fixedStart(pattern).trim()}”`;

/** `set` for `server` in the place of what was known, with what was done as an event. */
function changed(
  world: World,
  server: ServerId,
  set: RuleSet,
  phrase: string,
  who?: string,
): World {
  const next = withChat(world, { sets: { ...world.chat?.sets, [server]: set } });
  return happened(next, {
    kind: "preset",
    phrase: `${phrase} in ${serverOf(server).name}'s chat rules`,
    bot: null,
    ...(who === undefined ? {} : { who }),
  });
}

/** `rules` with `one` in its place, or as the last of its kind that could catch the same lines. */
export function withRule(rules: readonly ChatRule[], one: ChatRule): readonly ChatRule[] {
  const before = rules.find(({ id }) => id === one.id);
  if (before !== undefined && before.how === one.how) {
    return rules.map((rule) => (rule === before ? one : rule));
  }
  const others = rules.filter((rule) => rule !== before);
  // A longer start comes before the shorter one that would catch its lines too.
  const start = fixedStart(one.pattern);
  const wider = others.findIndex(
    ({ how, pattern }) =>
      one.how === "start" && how === "start" && start.startsWith(fixedStart(pattern)),
  );
  const last = others.findLastIndex(({ how }) => how === one.how);
  const at = wider === -1 ? last + 1 : wider;
  return [...others.slice(0, at), one, ...others.slice(at)];
}

const named = (world: World, prefix: string): string => `${prefix}-${world.nextId}`;

function suggested(
  world: World,
  server: ServerId,
  { rule, who }: Pick<Suggested, "rule" | "who">,
): World {
  const id = named(world, "suggested");
  const next = withChat(world, {
    suggested: [
      ...(world.chat?.suggested ?? []),
      { id, server, rule: { ...rule, id: `rule-${id}` }, who, at: world.clock },
    ],
  });
  return happened(next, {
    kind: "preset",
    phrase: `suggested what ${linesAt(rule)} are in ${serverOf(server).name}'s chat`,
    bot: null,
    who,
  });
}

/** `world` after what a person did about the chat's lines. */
export function chatDone(world: World, action: ChatAction): World {
  const { chat } = world;
  if (chat === null) {
    return world;
  }
  switch (action.do) {
    case "make":
      return madeInChat(world, action.what);
    case "keep-class": {
      const set = setOf(world, action.server);
      const { one } = action;
      const isNew = classOf(set, one.id) === null;
      return changed(
        world,
        action.server,
        {
          ...set,
          classes: isNew
            ? [...set.classes, one]
            : set.classes.map((other) => (other.id === one.id ? one : other)),
        },
        `${isNew ? "added" : "changed"} the class “${one.name}”`,
      );
    }
    case "delete-class": {
      const set = setOf(world, action.server);
      const name = classOf(set, action.id)?.name ?? "";
      return changed(
        world,
        action.server,
        {
          classes: set.classes.filter(({ id }) => id !== action.id),
          rules: set.rules.filter(({ gives }) => gives !== action.id),
        },
        `deleted the class “${name}”`,
      );
    }
    case "keep-rule": {
      const before = setOf(world, action.server);
      const { brings } = action;
      const set =
        brings === undefined ? before : { ...before, classes: [...before.classes, brings] };
      const isNew = !set.rules.some(({ id }) => id === action.one.id);
      const gives = classOf(set, action.one.gives)?.name ?? "";
      return changed(
        world,
        action.server,
        { ...set, rules: withRule(set.rules, action.one) },
        `${isNew ? "said" : "changed"} that ${linesAt(action.one)} are “${gives}”`,
      );
    }
    case "move-rule": {
      const set = setOf(world, action.server);
      const one = set.rules.find(({ id }) => id === action.id);
      const alike = set.rules.filter(({ how }) => how === one?.how);
      const other = one === undefined ? undefined : alike[alike.indexOf(one) + action.by];
      if (one === undefined || other === undefined) {
        return world;
      }
      return changed(
        world,
        action.server,
        {
          ...set,
          rules: set.rules.map((rule) => (rule === one ? other : rule === other ? one : rule)),
        },
        `moved the rule for ${linesAt(one)} ${action.by === -1 ? "up" : "down"}`,
      );
    }
    case "delete-rule": {
      const set = setOf(world, action.server);
      const one = set.rules.find(({ id }) => id === action.id);
      return one === undefined
        ? world
        : changed(
            world,
            action.server,
            { ...set, rules: set.rules.filter((rule) => rule !== one) },
            `took away the rule for ${linesAt(one)}`,
          );
    }
    case "suggest":
      return suggested(world, action.server, { ...action, who: world.me });
    case "answer": {
      const one = chat.suggested.find(({ id }) => id === action.id);
      if (one === undefined) {
        return world;
      }
      const next = withChat(world, {
        suggested: chat.suggested.filter((other) => other !== one),
      });
      const set = setOf(next, one.server);
      const phrase = `${one.who}'s suggestion for ${linesAt(one.rule)}`;
      return action.takes
        ? changed(
            next,
            one.server,
            { ...set, rules: withRule(set.rules, one.rule) },
            `took ${phrase}`,
          )
        : happened(next, { kind: "preset", phrase: `declined ${phrase}`, bot: null });
    }
    case "load": {
      const before = pagesOf(chat, action.bot);
      return withChat(world, {
        pages: { ...chat.pages, [action.bot]: { ...before, count: before.count + action.pages } },
      });
    }
    case "mine": {
      // What isn't kept is forgotten with the first thing somebody sets in a new start of the app.
      const own = mineOf(world, action.isKept);
      const opened = world.setup?.opened ?? 0;
      return withChat(world, {
        mine: { ...chat.mine, [world.me]: { ...own, ...action.change, opened } },
      });
    }
    case "looks":
      return withChat(world, { looks: { ...chat.looks, [action.key]: action.looks } });
    case "edition":
      return {
        ...withBot(world, action.bot, (bot) => ({ ...bot, edition: action.edition })),
        accounts: world.accounts.map((one) =>
          one.name === action.bot ? { ...one, edition: action.edition } : one,
        ),
      };
    case "become": {
      const isOwner = action.persona === "admin";
      return {
        ...world,
        persona: action.persona,
        me: isOwner ? "alex" : "kim",
        setup: world.setup === null ? null : { ...world.setup, role: isOwner ? "Owner" : "Member" },
      };
    }
  }
}
