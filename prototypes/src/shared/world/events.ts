// What happened before the prototype opened: about 40 events people caused (the audit log's), and
// what the bots did by themselves (the timelines' and the activity's). All of it is made up.
import type { EventKind, FleetEvent } from "./types";

type Draft = Omit<FleetEvent, "id">;

/** Something `who` did, `phrase` after the name. */
function by(
  day: number,
  time: string,
  kind: EventKind,
  who: string,
  phrase: string,
  bot: string | null = null,
): Draft {
  return { day, time, kind, subject: who, phrase, who, bot };
}

/** Something `bot` did, or that happened to it. */
function own(day: number, time: string, kind: EventKind, bot: string, phrase: string): Draft {
  return { day, time, kind, subject: bot, phrase, who: null, bot };
}

/** What the fleet's server did by itself. */
const server = (day: number, time: string, phrase: string, ended?: "denied"): Draft => ({
  day,
  time,
  kind: "safety",
  subject: "The server",
  phrase,
  who: null,
  bot: null,
  ...(ended === undefined ? {} : { ended }),
});

/** What happened to the person's own three bots; `me` is the person. */
function ownBots(me: string): Draft[] {
  return [
    own(0, "14:00", "sale", "BerryBot", "sold 3.840 sweet berries in an hour for 2,50M"),
    own(0, "13:00", "sale", "BerryBot", "sold 3.712 sweet berries in an hour for 2,41M"),
    own(0, "12:40", "payout", "BerryBot", "paid out 5,00M"),
    own(0, "12:00", "sale", "BerryBot", "sold 3.840 sweet berries in an hour for 2,50M"),
    own(0, "11:20", "connection", "BerryBot", "is back online after 35 s"),
    own(0, "11:19", "connection", "BerryBot", "was disconnected: the server restarted"),
    own(0, "11:00", "sale", "BerryBot", "sold 3.584 sweet berries in an hour for 2,33M"),
    by(0, "08:02", "bot", me, "started BerryBot", "BerryBot"),
    by(1, "23:10", "bot", me, "stopped BerryBot", "BerryBot"),
    own(1, "20:15", "payout", "BerryBot", "paid out 5,00M"),
    by(1, "18:00", "job", me, "changed BerryBot's job from AFK to Sell", "BerryBot"),
    own(0, "11:20", "connection", "AfkBot1", "is back online after 41 s"),
    own(0, "11:19", "connection", "AfkBot1", "was disconnected: the server restarted"),
    own(0, "03:13", "connection", "AfkBot1", "is back online after 40 s"),
    own(0, "03:12", "connection", "AfkBot1", "was kicked: “You were idle for too long”"),
    own(0, "00:05", "sale", "AfkBot1", "collected 12 stars for playing a whole day"),
    own(1, "15:40", "connection", "AfkBot1", "is back online after 38 s"),
    own(1, "15:39", "connection", "AfkBot1", "was disconnected: the connection timed out"),
    by(1, "09:15", "bot", me, "started AfkBot1", "AfkBot1"),
    own(2, "22:30", "payout", "AfkBot1", "paid out 1,20M"),
    by(2, "19:44", "job", me, "changed AfkBot1's job from Mine to AFK", "AfkBot1"),
    by(2, "19:43", "bot", me, "stopped AfkBot1", "AfkBot1"),
    by(1, "22:14", "bot", me, "stopped SpareAlt", "SpareAlt"),
    own(1, "21:30", "sale", "SpareAlt", "sold 640 stone for 96,0K"),
    own(1, "21:02", "connection", "SpareAlt", "is back online after 52 s"),
    own(1, "21:01", "connection", "SpareAlt", "was disconnected: the server restarted"),
    by(1, "17:20", "bot", me, "started SpareAlt", "SpareAlt"),
    by(1, "17:19", "job", me, "changed SpareAlt's job from AFK to Place", "SpareAlt"),
    own(2, "20:10", "payout", "SpareAlt", "paid out 800,0K"),
    by(2, "19:02", "bot", me, "started SpareAlt", "SpareAlt"),
    by(2, "18:58", "account", me, "linked the account SpareAlt", "SpareAlt"),
    by(5, "18:31", "account", me, "linked the account AfkBot1", "AfkBot1"),
    by(5, "18:20", "account", me, "linked the account BerryBot", "BerryBot"),
  ];
}

/** What only an admin sees beside that: two more bots, and everybody's actions. */
const WHOLE_FLEET: readonly Draft[] = [
  own(0, "13:30", "bot", "Miner_2", "changed to its third pickaxe"),
  own(0, "12:10", "connection", "Miner_2", "is back online after 44 s"),
  own(0, "12:09", "connection", "Miner_2", "was disconnected: the connection timed out"),
  by(0, "10:05", "bot", "sam", "started Miner_2", "Miner_2"),
  by(0, "10:04", "job", "sam", "changed Miner_2's job from AFK to Mine", "Miner_2"),
  by(1, "22:50", "bot", "sam", "stopped Miner_2", "Miner_2"),
  own(1, "19:20", "bot", "Miner_2", "changed to its second pickaxe"),
  by(1, "18:30", "access", "sam", "gave alex the right to control Miner_2", "Miner_2"),
  by(2, "20:15", "bot", "sam", "started Miner_2", "Miner_2"),
  by(2, "20:12", "account", "sam", "linked the account Miner_2", "Miner_2"),
  own(0, "09:41", "connection", "StarCollector", "waits: its machine went offline"),
  own(0, "09:00", "sale", "StarCollector", "collected 48 stars in an hour"),
  own(0, "08:00", "sale", "StarCollector", "collected 51 stars in an hour"),
  by(0, "07:58", "bot", "alex", "started StarCollector", "StarCollector"),
  by(1, "23:11", "bot", "alex", "stopped StarCollector", "StarCollector"),
  own(1, "21:00", "payout", "StarCollector", "paid out 2,00M"),
  by(
    2,
    "17:05",
    "job",
    "alex",
    "changed StarCollector's job from AFK to Click-farm",
    "StarCollector",
  ),
  by(2, "16:40", "account", "alex", "linked the account StarCollector", "StarCollector"),
  // Nobody's bot.
  { ...by(0, "09:41", "agent", "machine-2", "went offline"), who: null },
  { ...by(1, "06:12", "agent", "machine-1", "came back online"), who: null },
  { ...by(1, "06:10", "agent", "machine-1", "went offline"), who: null },
  by(0, "14:12", "account", "robin", "linked the account AfkBot4, which waits for approval"),
  by(0, "13:55", "sign-in", "robin", "signed in from a new device"),
  by(0, "13:50", "people", "robin", "joined with alex's invite"),
  by(0, "10:31", "people", "alex", "invited someone as a Member"),
  by(0, "08:00", "sign-in", "alex", "signed in"),
  by(1, "21:48", "sign-in", "kim", "signed in"),
  { ...by(1, "21:47", "sign-in", "kim", "entered a wrong 2FA code"), ended: "failed" },
  by(1, "16:20", "server", "sam", "added the server Example Creative"),
  by(1, "19:10", "people", "mia", "joined with sam's invite"),
  by(1, "18:40", "people", "sam", "invited someone as a Member"),
  by(5, "17:09", "people", "alex", "made sam an Admin"),
  by(5, "17:06", "people", "sam", "joined with alex's invite"),
  by(5, "17:02", "people", "alex", "invited someone as a Member"),
  {
    ...by(0, "11:02", "bot", "kim", "tried to stop StarCollector", "StarCollector"),
    ended: "denied",
  },
  server(0, "03:30", "deleted 1.204 lines of chat older than 30 days"),
  server(1, "02:14", "signed kim out of every PC: an old sign-in was used again", "denied"),
  server(2, "23:05", "let nobody in as kim for 15 minutes: ten wrong passwords", "denied"),
  server(3, "18:58", "turned a machine away that it doesn't know", "denied"),
  server(4, "11:20", "began to use a new key for what it keeps secret"),
  by(1, "12:30", "script", "alex", "changed the script “Collect stars”"),
  by(2, "21:10", "access", "alex", "let kim see StarCollector", "StarCollector"),
  by(2, "17:00", "script", "alex", "added the script “Collect stars”"),
  by(2, "15:25", "server", "alex", "changed the chat format of Example Survival"),
  by(3, "20:40", "sign-in", "sam", "set up 2FA again"),
  by(3, "20:38", "people", "alex", "took back an invite"),
  by(3, "19:05", "agent", "sam", "added machine-2"),
  by(3, "18:15", "server", "sam", "added the server Example Survival"),
  by(5, "18:05", "people", "kim", "joined with sam's invite"),
  by(5, "17:50", "people", "sam", "invited someone as a Member"),
  by(5, "17:30", "server", "sam", "added the server HugoSMP"),
  by(5, "17:12", "agent", "sam", "added machine-1"),
];

/** The latest first. */
function newestFirst(drafts: readonly Draft[]): FleetEvent[] {
  return drafts
    .toSorted((one, other) => one.day - other.day || other.time.localeCompare(one.time))
    .map((draft, at) => ({ ...draft, id: at + 1 }));
}

/** The events the user `me` starts with. */
export function pastEvents(me: string, wholeFleet: boolean): FleetEvent[] {
  return newestFirst(wholeFleet ? [...ownBots(me), ...WHOLE_FLEET] : ownBots(me));
}

/** The midnight before the prototype opened: Wednesday, 23 December. */
const START = Date.UTC(2026, 11, 23);
const DAY = 24 * 3_600;

/** The date `day` days before the one of the world's `clock`: `23 December`, or short `Wed 23 Dec`. */
export function dateOf(clock: number, day = 0, short = false): string {
  const date = new Date(START + (Math.floor(clock / DAY) - day) * DAY * 1_000);
  return date.toLocaleDateString("en-GB", {
    timeZone: "UTC",
    day: "numeric",
    ...(short ? { month: "short", weekday: "short" } : { month: "long" }),
  });
}

/** A day's name, `day` days before the one of the world's `clock`. */
export function dayName(day: number, clock: number): string {
  return day === 0 ? "Today" : day === 1 ? "Yesterday" : dateOf(clock, day);
}

/** What `event` says in full. */
export function sentence(event: FleetEvent): string {
  return `${event.subject} ${event.phrase}`;
}

/**
 * Whether the audit log holds `event`: what a person or an agent did, not a bot's own doings. What a bot
 * is told to type is among them, whoever changed it.
 */
export function isAudited(event: FleetEvent): boolean {
  return (
    event.who !== null ||
    event.kind === "agent" ||
    event.kind === "preset" ||
    event.kind === "safety"
  );
}
