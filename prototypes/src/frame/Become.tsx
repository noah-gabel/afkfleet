// The bar's "Your right" shows the same bots to the Owner or to a Member: in D5 with the same chat and rules, in
// D7 with the same game somebody plays. It's one world for both, or what the one does would never reach the
// other.
import { useLayoutEffect } from "react";
import type { Persona } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import type { Right } from "./choices";

export function Become({ who }: { who: Persona }) {
  const { world, act } = useWorld();
  const isOther = world.chat !== null && world.persona !== who;
  // Before it's painted: nobody sees the one's screen with the other's right.
  useLayoutEffect(() => {
    if (isOther) {
      act({ type: "chat", step: { do: "become", persona: who } });
    }
  }, [isOther, who, act]);
  return null;
}

/** D7's: only the Owner has Manage here, so any other right is a Member's the bots are shared with. */
export function BecomeWith({ right }: { right: Right }) {
  const { world, act } = useWorld();
  const isOwner = right === "manage";
  const isOther = world.view !== null && (world.persona === "admin") !== isOwner;
  useLayoutEffect(() => {
    if (isOther) {
      act({ type: "view", step: { do: "become", isOwner } });
    }
  }, [isOther, isOwner, act]);
  return null;
}
