// The app inside the window for D8: D7's decided page of a bot and D6's "Add a bot", with what a Bedrock
// account adds to them. It's no screen of its own: Java and Bedrock bots stand in the same column, on the same
// overview and on the same page (D8-7, T-11).
import { useLayoutEffect } from "react";
import { D7App } from "../d7/D7App";
import { useWorld } from "../shared/world/world";
import { BEDROCK_ACTIVITY } from "./Parts";

/** `isEarly`: the bar's, the early version in which admins alone link a Bedrock account. */
export function D8App({ isEarly }: { isEarly: boolean }) {
  const { world, act } = useWorld();
  const is = world.bedrock?.isEarly;
  useLayoutEffect(() => {
    if (is !== undefined && is !== isEarly) {
      act({ type: "bedrock", step: { do: "early", is: isEarly } });
    }
  }, [is, isEarly, act]);
  return <D7App option="c" over={BEDROCK_ACTIVITY} />;
}
