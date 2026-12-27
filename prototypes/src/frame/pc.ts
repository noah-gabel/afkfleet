// D6: what the person's PC has, as the prototype's bar says it. The app inside the window asks here instead of
// looking at a real PC.
import { createContext, useContext } from "react";
import type { PcId } from "../shared/world/setup";

export const PcContext = createContext<{ has: PcId }>({ has: "prism" });

export const usePc = () => useContext(PcContext);
