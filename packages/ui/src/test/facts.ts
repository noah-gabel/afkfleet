// What the live facts' tests ask, answer and push (Plan.md P18.7): items, slots, a place, a watch and
// its answer. Placeholders only (CLAUDE.md).
import type { BotFacts } from "../generated/BotFacts";
import type { BotFactsSlot } from "../generated/BotFactsSlot";
import type { BotPlace } from "../generated/BotPlace";
import type { BotScreenItem } from "../generated/BotScreenItem";
import type { FactsPart } from "../generated/FactsPart";
import type { LiveUpdateMessage } from "../generated/LiveUpdateMessage";
import type { WatchRequest } from "../generated/WatchRequest";
import type { WatchResponse } from "../generated/WatchResponse";
import type { WatchStatus } from "../generated/WatchStatus";
import { event } from "./live";

/** `count` items of `id`, plain. */
export function item(id: string, count = 1): BotScreenItem {
  return { id, count, name: id, lore: [], enchantments: [], stored_enchantments: [] };
}

/** Slot `n` holding `held`, or empty. */
export function slotOf(n: number, held?: BotScreenItem): BotFactsSlot {
  return held === undefined ? { slot: n } : { slot: n, item: held };
}

/** All 41 slots, each empty but the ones `held` fills. */
export function everySlot(held: Readonly<Record<number, BotScreenItem>> = {}): BotFactsSlot[] {
  return Array.from({ length: 41 }, (_, index) => slotOf(index + 5, held[index + 5]));
}

/** A place in the overworld. */
export const PLACE: BotPlace = {
  x: 12.5,
  y: 64,
  z: -300.25,
  yaw: 90,
  pitch: 0,
  dimension: "minecraft:overworld",
};

/** A watch of each bot with its parts; none ends the watch. */
export function watchOf(...bots: (readonly [string, readonly FactsPart[]])[]): WatchRequest {
  return { bots: bots.map(([bot_id, parts]) => ({ bot_id, parts: [...parts] })) };
}

/** The answer to a watch: each bot with its facts, `watching` unless said otherwise. */
export function answerOf(
  ...bots: (readonly [string, BotFacts] | readonly [string, BotFacts, WatchStatus])[]
): WatchResponse {
  return {
    expires_in: 30,
    bots: bots.map(([bot_id, facts, status]) => ({
      bot_id,
      status: status ?? "watching",
      facts,
    })),
  };
}

/** A `bot_facts` event of `botId`. */
export function factsFrame(botId: string, facts: BotFacts): LiveUpdateMessage {
  return event({ type: "bot_facts", bot_id: botId, facts });
}
