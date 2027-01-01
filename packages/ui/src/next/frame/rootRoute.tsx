// What's around every place of the new interface. It's the window's height and never scrolls itself
// (ADR-0020, S123): what's in it does.
import { createRootRouteWithContext, Outlet } from "@tanstack/react-router";

import type { RouterContext } from "../../app/context";
import { WindowsProvider } from "./windows";

/** The root route; every place hangs below it (places/index.ts). */
export const rootRoute = createRootRouteWithContext<RouterContext>()({ component: Around });

/**
 * The class at the end is the new interface's mark, in the code and, once Tailwind has read it, in the
 * styles: scripts/next-guard.mjs refuses a release that holds it, so it stays here as it is.
 */
function Around() {
  return (
    <div className="relative flex h-dvh flex-col bg-background text-foreground [--afkfleet-next-interface:1]">
      <WindowsProvider>
        {/* Positioned, or what's for a screen reader alone would stand outside it and let the page scroll. */}
        <div data-slot="screen" className="relative flex min-h-0 flex-1 flex-col overflow-auto">
          <Outlet />
        </div>
      </WindowsProvider>
    </div>
  );
}
