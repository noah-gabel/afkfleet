// How the app looks on this PC: as Windows is, which a new PC starts with, light or dark (D2-11). The
// choice is today's, in the same place, so both interfaces show it (../../app/theme.ts).
import { useAppStores, useTheme } from "../../app/context";
import type { ThemeChoice as Choice } from "../../app/theme";
import { Segments } from "./choices";

const CHOICES: readonly { value: Choice; label: string }[] = [
  { value: "windows", label: "Like Windows" },
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
];

/** The three, side by side. */
export function ThemeChoice() {
  const chosen = useTheme((state) => state.choice);
  const store = useAppStores().theme;
  return (
    <Segments
      label="Theme"
      values={CHOICES}
      value={chosen}
      onChange={(choice) => store.getState().choose(choice)}
    />
  );
}
