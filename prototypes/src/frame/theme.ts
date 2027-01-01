// How the app looks on this PC, as the app's own settings on Profile have it: the theme and the blur
// behind windows. The bar and the tuning panel change the same values.
import { createContext, useContext, useSyncExternalStore } from "react";
import type { ThemeChoice } from "./choices";

export const ThemeContext = createContext<{
  /** What was chosen. */
  theme: ThemeChoice;
  setTheme: (theme: ThemeChoice) => void;
  blur: boolean;
  setBlur: (on: boolean) => void;
}>({
  theme: "system",
  setTheme: () => {},
  blur: true,
  setBlur: () => {},
});

/** The theme and the blur, and how to change them. */
export function useTheme() {
  return useContext(ThemeContext);
}

const WINDOWS = window.matchMedia("(prefers-color-scheme: dark)");
const watchWindows = (tell: () => void) => {
  WINDOWS.addEventListener("change", tell);
  return () => WINDOWS.removeEventListener("change", tell);
};

/** Whether `theme` is dark now: one like Windows follows it while the app runs. */
export function useIsDark(theme: ThemeChoice): boolean {
  const windows = useSyncExternalStore(watchWindows, () => WINDOWS.matches);
  return theme === "system" ? windows : theme === "dark";
}
