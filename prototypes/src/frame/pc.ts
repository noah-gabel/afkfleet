// What the person's PC has and can draw, as the prototype's bar says it. The app inside the window asks here instead of
// looking at a real PC.
import { createContext, useContext } from "react";
import type { PcId } from "../shared/world/setup";
import type { Draws } from "./choices";

export const PcContext = createContext<{ has: PcId; draws: Draws }>({
  has: "prism",
  draws: "well",
});

export const usePc = () => useContext(PcContext);
