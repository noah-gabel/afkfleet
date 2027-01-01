// What a page's parts want of the bots' live facts, as one watch (Plan.md P18.7; ADR-0063, F6).
// Pure: the facts watcher (app/factsWatcher.ts) sends it.
import type { FactsPart } from "../generated/FactsPart";
import type { WatchRequest } from "../generated/WatchRequest";
import { WATCH_MAX_BOTS, WATCH_MAX_CLOSE } from "./limits";

/** A watch's parts, in the order it names them. */
const PARTS: readonly FactsPart[] = ["vitals", "place", "inventory"];

/** What one component wants: some parts of one bot's facts. */
export interface FactsWant {
  readonly botId: string;
  readonly parts: readonly FactsPart[];
}

/** What can't be asked now, whoever wants it. */
export interface FactsBlocks {
  /** The bots gone for the person: a 404 or a `bot_removed` said so. */
  readonly gone: ReadonlySet<string>;
  /** The bots whose place a 403 refused: the person doesn't manage them. */
  readonly placeless: ReadonlySet<string>;
}

/** Nothing blocked. */
export const NO_BLOCKS: FactsBlocks = { gone: new Set(), placeless: new Set() };

/**
 * Every want as one watch the server takes: each bot once, by ID, with every part somebody wants of
 * it. Past what a watch may name, the newest wants count: `WATCH_MAX_BOTS` bots, and `place` and
 * `inventory` for `WATCH_MAX_CLOSE`.
 */
export function unionOf(wants: readonly FactsWant[]): WatchRequest {
  const named = new Map<string, Set<FactsPart>>();
  const close = new Set<string>();
  for (const { botId, parts } of [...wants].reverse()) {
    for (const part of parts) {
      if (part !== "vitals" && !close.has(botId)) {
        if (close.size >= WATCH_MAX_CLOSE) {
          continue;
        }
        close.add(botId);
      }
      const known = named.get(botId);
      if (known !== undefined) {
        known.add(part);
      } else if (named.size < WATCH_MAX_BOTS) {
        named.set(botId, new Set([part]));
      }
    }
  }
  return {
    bots: [...named]
      .sort(([one], [other]) => (one < other ? -1 : 1))
      .map(([bot_id, parts]) => ({ bot_id, parts: PARTS.filter((part) => parts.has(part)) })),
  };
}

/** What of `wished` may be asked under `blocks`. */
export function allowed(wished: WatchRequest, blocks: FactsBlocks): WatchRequest {
  return {
    bots: wished.bots
      .filter(({ bot_id }) => !blocks.gone.has(bot_id))
      .map(({ bot_id, parts }) => ({
        bot_id,
        parts: parts.filter((part) => part !== "place" || !blocks.placeless.has(bot_id)),
      }))
      .filter(({ parts }) => parts.length > 0),
  };
}

/** Whether two watches ask the same, both as `unionOf` and `allowed` order them. */
export function sameWatch(one: WatchRequest, other: WatchRequest): boolean {
  return (
    one.bots.length === other.bots.length &&
    one.bots.every(({ bot_id, parts }, index) => {
      const against = other.bots[index];
      return bot_id === against?.bot_id && parts.join() === against.parts.join();
    })
  );
}
