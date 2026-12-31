// The bar's "Your right" shows the same bots to the Owner or to a Member: in D5 with the same chat and rules, in
// D7 with the same game somebody plays. It's one world for both, or what the one does would never reach the
// other.
import { useLayoutEffect } from "react";
import type { Persona } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import type { Viewer } from "./choices";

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

/** D7's: the bots are the Owner's, or shared with a Member, whatever right that one has on them. */
export function BecomeWith({ viewer }: { viewer: Viewer }) {
  const { world, act } = useWorld();
  const isOwner = viewer === "owner";
  const isOther = world.view !== null && (world.persona === "admin") !== isOwner;
  useLayoutEffect(() => {
    if (isOther) {
      act({ type: "view", step: { do: "become", isOwner } });
    }
  }, [isOther, isOwner, act]);
  return null;
}
