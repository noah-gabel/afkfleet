// What the page knows of a bot's live facts, wanted while the component is on screen (Plan.md P18.7;
// ADR-0063): the facts watcher (app/factsWatcher.ts) watches what every component wants together.
import { useEffect } from "react";

import { type KnownFacts, NOTHING_KNOWN } from "../../../api/liveFacts";
import { useAppStores, useFactsState } from "../../../app/context";
import type { FactsPart } from "../../../generated/FactsPart";

/** `botId`'s facts, wanting `parts` of them: the same array for the same parts. */
export function useLiveFacts(botId: string, parts: readonly FactsPart[]): KnownFacts {
  const { facts } = useAppStores();
  useEffect(() => facts.getState().want({ botId, parts }), [facts, botId, parts]);
  return useFactsState((state) => state.book.bots.get(botId) ?? NOTHING_KNOWN);
}
