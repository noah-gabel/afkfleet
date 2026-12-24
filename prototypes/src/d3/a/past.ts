// What option A's bots did before the prototype opened, so its numbers fit each other: a farm that fills
// the bag every three minutes, one sale each time, and what it sent and read for it. The other options
// start from D1's own history.
import { count, money, timeOfDay } from "../../shared/format";
import { hourOf } from "../../shared/world/change";
import { priceOf } from "../../shared/world/items";
import { FARM_WORLD } from "../../shared/world/post";
import type { BotTurns, Exchange, Post, Spot, Tally } from "../../shared/world/turnTypes";
import type { Bot, ChatLine, FleetEvent } from "../../shared/world/types";
import type { JobSetup } from "../own";
import { PLAIN_JOBS } from "./plan";

const MAIN = "AfkMain";
const HOUR = 3_600;
const DAY = 24 * HOUR;

/** What the farm gives a second, and what fits into BerryBot's bag beside what it keeps. */
export const FARM_PACE = 32 / 3;
const FULL = 1_920;
const EVERY = FULL / FARM_PACE;
/** Since its last sale it has filled what lies in its bag now. */
const LAST = 104;

const post = (spot: Spot, block = false): Post => ({
  world: FARM_WORLD,
  spot,
  block,
  room: 1,
  waitS: 10,
});

const FARM: Spot = { x: 131.5, y: 64, z: -297.5 };
const QUARRY: Spot = { x: 512.5, y: 12, z: 77.5 };
const TOWER: Spot = { x: -39.5, y: 71, z: 220.5 };
const GRINDER: Spot = { x: 9.5, y: 80, z: 14.5 };

const { payout } = PLAIN_JOBS;
const DAILY = "its schedule is every day at 20:00";

/** What each bot is set to. SpareAlt's payout is on, but its job has none: it comes back with Sell. */
export const JOB_SETUPS: Readonly<Record<string, Partial<JobSetup>>> = {
  BerryBot: {
    job: "sell",
    known: ["afk", "sell"],
    sell: { ...PLAIN_JOBS.sell, spot: post(FARM), items: ["Sweet berries"] },
    payout: { ...payout, on: true, to: MAIN, by: "above", above: 300_000_000 },
    eat: { on: true, below: 14 },
  },
  SpareAlt: {
    job: "place",
    known: ["afk", "sell", "place"],
    sell: { ...PLAIN_JOBS.sell, spot: post(TOWER), items: ["Stone"], meanwhile: "nothing" },
    place: { spot: post({ x: -40, y: 71, z: 218 }, true), block: "Stone", everyS: 2 },
    payout: {
      ...payout,
      on: true,
      to: MAIN,
      by: "schedule",
      schedule: { ...payout.schedule, days: "apart", since: payout.schedule.since - 2 },
    },
  },
  Miner_2: {
    job: "sell",
    known: ["afk", "sell"],
    sell: { ...PLAIN_JOBS.sell, spot: post(QUARRY), items: ["Stone"] },
    payout: {
      ...payout,
      on: true,
      to: MAIN,
      by: "schedule",
      schedule: { ...payout.schedule, at: { ...payout.schedule.at, hour: 20 } },
    },
    eat: { on: true, below: 14 },
  },
  StarCollector: {
    job: "click",
    known: ["afk", "click"],
    click: { spot: post(GRINDER), button: "left", how: "again", everyMs: 1_500 },
    eat: { on: true, below: 14 },
    stars: { on: true, from: 6_400 },
  },
};

/** The sales of a bot that sells `item`, the oldest first, back to `from` on the clock. */
function salesSince(from: number, clock: number, item: string) {
  const last = clock - LAST;
  const many = Math.floor((last - from) / EVERY) + 1;
  return Array.from({ length: Math.max(0, many) }, (_, at) => ({
    at: last - (many - 1 - at) * EVERY,
    count: FULL,
    money: FULL * priceOf(item),
  }));
}

type Sales = ReturnType<typeof salesSince>;

const total = (sales: Sales) => ({
  count: sales.reduce((sum, one) => sum + one.count, 0),
  money: sales.reduce((sum, one) => sum + one.money, 0),
});

const soldLine = (item: string) =>
  `You sold ${count(FULL)} ${item.toLowerCase()} for ${money(FULL * priceOf(item))}`;

/** What it sent and read for its sales, the newest first. */
function exchangesOf(sales: Sales, item: string): readonly Exchange[] {
  const text = soldLine(item);
  return sales
    .flatMap(({ at }): Omit<Exchange, "id">[] => [
      { at, sent: true, kind: "/sell", text: "/sell", detail: null },
      { at, sent: false, kind: "sold", text, detail: null },
    ])
    .map((one, at) => ({ ...one, id: at + 1 }))
    .toReversed();
}

/** What Miner_2 paid out yesterday, and what it has earned since, before today. */
const PAID = 128_160_000;
export const EVENING = 15_260_000;

/** When each selling bot came online today, and what it sells. */
const SELLERS: Readonly<Record<string, { from: number; item: string }>> = {
  BerryBot: { from: 9 * HOUR + 43 * 60, item: "Sweet berries" },
  Miner_2: { from: 10 * HOUR + 5 * 60, item: "Stone" },
};

const tally = (sold: { count: number; money: number }, times: number): Tally => ({
  ...sold,
  times,
});

/** What the bot `name` has behind it, as the engine keeps it. */
export function doneBefore(name: string, clock: number): Partial<BotTurns> {
  const seller = SELLERS[name];
  if (seller === undefined) {
    return OTHERS[name] ?? { front: farm("Sweet berries") };
  }
  const { from, item } = seller;
  const sales = salesSince(from, clock, item);
  const paid = { money: PAID, at: 20 * HOUR - DAY, why: DAILY };
  return {
    front: farm(item),
    at: name === "BerryBot" ? FARM : QUARRY,
    tally: { sell: tally(total(sales), sales.length), hold: tally({ count: 0, money: 0 }, 0) },
    sales: sales.filter((one) => clock - one.at <= HOUR),
    soldAt: clock - LAST,
    exchanges: exchangesOf(sales, item).slice(0, 200),
    ...(name === "BerryBot" ? {} : { paid: { payout: paid } }),
  };
}

const farm = (item: string) => ({ use: item, block: "Stone", falls: item, pace: FARM_PACE });

const OTHERS: Readonly<Record<string, Partial<BotTurns>>> = {
  SpareAlt: { front: farm("Stone"), at: TOWER },
  StarCollector: {
    tally: { click: { count: 0, money: 0, times: 4_020 } },
    front: { use: null, block: "Stone", falls: null },
    at: GRINDER,
  },
};

/** Its past events, with an hour's sales in one line and nothing a job of option A couldn't have done. */
export function pastOf(
  events: readonly FleetEvent[],
  bots: readonly Pick<Bot, "name">[],
  clock: number,
): readonly FleetEvent[] {
  const kept = events.flatMap(retold);
  const sold = bots.flatMap(({ name }) => {
    const seller = SELLERS[name];
    return seller === undefined ? [] : hoursOf(name, seller.item, seller.from, clock);
  });
  return [...kept, ...sold]
    .toSorted((one, other) => one.day - other.day || other.time.localeCompare(one.time))
    .map((event, at) => ({ ...event, id: at + 1 }));
}

/** An event of D1's as it happened in option A; none where it couldn't have. */
function retold(event: FleetEvent): readonly FleetEvent[] {
  const { bot, kind, day, phrase } = event;
  if (kind === "payout") {
    return bot === "SpareAlt"
      ? [{ ...event, phrase: `${phrase} to ${MAIN}: the button was pressed` }]
      : [];
  }
  if (kind === "sale" && phrase.includes("in an hour for")) {
    return [];
  }
  if (bot === "SpareAlt" && kind === "job") {
    return [{ ...event, time: "21:45", phrase: "changed SpareAlt's job from Sell to Place" }];
  }
  if (bot === "AfkBot1" && day === 2) {
    return [];
  }
  if (bot === "BerryBot" && phrase === "started BerryBot") {
    // What it has now is what it sold since, and the little it had before.
    return [{ ...event, time: "09:42" }];
  }
  if (bot !== "Miner_2") {
    return [event];
  }
  // sam set it up to sell when he linked it.
  if (phrase.includes("pickaxe")) {
    return day === 0
      ? []
      : [
          {
            ...event,
            time: "20:00",
            kind: "payout",
            phrase: `paid out ${money(PAID)} to ${MAIN}: ${DAILY}`,
          },
        ];
  }
  return kind === "job"
    ? [{ ...event, day: 2, time: "20:14", phrase: "changed Miner_2's job from AFK to Sell" }]
    : [event];
}

/** One line for each hour it sold in, the one that's still going on included. */
function hoursOf(name: string, item: string, from: number, clock: number): readonly FleetEvent[] {
  const sales = salesSince(from, clock, item);
  const what = item.toLowerCase();
  return [...new Set(sales.map((one) => hourOf(one.at)))].map((hour): FleetEvent => {
    const sold = total(sales.filter((one) => hourOf(one.at) === hour));
    const isNow = hour === hourOf(clock);
    const when = isNow ? "this hour" : "in an hour";
    return {
      id: 0,
      day: 0,
      time: timeOfDay(isNow ? clock - LAST : hour + HOUR),
      kind: "sale",
      subject: name,
      phrase: `sold ${count(sold.count)} ${what} ${when} for ${money(sold.money)}`,
      who: null,
      bot: name,
      ...(isNow ? { sums: { from: hour, what, ...sold, last: clock - LAST } } : {}),
    };
  });
}

const QUARRY_CHAT: readonly [string, string | null, string][] = [
  ["12:10", null, "Welcome back, Miner_2!"],
  ["12:18", "Player_7", "hey sam"],
  ["12:19", "Player_7", "ah, the bot"],
  ["13:02", null, "NightOwl found a rare star"],
  ["13:40", "NightOwl", "luck"],
  ["14:05", "Player_7", "anyone selling oak logs?"],
  ["14:11", null, "The shop changed its prices: sweet berries 650"],
  ["14:20", null, "The next restart is at 23:20"],
];

/** The chat `bot` has read, this hour's sales in one line. */
export function chatOf({ name, chat }: Bot, clock: number): readonly ChatLine[] {
  const seller = SELLERS[name];
  if (seller === undefined) {
    return chat;
  }
  const said =
    name === "Miner_2"
      ? QUARRY_CHAT.map(([time, from, text], id) => ({ id: id + 1, time, from, text }))
      : chat.filter((line) => !line.text.startsWith("You sold"));
  const text = soldLine(seller.item);
  const lines = salesSince(hourOf(clock), clock, seller.item).map((one) => ({
    time: timeOfDay(one.at),
    text,
  }));
  const from = hourOf(clock);
  return [
    ...said,
    { id: 100, time: timeOfDay(clock - LAST), from: null, text, many: { from, lines } },
  ];
}
