// The kinds of a server's lines as the signed-in person sees them, and how to change them: for themself, or,
// as an admin, for the fleet (D5-3). A person's own looks are kept with their account (D5-13).
import { useCallback, useMemo } from "react";
import type { Read } from "../../shared/world/chatRules";
import {
  type KindLooks,
  looksKey,
  type Mine,
  mineOf,
  NO_LOOKS,
  setOf,
} from "../../shared/world/room";
import type { ServerId } from "../../shared/world/types";
import { useWorld } from "../../shared/world/world";
import { type Kind, kindIdOf, kindsOf, rulesOf } from "./kinds";

export function useKinds(server: ServerId) {
  const { world, act } = useWorld();
  const set = setOf(world, server);
  const looks = world.chat?.looks;
  const fleet = looks?.[looksKey(server, null)] ?? NO_LOOKS;
  const mine = looks?.[looksKey(server, world.me)] ?? NO_LOOKS;
  const kinds = useMemo(() => kindsOf(set, fleet, mine), [set, fleet, mine]);
  const rules = useMemo(() => rulesOf(fleet, mine), [fleet, mine]);
  const byId = useMemo(() => new Map(kinds.map((one) => [one.id, one])), [kinds]);
  const kindOf = useCallback(
    (read: Read): Kind | null => {
      const id = kindIdOf(read, rules);
      return id === null ? null : (byId.get(id) ?? null);
    },
    [rules, byId],
  );
  const save = (forFleet: boolean, next: KindLooks) =>
    act({
      type: "chat",
      step: { do: "looks", key: looksKey(server, forFleet ? null : world.me), looks: next },
    });
  return { kinds, kindOf, fleet, mine, save, isAdmin: world.persona === "admin" };
}

/** What the person set for themself in the chat. D5-14: it's kept while the app is open, and no longer. */
export function useOwn(): [Mine, (change: Partial<Mine>) => void] {
  const { world, act } = useWorld();
  return [
    mineOf(world, false),
    (change) => act({ type: "chat", step: { do: "mine", isKept: false, change } }),
  ];
}
