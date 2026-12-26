// D6: what the person's PC has, how an instance is told, which option is open and with which first screens,
// as the prototype's bar and its tuning panel say it. The app inside the window asks here instead of looking at a real PC.
import { createContext, useContext } from "react";
import type { PcId } from "../shared/world/setup";
import type { FirstScreens, InstanceWay, SetupOption } from "./choices";

export interface Pc {
  has: PcId;
  /** Prism's alone: the others have one way or the other. */
  way: InstanceWay;
  option: SetupOption;
  first: FirstScreens;
}

export const PcContext = createContext<Pc>({
  has: "prism",
  way: "both",
  option: "a",
  first: "old",
});

export const usePc = () => useContext(PcContext);
