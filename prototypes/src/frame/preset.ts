// Whether the person has the HugoSMP preset switched on: the bar's choice and the switch under Servers
// are one value, changed from both, as the theme is. D1 has no such choice, so there it's always on.
import { createContext, useContext } from "react";

export const PresetContext = createContext<{ on: boolean; setOn: (on: boolean) => void }>({
  on: true,
  setOn: () => {},
});

/** The person's own preset switch, and how to change it. */
export function usePresetSwitch() {
  return useContext(PresetContext);
}
