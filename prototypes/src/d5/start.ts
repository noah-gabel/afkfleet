// The fake fleet D5 starts with, the same in its four options: D4's, seen by the fleet's Owner. BerryBot's
// payout arrived six minutes ago and is buried under adverts, Fieldmouse whispered to it three minutes ago,
// and HugoSMP's preset knows every kind of line but the vote adverts.
import { planOf } from "../d3/start";
import { startPage } from "../d4/start";
import type { ChatOption } from "../frame/choices";
import { timeOfDay } from "../shared/format";
import {
  byPlugin,
  type Coming,
  DONE_BY_PLAYER,
  HEARD_BY,
  PAID_TO,
  SAID_BY_CONSOLE,
  VOTE,
} from "../shared/world/hugoChat";
import { HUGO_KNOWN, HUGO_RULES, KNOWN_ALONE } from "../shared/world/hugoRules";
import { firstPages, hourBefore, plainLines } from "../shared/world/room";
import type { BotTurns, Exchange } from "../shared/world/turnTypes";
import type { Bot, FleetEvent, World } from "../shared/world/types";

const PAID = 300_000_000;
/** How long ago, in seconds, each part of the story was. */
const PAID_AGO = 6 * 60;
const WHISPERED_AGO = 3 * 60;
/** Until when somebody had looked at the chat before. */
const LOOKED_AGO = 10 * 60;
/** What it has earned since its payout. */
const EARNED_SINCE = 2_496_000;

const WHY = "it had more than 300,00M";

/** The Admin of the other topics' data whose Member's bot isn't needed here. */
const NOT_HERE = "KelpBot";

/** BerryBot's job with its payout to Trader22, and the one it just made. */
function paidOut(turns: BotTurns, clock: number): BotTurns {
  const own =
    turns.own.face === "a"
      ? { ...turns.own, payout: { ...turns.own.payout, to: PAID_TO } }
      : turns.own;
  const at = clock - PAID_AGO;
  const payout: readonly Omit<Exchange, "id">[] = [
    { at: at + 2, sent: false, kind: "paid", text: "", detail: `You paid ${PAID_TO} 300,00M` },
    { at, sent: true, kind: "/pay", text: "/pay", detail: `/pay ${PAID_TO} ${PAID}` },
  ];
  const exchanges = [
    ...turns.exchanges.filter((one) => one.at > at),
    ...payout,
    ...turns.exchanges.filter((one) => one.at <= at),
  ].map((one, nth, all) => ({
    ...one,
    text: one.kind === "paid" ? "The server confirmed the payout" : one.text,
    id: all.length - nth,
  }));
  return {
    ...turns,
    own,
    plan: planOf(own),
    exchanges,
    paid: { ...turns.paid, payout: { money: PAID, at, why: WHY } },
  };
}

const system = (ago: number, text: string, only?: string): Coming => ({
  t: -ago,
  level: 1,
  kind: "system",
  from: null,
  text,
  ...(only === undefined ? {} : { only }),
});

/** What the hour before had beside the usual: what was said to BerryBot, its money, and what people sent. */
const STORY: readonly Coming[] = [
  {
    t: -2_470,
    level: 1,
    kind: "whisper",
    from: "Trader22",
    text: "do you sell your berries?",
    only: HEARD_BY,
  },
  { t: -2_052, level: 1, kind: "own", from: null, text: "/fly", only: HEARD_BY },
  system(2_051, "[Server] You may not use /fly here.", HEARD_BY),
  { t: -2_600, level: 1, ...SAID_BY_CONSOLE },
  system(1_705, byPlugin("Fieldmouse", "are you a bot?"), HEARD_BY),
  { t: -1_502, level: 1, kind: "chat", from: "NightOwl", text: "is BerryBot afk?" },
  system(1_141, "[Bank] Trader22 paid you 5,00M", HEARD_BY),
  { t: -905, level: 1, kind: "own", from: null, text: "back in an hour", only: HEARD_BY },
  // The server sends it to everybody, the bot itself among them.
  { t: -904, level: 1, kind: "chat", from: HEARD_BY, text: "back in an hour", only: HEARD_BY },
  { t: -700, level: 1, ...DONE_BY_PLAYER },
  {
    t: -WHISPERED_AGO,
    level: 1,
    kind: "whisper",
    from: "Fieldmouse",
    text: "are you a bot?",
    only: HEARD_BY,
  },
];
/** Who had it sent those. */
const SENT_BY: Readonly<Record<string, string>> = { "/fly": "sam", "back in an hour": "alex" };

const withPayout = (bot: Bot, clock: number): Bot =>
  bot.name !== HEARD_BY || bot.turns === null
    ? bot
    : { ...bot, balance: EARNED_SINCE, turns: paidOut(bot.turns, clock) };

/** The world D5's `option` starts in, for the Owner: the bar makes a Member of them. */
export function startChat(option: ChatOption): World {
  const page = startPage("admin", "member");
  const { clock } = page;
  const paid: FleetEvent = {
    id: 0,
    day: 0,
    time: timeOfDay(clock - PAID_AGO),
    kind: "payout",
    subject: HEARD_BY,
    phrase: `paid out 300,00M to ${PAID_TO}: ${WHY}`,
    who: null,
    bot: HEARD_BY,
  };
  const world: World = {
    ...page,
    bots: page.bots.filter(({ name }) => name !== NOT_HERE).map((bot) => withPayout(bot, clock)),
    people: page.people.map((one) =>
      one.name === "alex"
        ? { ...one, role: "Owner" }
        : one.name === "sam"
          ? { ...one, role: "Admin", bots: "Owns Miner_2" }
          : one,
    ),
    events: [...page.events.filter(({ bot }) => bot !== NOT_HERE), paid]
      .toSorted((one, other) => one.day - other.day || other.time.localeCompare(one.time))
      .map((event, at) => ({ ...event, id: at + 1 })),
    setup: page.setup === null ? null : { ...page.setup, role: "Owner" },
    chat: {
      rooms: {},
      sets:
        option === "c"
          ? { hugo: HUGO_KNOWN, example: KNOWN_ALONE, creative: KNOWN_ALONE }
          : { hugo: HUGO_RULES },
      suggested: [],
      prefix: VOTE,
      burst: 0,
      soon: [],
      ahead: 0,
      told: {},
      mine: {},
      lookedAt: 0,
      pages: {},
    },
  };
  const made = hourBefore(world, STORY);
  if (made.chat === null) {
    return made;
  }
  const others = Object.fromEntries(
    made.bots.flatMap((bot) =>
      made.chat?.rooms[bot.name] === undefined
        ? [[bot.name, plainLines(bot, bot.chat, made)] as const]
        : [],
    ),
  );
  const own = (made.chat.rooms[HEARD_BY] ?? []).map((line) => {
    const by = line.kind === "own" ? SENT_BY[line.text] : undefined;
    return by === undefined ? line : { ...line, by };
  });
  const rooms = { ...others, ...made.chat.rooms, [HEARD_BY]: own };
  return {
    ...made,
    chat: {
      ...made.chat,
      rooms,
      pages: firstPages(rooms),
      lookedAt: own.findLast(({ at }) => at <= clock - LOOKED_AGO)?.id ?? 0,
    },
  };
}
