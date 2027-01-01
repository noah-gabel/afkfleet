// What a bot's page says of a job or a background task that an admin made, while it runs: its own sentence and
// its numbers, played from its script.
import type { JobSetup } from "../d3/own";
import { count, countdown, money } from "../shared/format";
import { clockWords } from "../shared/world/schedule";
import type { Bot } from "../shared/world/types";
import { type Played, sentence } from "./rhai/play";
import { madeOf, madeValues, played, pressesOn } from "./shelf";
import type { Made } from "./types";

/** It's played for two hours, and then again. */
const LOOP_S = 7_200;

function runOf(bot: Bot, setup: JobSetup, clock: number) {
  const made = madeOf(setup.job);
  if (made === null || made.does === "steps") {
    return null;
  }
  const since = Math.max(0, clock - bot.since);
  const began = clock - (since % LOOP_S);
  const presses = pressesOn(bot.name)
    .filter(({ at }) => at >= began)
    .map(({ at, key }) => ({ at: at - began, key }));
  const run = played(made, madeValues(setup, setup.job), LOOP_S, presses);
  return { made, run, at: clock - began, rounds: Math.floor(since / LOOP_S) };
}

/** What it did since it began, for whoever may change it. */
export function logOf(bot: Bot, setup: JobSetup, clock: number) {
  const made = madeOf(setup.job);
  if (made === null) {
    return null;
  }
  const since = Math.max(0, clock - bot.since);
  const at = since % LOOP_S;
  const run = played(made, madeValues(setup, setup.job), LOOP_S, []);
  return { made, since: clock - at, moments: run.moments.filter((one) => one.at <= at) };
}

/** Its sentence of now; null where it says none. */
export function madeStatus(bot: Bot, setup: JobSetup, clock: number): string | null {
  const now = runOf(bot, setup, clock);
  if (now === null) {
    return madeOf(setup.job) === null ? null : "Goes through its steps";
  }
  const { made, run, at } = now;
  return run.broke !== null && run.broke.at <= at
    ? "Stopped: its script has a mistake"
    : (sentence(made, run.shown, at) ?? "Running");
}

/** `made`'s numbers after `at` seconds of `run`. */
export const countersOf = (
  made: Pick<Made, "counts">,
  run: Pick<Played, "counts">,
  at: number,
  rounds = 0,
): { label: string; value: string }[] =>
  made.counts.map(({ key, label, is }) => {
    const all = run.counts.filter((one) => one.key === key);
    const sum = (all.findLast((one) => one.at <= at)?.sum ?? 0) + rounds * (all.at(-1)?.sum ?? 0);
    return { label, value: is === "money" ? money(sum) : count(sum) };
  });

export function madeCounters(bot: Bot, setup: JobSetup, clock: number) {
  const now = bot.state === "online" ? runOf(bot, setup, clock) : null;
  const made = madeOf(setup.job);
  return now === null
    ? (made?.counts ?? []).map(({ label, is }) => ({
        label,
        value: is === "money" ? money(0) : "0",
      }))
    : countersOf(now.made, now.run, now.at, now.rounds);
}

/** When a made background task's turn comes, in a line. */
export function madeTaskState(
  bot: Bot,
  setup: JobSetup,
  id: string,
  clock: number,
): { text: string; isRunning: boolean } {
  const made = madeOf(id);
  const values = madeValues(setup, id);
  if (made === null || bot.state !== "online") {
    return { text: "when it's online", isRunning: false };
  }
  switch (made.wants) {
    case "every": {
      const every = Math.max(60, Number(values.every ?? 10) * 60);
      const at = (clock - bot.since) % every;
      return clock - bot.since > every && at < 8
        ? { text: "Running…", isRunning: true }
        : { text: `next in ${countdown(every - at)}`, isRunning: false };
    }
    case "time": {
      const at =
        (values.at as { at?: { hour: number; minute: number } } | undefined)?.at ?? values.at;
      return {
        text:
          at === undefined
            ? "once a day"
            : `next at ${clockWords(at as { hour: number; minute: number })}`,
        isRunning: false,
      };
    }
    case "full":
      return { text: "when the inventory is full", isRunning: false };
    case "asked":
      return { text: "when somebody presses its button", isRunning: false };
  }
}
