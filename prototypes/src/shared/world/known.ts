// D9: what each bot knows of its server, by the preset it goes by, and the small changes everything around
// presets is made of. Why something changes is in servers.ts, and what the bar makes happen in makeServer.ts.
import { serverOf } from "./jobs";
import {
  type Details,
  NO_DETAILS,
  type OwnPreset,
  type Picked,
  type PresetWorld,
  type Shipped,
  withCorrections,
} from "./presets";
import type { Bot, ServerId, World } from "./types";

export const withPresets = (world: World, change: Partial<PresetWorld>): World =>
  world.presets === null ? world : { ...world, presets: { ...world.presets, ...change } };

export const withShipped = (world: World, server: ServerId, shipped: Shipped): World =>
  world.presets === null
    ? world
    : withPresets(world, { shipped: { ...world.presets.shipped, [server]: shipped } });

export const withOwn = (world: World, preset: OwnPreset): World =>
  world.presets === null
    ? world
    : withPresets(world, {
        own: world.presets.own.some((one) => one.id === preset.id)
          ? world.presets.own.map((one) => (one.id === preset.id ? preset : one))
          : [...world.presets.own, preset],
      });

export const withPick = (world: World, bot: string, picked: Picked | null): World => {
  if (world.presets === null) {
    return world;
  }
  const { [bot]: _before, ...picks } = world.presets.picks;
  return withPresets(world, { picks: picked === null ? picks : { ...picks, [bot]: picked } });
};

/** Whose bot it is. */
export const ownerOf = ({ me }: Pick<World, "me">, bot: Pick<Bot, "sharedBy">): string =>
  bot.sharedBy ?? me;

/** What `bot` goes by: the preset somebody picked for it, or the one that ships for its server. */
export function knownTo({ presets }: World, bot: Pick<Bot, "name" | "server">): Details {
  const picked = presets?.picks[bot.name];
  const shipped = presets?.shipped[bot.server];
  return picked?.details ?? (shipped === undefined ? NO_DETAILS : withCorrections(shipped));
}

/** What `bot` goes by on its server, and how the server really is; null outside D9. */
export function serverFor(
  world: World,
  bot: Pick<Bot, "name" | "server">,
): { name: string; known: Details; real: Details } | null {
  return world.presets === null
    ? null
    : {
        name: serverOf(bot.server).name,
        known: knownTo(world, bot),
        real: world.presets.real[bot.server],
      };
}

/** The preset `bot` goes by, by its name; its server's where it goes by none. */
export function nameOfPreset({ presets }: World, bot: Pick<Bot, "name" | "server">): string {
  const id = presets?.picks[bot.name]?.id;
  return presets?.own.find((one) => one.id === id)?.name ?? serverOf(bot.server).name;
}
