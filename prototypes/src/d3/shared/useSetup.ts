// One option's setup of a bot, and how a card changes it: the change is kept in the fake world, turned
// into what the engine runs, and put into the bot's timeline where it's worth a line.
import { useCallback } from "react";
import type { Bot } from "../../shared/world/types";
import { useWorld } from "../../shared/world/world";
import type { Own } from "../own";
import { planOf } from "../start";

type Of<F extends Own["face"]> = Extract<Own, { face: F }>;

function isOf<F extends Own["face"]>(own: Own | undefined, face: F): own is Of<F> {
  return own?.face === face;
}

export type Change<F extends Own["face"]> = (
  own: Of<F>,
  /** For the timeline: "changed what AfkBot1 does". `from`: the bot it was taken from. */
  said?: { phrase: string; from?: string },
) => void;

/** `bot`'s setup in the option `face`. */
export function setupOf<F extends Own["face"]>(bot: Bot, face: F): Of<F> {
  const own = bot.turns?.own;
  if (!isOf(own, face)) {
    throw new Error(`${bot.name} has no setup of option ${face}`);
  }
  return own;
}

/** `bot`'s setup in the option `face`, and how to change it. */
export function useSetup<F extends Own["face"]>(bot: Bot, face: F): [Of<F>, Change<F>] {
  const { act } = useWorld();
  const change = useCallback<Change<F>>(
    (own, said) => act({ type: "set-up", bot: bot.name, own, plan: planOf(own), ...said }),
    [act, bot.name],
  );
  return [setupOf(bot, face), change];
}
