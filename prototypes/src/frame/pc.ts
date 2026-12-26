// D6: what the person's PC has, which option is open and with which first screens, as the prototype's bar says it. The app inside the window asks here instead of looking at a real PC.
import { createContext, useContext } from "react";
import type { PcId } from "../shared/world/setup";
import type { FirstScreens, SetupOption } from "./choices";

export interface Pc {
  has: PcId;
  option: SetupOption;
  first: FirstScreens;
}

export const PcContext = createContext<Pc>({
  has: "prism",
  option: "a",
  first: "old",
});

export const usePc = () => useContext(PcContext);
