// Whether a bot's server has a preset, and what it brings. That shows for everyone who may see the bot: there's
// no switch (D9-3).
import { serverFor } from "./world/known";
import { allows, isEmpty, NO_DETAILS, readsOf } from "./world/presets";
import type { TaskKind } from "./world/turnTypes";
import type { Bot } from "./world/types";
import { hasPreset, useWorld } from "./world/world";

/** `none`: the bot goes by no preset. */
export type PresetState = "on" | "none";

/** How it is with the preset of a bot, for this person. */
export function usePreset(): (bot: Pick<Bot, "name" | "server">) => PresetState {
  const { world } = useWorld();
  return (bot) => {
    const server = serverFor(world, bot);
    if (server !== null) {
      return isEmpty(server.known) ? "none" : "on";
    }
    return hasPreset(bot) ? "on" : "none";
  };
}

/** Whether `bot`'s preset says how to do `kind`, and shows for the person. */
export function useBrings(): (bot: Bot) => (kind: TaskKind) => boolean {
  const presetOf = usePreset();
  const { world } = useWorld();
  return (bot) => {
    const isOn = presetOf(bot) === "on";
    const known = serverFor(world, bot)?.known ?? null;
    return (kind) => isOn && (known === null || allows(known, kind));
  };
}

/** Which of `bot`'s values its preset reads, for this person. */
export function useReads(): (bot: Bot) => { balance: boolean; stars: boolean } {
  const presetOf = usePreset();
  const { world } = useWorld();
  return (bot) => {
    // One that was never online has shown nothing yet.
    if (presetOf(bot) !== "on" || bot.unseen === true) {
      return { balance: false, stars: false };
    }
    const { known, real } = serverFor(world, bot) ?? { known: NO_DETAILS, real: null };
    return real === null ? { balance: true, stars: true } : readsOf(known, real);
  };
}
