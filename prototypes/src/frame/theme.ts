// The theme is the bar's choice and the app's own setting on Profile: one value, changed from both.
import { createContext, useContext } from "react";
import type { Theme } from "./choices";

export const ThemeContext = createContext<{ theme: Theme; setTheme: (theme: Theme) => void }>({
  theme: "light",
  setTheme: () => {},
});

/** The theme, and how to change it. */
export function useTheme() {
  return useContext(ThemeContext);
}
