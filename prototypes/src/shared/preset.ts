// Whether a bot's server has a preset, and whether this person has it switched on. A preset is each
// user's own switch (D1-3): with it off the bot goes on, and only this person's screen leaves things out.
import { usePresetSwitch } from "../frame/preset";
import type { Bot } from "./world/types";
import { hasPreset } from "./world/world";

/** `none`: the bot's server has no preset. */
export type PresetState = "on" | "off" | "none";

/** How it is with the preset of a bot's server, for this person. */
export function usePreset(): (bot: Pick<Bot, "server">) => PresetState {
  const { on } = usePresetSwitch();
  return (bot) => (hasPreset(bot) ? (on ? "on" : "off") : "none");
}
