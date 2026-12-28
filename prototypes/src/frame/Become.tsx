// D5: the bar's "Your right" shows the same bots, chat and rules to the Owner or to a Member. It's one world
// for both, or what the one suggests would never reach the other.
import { useLayoutEffect } from "react";
import type { Persona } from "../shared/world/types";
import { useWorld } from "../shared/world/world";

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
