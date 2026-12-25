// What a preset means in plain words: what it brings, what a bot types and reads because of it, and which
// bots go by it.
import { listed, plural } from "../shared/format";
import {
  allows,
  type DetailKey,
  type Details,
  detailOf,
  NO_DETAILS,
  type OwnPreset,
  type PresetWorld,
  type Shipped,
} from "../shared/world/presets";
import type { TaskKind } from "../shared/world/turnTypes";
import type { Bot, ServerId, World } from "../shared/world/types";

/** D9's part of the world, which every screen here needs. */
export function presetsOf(world: World): PresetWorld {
  if (world.presets === null) {
    throw new Error("outside D9");
  }
  return world.presets;
}

/** `names` in one phrase: `BerryBot`, `BerryBot and Miner_2`, `BerryBot, Miner_2 and SpareAlt`. */
export function together(names: readonly string[]): string {
  const last = names.at(-1) ?? "";
  return names.length < 2 ? last : `${names.slice(0, -1).join(", ")} and ${last}`;
}

/** What `details` bring, in the middle of a sentence. */
export function broughtBy(details: Details): readonly string[] {
  return [
    allows(details, "sell") ? "selling" : null,
    allows(details, "payout") ? "payouts" : null,
    allows(details, "auction") ? "the auction" : null,
    details.money === "" || details.moneyKind === "" ? null : "the balance",
    details.starsLine === "" || details.starsKind === "" ? null : "the stars",
  ].filter((one) => one !== null);
}

/** The tasks that type something because of a preset. */
export type Typing = "sell" | "auction" | "payout" | "stars";

const TYPES: readonly { kind: Typing; key: DetailKey; does: string }[] = [
  { kind: "sell", key: "sell", does: "opens the sell menu, where it sells only what you picked" },
  { kind: "auction", key: "auction", does: "puts items up for auction at your prices" },
  { kind: "payout", key: "balance", does: "asks for the balance first" },
  { kind: "payout", key: "pay", does: "sends the money to the player you chose" },
  { kind: "stars", key: "stars", does: "turns stars into spawners" },
];

/** Each command a bot types for `kind` because of `details`, by its name, and what for. */
export const typedBy = (
  details: Details,
  kind: Typing,
): readonly { command: string; does: string }[] =>
  TYPES.filter((one) => one.kind === kind && details[one.key] !== "").map(({ key, does }) => ({
    command: details[key],
    does,
  }));

/** What a bot reads for `kind`. */
export function readFor(kind: TaskKind): string {
  switch (kind) {
    case "sell":
      return "the menu that opens, and the server's answer to the sale";
    case "payout":
      return "its balance, and the server's answer to the payout";
    case "auction":
      return "the server's answer to each listing";
    default:
      return "its stars at the side of the game's screen";
  }
}

/** Where `now` types other commands than `before`: `/bal instead of /balance`. */
export const otherCommands = (now: Details, before: Details): readonly string[] =>
  (Object.keys(now) as DetailKey[])
    .filter((key) => detailOf(key).kind === "command" && now[key] !== before[key])
    .map((key) =>
      now[key] === ""
        ? `nothing in the place of ${before[key]}`
        : before[key] === ""
          ? `${now[key]} too`
          : `${now[key]} instead of ${before[key]}`,
    );

/** `Version 3`, `Version 3, with 1 correction`. */
export function versionWords({ version, corrections }: Shipped): string {
  const many = Object.keys(corrections).length;
  return many === 0
    ? `Version ${version}`
    : `Version ${version}, with ${many === 1 ? "1 correction" : `${many} corrections`}`;
}

/** What a new version says anew: `1 correction and 1 suggested command`. */
export function asksWords({ asks, suggested }: Shipped): string {
  const commands = asks.filter((key) => suggested[key] !== undefined).length;
  const corrections = asks.length - commands;
  return together([
    ...(corrections === 0 ? [] : [plural(corrections, "correction")]),
    ...(commands === 0 ? [] : [plural(commands, "suggested command")]),
  ]);
}

const RESTS: Readonly<Partial<Record<TaskKind, string>>> = {
  sell: "its Sell job",
  auction: "its Auction job",
  payout: "its payouts",
  stars: "its spawners",
};

/** What `bot` does that waits once it goes by no preset: `its Sell job and its payouts`. */
export const restsWithout = (bot: Bot): string =>
  together(
    (bot.turns?.plan.tasks ?? [])
      .filter(({ kind }) => !allows(NO_DETAILS, kind))
      .flatMap(({ kind }) => RESTS[kind] ?? []),
  );

/** The bots the person can see that go by the preset that ships for `server`. */
export const goByShipped = (world: World, server: ServerId): readonly Bot[] =>
  presetsOf(world).shipped[server] === undefined
    ? []
    : world.bots.filter(
        (bot) => bot.server === server && presetsOf(world).picks[bot.name] === undefined,
      );

/** The bots the person can see that go by the preset `id`. */
export const goByOwn = (world: World, id: string): readonly Bot[] =>
  world.bots.filter((bot) => presetsOf(world).picks[bot.name]?.id === id);

/** What the bots here still have of the preset `id`, which its owner deleted. */
export function keptOf(world: World, id: string): OwnPreset | undefined {
  const [bot] = goByOwn(world, id);
  const pick = bot === undefined ? undefined : presetsOf(world).picks[bot.name];
  if (bot === undefined || pick === undefined) {
    return undefined;
  }
  const { name, owner, version, details } = pick;
  return { id, name, owner, server: bot.server, version, details, shared: false, copied: null };
}

/** `kim's`, or `your own`. */
export const ofWhom = ({ me }: World, { owner }: Pick<OwnPreset, "owner">): string =>
  owner === me ? "your own" : `${owner}'s`;

/** The names of `bots` in a phrase, or how many where they are many. */
export const botsWords = (bots: readonly Bot[]): string =>
  bots.length <= 3
    ? together(bots.map((bot) => bot.name))
    : listed(
        bots.map((one) => one.name),
        "bots",
      );
