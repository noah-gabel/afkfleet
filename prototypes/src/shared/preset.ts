// Whether a bot's server has a preset, and what it brings. In D3 a preset is each user's own switch (D1-3):
// with it off the bot goes on, and only this person's screen leaves things out. In D9 there's no switch
// (D9-3): what the preset a bot goes by brings shows for everyone who may see the bot.
import { usePresetSwitch } from "../frame/preset";
import { serverFor } from "./world/known";
import { allows, isEmpty, NO_DETAILS, readsOf } from "./world/presets";

import type { TaskKind } from "./world/turnTypes";
import type { Bot } from "./world/types";
import { hasPreset, useWorld } from "./world/world";

/** `off`: only in D3. `none`: the bot goes by no preset. */
export type PresetState = "on" | "off" | "none";

/** How it is with the preset of a bot, for this person. */
export function usePreset(): (bot: Pick<Bot, "name" | "server">) => PresetState {
  const { on } = usePresetSwitch();
  const { world } = useWorld();
  return (bot) => {
    const server = serverFor(world, bot);
    if (server !== null) {
      return isEmpty(server.known) ? "none" : "on";
    }
    return hasPreset(bot) ? (on ? "on" : "off") : "none";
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
