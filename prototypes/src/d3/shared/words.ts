// The words for what a bot is doing, the same in all three options: who has the bot, what's paused
// meanwhile, and when each thing comes next. No word of a script's own is ever among them.
import { machineOf, whenHandedBack } from "../../shared/bot/state";
import { amount, count, countdown, money, span } from "../../shared/format";
import { isOnSpot } from "../../shared/world/post";
import { awayWords, cityOf, momentAt, momentWords } from "../../shared/world/schedule";
import { mainProblem, rests } from "../../shared/world/turns";
import type { BotTurns, Main, Tally, Task, TaskKind, Turn } from "../../shared/world/turnTypes";
import type { Bot } from "../../shared/world/types";

/** What each task is called, on a button and while it has the bot. */
export const TASKS: Record<TaskKind, { name: string; now: string; doing: string }> = {
  sell: { name: "Sell", now: "Sell now", doing: "Selling" },
  payout: { name: "Pay out", now: "Pay out now", doing: "Paying out" },
  eat: { name: "Eat", now: "Eat now", doing: "Eating" },
  stars: { name: "Stars to spawners", now: "Buy spawners now", doing: "Buying spawners" },
  auction: { name: "Auction", now: "List now", doing: "Listing at auction" },
  balance: { name: "Check balance", now: "Check balance", doing: "Checking the balance" },
  held: { name: "Sell the held item", now: "Sell the held item", doing: "Listing the held item" },
  drop: { name: "Drop", now: "Drop now", doing: "Dropping items" },
  vendor: { name: "Collect stars", now: "Collect now", doing: "Collecting stars" },
};

/** `doing` in the middle of a sentence. */
export function lower(text: string): string {
  return text.charAt(0).toLowerCase() + text.slice(1);
}

/** What `main` is called while something else has the bot. */
function pausedWords(main: Main): string {
  switch (main.kind) {
    case "stand":
      return "then it stands still again";
    case "click":
      return main.button === "right" ? "farming is paused" : "hitting is paused";
    case "mine":
      return "mining is paused";
    case "place":
      return "placing is paused";
  }
}

/** The main activity, going on. */
export function mainWords(main: Main, turns: BotTurns): string {
  switch (main.kind) {
    case "stand":
      return main.moves ? "Staying online, moving a little every 45 s" : "Standing still, online";
    case "click": {
      const button = main.button === "right" ? "right-click" : "left-click";
      const use = turns.front.use?.toLowerCase();
      if (main.button === "right" && use !== undefined) {
        return `Farming ${use}`;
      }
      return main.everyMs === null
        ? `Holding ${button}`
        : `A ${button} every ${everyMs(main.everyMs)}`;
    }
    case "mine":
      return `Mining ${turns.front.block.toLowerCase()}`;
    case "place":
      return `Placing ${main.block.toLowerCase()}`;
  }
}

/** A pace: `600 ms`, `1,5 s`. */
export function everyMs(ms: number): string {
  return ms < 1_000 ? `${ms} ms` : `${String(ms / 1_000).replace(".", ",")} s`;
}

/** Why nothing goes on, while the bot isn't online; null while it is. */
export function notOnline(bot: Bot): string | null {
  const isAway = bot.state !== "online" && bot.state !== "taken";
  // D7: whoever played left it somewhere else, or took its tool: being back online isn't enough then.
  if (isAway && bot.gives === true && bot.endedBy === undefined && bot.turns?.plan.post) {
    if (bot.turns.offAt !== null && bot.turns.goesOnAt === null && !isOnSpot(bot.turns)) {
      return "Its job waits until somebody brings it back";
    }
    if (bot.turns.lacks !== undefined) {
      return `Its job waits for ${bot.turns.lacks.toLowerCase()} in its first slot`;
    }
  }
  switch (bot.state) {
    case "online":
      return null;
    case "reconnecting":
      return "Goes on as soon as it's back";
    case "waiting":
      return bot.noRoom === true
        ? "Begins when the fleet has a free place"
        : `Goes on when ${machineOf(bot)} is back`;
    case "starting":
      return "Begins when the bot is online";
    case "stopping":
    case "stopped":
      return bot.endedBy === undefined
        ? "Begins when you start the bot"
        : "Goes on when somebody starts it again";
    case "approval":
      return "An admin approves its account first";
    case "refused":
      return "An admin refused its account";
    case "unset":
      return "Nobody has said yet where it plays and what it does";
    case "taken":
      return whenHandedBack(bot);
  }
}

/** What a turn does, and for a payout why: `Selling…`, `Paying out, as 2 days were over…`. */
function runningWords({ kind, why }: Turn): string {
  return `${TASKS[kind].doing}${why === null ? "" : `, as ${why}`}…`;
}

/** Who has the bot and what's paused: `Selling… farming is paused`. Null when nobody has it. */
export function turnWords(turns: BotTurns): string | null {
  // One of many a minute is over before it's read: the line stays what it was.
  return turns.turn === null || turns.turn.quiet === true
    ? null
    : `${runningWords(turns.turn)} ${pausedWords(turns.plan.main)}`;
}

/** What `bot` is doing, in one line, whatever its state. */
export function doingLine(bot: Bot): string {
  const { turns } = bot;
  if (turns === null) {
    return "";
  }
  return (
    notOnline(bot) ??
    turnWords(turns) ??
    mainProblem(bot, turns.plan.main) ??
    mainWords(turns.plan.main, turns)
  );
}

export type Phase = "running" | "waiting" | "next" | "asked" | "away";

/** Which of the bot's numbers are known now. Only D4 has any that aren't. */
export interface Knows {
  balance: boolean;
  stars: boolean;
  hunger: boolean;
}
const KNOWS_ALL: Knows = { balance: true, stars: true, hunger: true };

/** How it is with the task `key` of `bot`: its phase, and that in words. */
export function taskState(
  bot: Bot,
  key: string,
  clock: number,
  knows = KNOWS_ALL,
): { phase: Phase; text: string } {
  const { turns } = bot;
  const task = turns?.plan.tasks.find((one) => one.key === key);
  if (turns === null || task === undefined) {
    return { phase: "asked", text: "" };
  }
  const away = notOnline(bot);
  if (away !== null) {
    return {
      phase: "away",
      text: task.when.at === "schedule" ? whileOff(turns, task, clock) : lower(away),
    };
  }
  if (turns.turn?.key === key) {
    const again = turns.waiting.some((one) => one.key === key);
    return {
      phase: "running",
      text: `${lower(runningWords(turns.turn))}${again ? " and once more after that" : ""}`,
    };
  }
  if (turns.waiting.some((one) => one.key === key)) {
    const by = turns.turn === null ? null : lower(TASKS[turns.turn.kind].doing);
    return { phase: "waiting", text: by === null ? "waiting" : `waiting: the bot is ${by}` };
  }
  if (turns.unsure?.key === key) {
    return { phase: "away", text: "stopped until you say that the last one arrived" };
  }
  if (rests(turns, task.kind)) {
    return {
      phase: "away",
      text: turns.offAt === null ? "waits with the job" : "waits until the bot is back on its spot",
    };
  }
  const due = turns.due[key];
  const nothing = turns.nothing[key];
  const next = due === undefined ? "" : countdown(due - clock);
  if (nothing !== undefined) {
    return { phase: "next", text: `${nothing}, looks again in ${next}` };
  }
  if (due !== undefined && turns.problem[key] !== undefined) {
    return { phase: "next", text: `next try in ${next}` };
  }
  switch (task.when.at) {
    case "asked":
      return { phase: "asked", text: "only when you press it" };
    case "every":
      return { phase: "next", text: `next in ${next}` };
    case "level":
      return { phase: "next", text: levelWords(bot, task, task.when.value, next, knows) };
    case "full":
      return { phase: "next", text: "when the inventory is full" };
    case "schedule":
      return {
        phase: "next",
        text: due === undefined ? "" : `next: ${nextWords(due, clock, task.when.schedule.at.zone)}`,
      };
  }
}

/** A schedule goes on while the bot is off: what comes due then has its turn once it's back. */
function whileOff({ due }: BotTurns, { key, when }: Task, clock: number): string {
  const at = due[key];
  if (at === undefined || when.at !== "schedule") {
    return "";
  }
  const { zone } = when.schedule.at;
  return at > clock
    ? `next: ${nextWords(at, clock, zone)}`
    : `was due ${momentWords(momentAt(at), zone)} (${cityOf(zone)}): it comes as soon as the bot is back`;
}

/** `Friday 25 Dec, 18:00 (Berlin), in 2 days`: when something comes, in the zone it was set in. */
export function nextWords(due: number, clock: number, zone: string): string {
  const [at, now] = [momentAt(due), momentAt(clock)];
  return `${momentWords(at, zone)} (${cityOf(zone)}), ${awayWords(at, now, zone)}`;
}

/**
 * How far a bot is from the level a task waits for; `next` is when it may act. How much it has is said only
 * while that's known.
 */
function levelWords(bot: Bot, task: Task, level: number, next: string, knows: Knows): string {
  switch (task.kind) {
    case "payout":
      if (!knows.balance) {
        return `pays out from ${amount(level)} on. How much it has isn't known now`;
      }
      return bot.balance > level
        ? `has ${money(bot.balance)}, pays out in ${next}`
        : `has ${money(bot.balance)} of ${amount(level)}`;
    case "eat":
      return knows.hunger ? `hunger ${bot.hunger}, eats below ${level}` : `eats below ${level}`;
    case "stars":
      return knows.stars
        ? `has ${count(bot.stars)} of ${count(level)} stars`
        : `buys once it has ${count(level)} stars`;
    default:
      return "";
  }
}

const NONE: Tally = { count: 0, money: 0, times: 0 };

/** What was done today under `key`. */
export function tallyOf(bot: Bot, key: string): Tally {
  return bot.turns?.tally[key] ?? NONE;
}

/** What a task did today, in a few words; null before its first time. */
export function doneToday(bot: Bot, key: string, kind: TaskKind): string | null {
  const { count: many, money: sum, times } = tallyOf(bot, key);
  if (times === 0 && many === 0) {
    return null;
  }
  switch (kind) {
    case "sell":
      return `sold ${count(many)} today for ${money(sum)}`;
    case "payout":
      // The last one stands beside it, with its reason.
      return times > 1 ? `paid out ${money(sum)} today` : null;
    case "eat":
      return `ate ${count(many)} today`;
    case "stars":
      return `${count(many)} spawners today`;
    case "auction":
      return `${count(many)} listed today, ${money(sum)} earned`;
    case "drop":
      return `dropped ${count(many)} today`;
    case "vendor":
      return `${count(many)} stars today`;
    case "balance":
    case "held":
      return null;
  }
}

/** For how long `bot` is online in a row. */
export function online(bot: Bot, clock: number): string {
  return bot.state === "online" ? span(clock - bot.since) : "0 s";
}
