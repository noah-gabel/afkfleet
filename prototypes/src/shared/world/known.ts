// D9: what each bot knows of its server, by the preset it goes by, and the small changes everything around
// presets is made of. Why something changes is in servers.ts, and what the bar makes happen in makeServer.ts.
import { serverNameOf } from "./jobs";
import {
  answersIn,
  type Details,
  NO_DETAILS,
  type OwnPreset,
  type Picked,
  type PresetRef,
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
  // A suggested command it took belongs to the shipped preset, and goes with that.
  const { [bot]: _took, ...takes } = world.presets.takes;
  return withPresets(world, {
    picks: picked === null ? picks : { ...picks, [bot]: picked },
    takes: picked === null ? world.presets.takes : takes,
  });
};

/** Whose bot it is. */
export const ownerOf = ({ me }: Pick<World, "me">, bot: Pick<Bot, "sharedBy">): string =>
  bot.sharedBy ?? me;

/** Which preset a bot goes by. `deleted`: its owner deleted it, and the bot keeps what it had (D9-10). */
export type GoesBy =
  | { what: "own"; preset: OwnPreset; pick: Picked }
  | { what: "deleted"; pick: Picked }
  | { what: "shipped"; shipped: Shipped }
  | { what: "none" };

/** The preset somebody picked for `bot`, or the one that ships for its server. */
export function goesBy({ presets }: World, bot: Pick<Bot, "name" | "server">): GoesBy {
  const pick = presets?.picks[bot.name];
  if (pick !== undefined) {
    const preset = presets?.own.find((one) => one.id === pick.id);
    return preset === undefined ? { what: "deleted", pick } : { what: "own", preset, pick };
  }
  const shipped = presets?.shipped[bot.server];
  return shipped === undefined ? { what: "none" } : { what: "shipped", shipped };
}

/** What `bot` knows by that: with the shipped preset also the suggested commands its people accepted. */
export function knownTo(world: World, bot: Pick<Bot, "name" | "server">): Details {
  const by = goesBy(world, bot);
  switch (by.what) {
    case "own":
    case "deleted":
      return by.pick.details;
    case "shipped":
      return { ...withCorrections(by.shipped), ...world.presets?.takes[bot.name] };
    case "none":
      return NO_DETAILS;
  }
}

/** The preset that would have to change for `bot` to know more; null where nobody can change one. */
export function refFor(world: World, bot: Pick<Bot, "name" | "server">): PresetRef | null {
  const by = goesBy(world, bot);
  return by.what === "own"
    ? { own: by.preset.id }
    : by.what === "shipped"
      ? { server: bot.server }
      : null;
}

export const isSameRef = (one: PresetRef, other: PresetRef): boolean =>
  "own" in one
    ? "own" in other && one.own === other.own
    : "server" in other && one.server === other.server;

/** What the preset `ref` says now; undefined once there's none any more. */
export function detailsOf({ presets }: World, ref: PresetRef): Details | undefined {
  if ("own" in ref) {
    return presets?.own.find((one) => one.id === ref.own)?.details;
  }
  const shipped = presets?.shipped[ref.server];
  return shipped === undefined ? undefined : withCorrections(shipped);
}

/** Without the suggested answers that are in their preset by now, however they got there. */
export const withRepliesSettled = (world: World): World =>
  withPresets(world, {
    replies: (world.presets?.replies ?? []).filter(({ preset, text }) => {
      const now = detailsOf(world, preset);
      return now !== undefined && !answersIn(now.paid).includes(text);
    }),
  });

/** What `bot` goes by on its server, and how the server really is; null outside D9. */
export function serverFor(
  world: World,
  bot: Pick<Bot, "name" | "server" | "address">,
): { name: string; known: Details; real: Details } | null {
  return world.presets === null
    ? null
    : {
        name: serverNameOf(bot),
        known: knownTo(world, bot),
        real: world.presets.real[bot.server],
      };
}

/** The preset `bot` goes by, by its name; its server's where it goes by none. */
export function nameOfPreset(world: World, bot: Pick<Bot, "name" | "server" | "address">): string {
  const by = goesBy(world, bot);
  return by.what === "own"
    ? by.preset.name
    : by.what === "deleted"
      ? by.pick.name
      : serverNameOf(bot);
}
