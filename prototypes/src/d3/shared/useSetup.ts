// A bot's setup, and how a card changes it: the change is kept in the fake world, turned into what the engine
// runs, and put into the bot's timeline where it's worth a line.
import { useCallback } from "react";
import type { Bot } from "../../shared/world/types";
import { useWorld } from "../../shared/world/world";
import { planOfJobs } from "../a/plan";
import type { JobSetup } from "../own";

export type Change = (
  own: JobSetup,
  /** For the timeline: "changed what AfkBot1 does". `from`: the bot it was taken from. */
  said?: { phrase: string; from?: string },
) => void;

/** `bot`'s setup. */
export function setupOf(bot: Bot): JobSetup {
  const own = bot.turns?.own;
  if (own === undefined) {
    throw new Error(`${bot.name} has no setup`);
  }
  return own;
}

/** `bot`'s setup, and how to change it. */
export function useSetup(bot: Bot): [JobSetup, Change] {
  const { act } = useWorld();
  const change = useCallback<Change>(
    (own, said) => act({ type: "set-up", bot: bot.name, own, plan: planOfJobs(own), ...said }),
    [act, bot.name],
  );
  return [setupOf(bot), change];
}
