// What runs while an App is mounted, whichever interface it shows (ADR-0083): the window's focus
// counts (focus.ts), the live events layer follows the session (live.ts), the bots' live facts are
// watched (factsWatcher.ts), and the theme follows the choice and Windows (theme.ts).
import { useEffect } from "react";

import type { Runtime } from "./createRuntime";
import { useWindowFocus } from "./focus";
import { attachTheme } from "./theme";

/** Attaches `runtime`'s layers while the calling component is mounted. */
export function useAttached(runtime: Omit<Runtime<unknown>, "router">): void {
  useWindowFocus();
  useEffect(() => runtime.live.attach(), [runtime]);
  useEffect(() => runtime.facts.attach(), [runtime]);
  useEffect(() => attachTheme(runtime.stores.theme, runtime.apiClient), [runtime]);
}
