// How the app looks on this PC, as the app's own settings on Profile have it: the theme and the blur
// behind windows. The bar and the tuning panel change the same values.
import { createContext, useContext } from "react";
import type { Theme } from "./choices";

export const ThemeContext = createContext<{
  theme: Theme;
  setTheme: (theme: Theme) => void;
  blur: boolean;
  setBlur: (on: boolean) => void;
}>({
  theme: "dark",
  setTheme: () => {},
  blur: true,
  setBlur: () => {},
});

/** The theme and the blur, and how to change them. */
export function useTheme() {
  return useContext(ThemeContext);
}
