// Whether a bot's server has a preset, whether this person has it switched on, and what it brings. A preset
// is each user's own switch (D1-3): with it off the bot goes on, and only this person's screen leaves things
// out. In D9 what's known of a server can be a part of it, or change; elsewhere HugoSMP's is all there is.
import { usePresetSwitch } from "../frame/preset";
import { allows, hasDetails, readsOf } from "./world/presets";
import { serverFor } from "./world/servers";
import type { TaskKind } from "./world/turnTypes";
import type { Bot, ServerId } from "./world/types";
import { hasPreset, useWorld } from "./world/world";

/** `none`: the bot's server has no preset. */
export type PresetState = "on" | "off" | "none";

/** The person's own switch for the preset of `server`. HugoSMP's is the one the prototype's bar has too. */
export function useSwitchOf(): (server: ServerId) => { on: boolean; setOn: (on: boolean) => void } {
  const hugo = usePresetSwitch();
  const { world, act } = useWorld();
  return (server) =>
    server === "hugo"
      ? hugo
      : {
          on: world.presets?.on[server] === true,
          setOn: (on) => act({ type: "preset", server, on }),
        };
}

/** How it is with the preset of a bot's server, for this person. */
export function usePreset(): (bot: Pick<Bot, "server">) => PresetState {
  const switchOf = useSwitchOf();
  const { world } = useWorld();
  return (bot) => {
    const { server } = bot;
    const has = world.presets === null ? hasPreset(bot) : hasDetails(world.presets.servers[server]);
    return has ? (switchOf(server).on ? "on" : "off") : "none";
  };
}

/** Whether `bot`'s server lets it do `kind`, and the person has the preset on that says how. */
export function useBrings(): (bot: Bot) => (kind: TaskKind) => boolean {
  const presetOf = usePreset();
  const { world } = useWorld();
  return (bot) => {
    const isOn = presetOf(bot) === "on";
    const known = serverFor(world, bot)?.known ?? null;
    return (kind) => isOn && (known === null || allows(known, kind));
  };
}

/** Which of `bot`'s values its server's preset reads, for this person. */
export function useReads(): (bot: Bot) => { balance: boolean; stars: boolean } {
  const presetOf = usePreset();
  const { world } = useWorld();
  return (bot) => {
    if (presetOf(bot) !== "on") {
      return { balance: false, stars: false };
    }
    const server = serverFor(world, bot);
    return server === null ? { balance: true, stars: true } : readsOf(server.known, server.real);
  };
}
