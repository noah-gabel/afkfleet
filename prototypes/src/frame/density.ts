// How dense the app is, as the bar sets it. In `auto` the window decides by its width (AppWindow.tsx),
// and the admin's tables are compact in any window.
import { createContext } from "react";
import type { Density } from "./choices";

export const DensityContext = createContext<Density>("auto");
