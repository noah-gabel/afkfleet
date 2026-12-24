// What a server's details mean in plain words: what they bring, what a bot types and reads because of
// them, who holds them, and what's to do where a server isn't as they say.
import type { Group } from "../d3/a/declared";
import { listed } from "../shared/format";
import {
  allows,
  type Details,
  hasDetails,
  type Misfit,
  ownKeys,
  type PresetWorld,
  type ServerCopy,
} from "../shared/world/presets";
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

/** The jobs and tasks a server's details make possible, as they're called elsewhere. */
export const OWN_JOBS: readonly {
  group: Group & ("sell" | "auction" | "payout" | "stars");
  name: string;
  beside: boolean;
}[] = [
  { group: "sell", name: "Sell", beside: false },
  { group: "auction", name: "Auction", beside: false },
  { group: "payout", name: "Pay out", beside: true },
  { group: "stars", name: "Stars to spawners", beside: true },
];

/** The jobs that work on any server. */
export const ANYWHERE: readonly string[] = ["AFK", "Click-farm", "Mine", "Place"];

/** What `details` bring, in the middle of a sentence. */
export function broughtBy(details: Details): readonly string[] {
  return [
    allows(details, "sell") ? "selling" : null,
    allows(details, "payout") ? "payouts" : null,
    allows(details, "auction") ? "the auction" : null,
    details.money === "" ? null : "the balance",
    details.starsLine === "" ? null : "the stars",
  ].filter((one) => one !== null);
}

/** Each command a bot may type because of `details`: its name, and what for. */
export function typedBy(details: Details): readonly { command: string; does: string }[] {
  return [
    { command: details.sell, does: "opens the sell menu, where it sells what you picked" },
    { command: details.balance, does: "asks for the balance" },
    { command: details.pay, does: "pays the player you chose, when you said so" },
    { command: details.auction, does: "puts items up for auction at your prices" },
    { command: details.stars, does: "turns stars into spawners" },
  ].filter((one) => one.command !== "");
}

/** What a bot reads because of `details`. */
export function readBy(details: Details): readonly string[] {
  const values = [
    details.money === "" ? null : "balance",
    details.starsLine === "" ? null : "stars",
  ].filter((one) => one !== null);
  return [
    allows(details, "sell") ? "the sell menu, and the server's answer to a sale" : null,
    values.length === 0 ? null : `your ${listed(values)} at the side of the game's screen`,
    details.elsewhere === ""
      ? null
      : "the server's message that someone else logged in, so it makes room for you",
  ].filter((one) => one !== null);
}

/** `Version 3`, `Version 3, with 1 value of your fleet's own`, `Set up by your fleet`. */
export function versionWords(copy: ServerCopy): string {
  if (copy.preset === null) {
    return hasDetails(copy) ? "Set up by your fleet" : "No preset";
  }
  const own = ownKeys(copy).length;
  const version = `Version ${copy.preset.version}`;
  return own === 0
    ? version
    : `${version}, with ${own === 1 ? "1 value" : `${own} values`} of your fleet's own`;
}

/** The bots of the person's that play on `server`. */
export const botsOn = (world: World, server: ServerId): readonly Bot[] =>
  world.bots.filter((bot) => bot.server === server);

/** Those whose job stopped, since the server isn't as their preset says. */
export function stoppedOn(world: World, server: ServerId): readonly { bot: Bot; misfit: Misfit }[] {
  return botsOn(world, server).flatMap((bot) => {
    const misfit = bot.state === "online" ? bot.turns?.fault?.misfit : undefined;
    return misfit === undefined ? [] : [{ bot, misfit }];
  });
}

/** Whether the newest details of `server` say something else than what didn't fit. */
export const isAnswered = ({ details }: ServerCopy, { key, knows }: Misfit): boolean =>
  details[key] !== knows;
