// The new interface's routes (ADR-0083), over a memory history as today's: the URL never changes,
// and a reload starts at `/`. A place adds its route in places/index.ts, never here.
//
// This file registers the router's type, as app/router.tsx does for today's. One program can hold
// only one of them, so the new interface is checked by a tsconfig of its own (tsconfig.next.json).
import { createMemoryHistory, createRouter } from "@tanstack/react-router";

import type { RouterContext } from "../app/context";
import { rootRoute } from "./frame/rootRoute";
import * as places from "./places";

const routeTree = rootRoute.addChildren({ ...places });

/** A router for one App, with its own history, starting at `/`. */
export function createNextRouter(context: RouterContext) {
  return createRouter({
    routeTree,
    context,
    history: createMemoryHistory({ initialEntries: ["/"] }),
  });
}

/** The new interface's router. */
export type NextRouter = ReturnType<typeof createNextRouter>;

declare module "@tanstack/react-router" {
  interface Register {
    router: NextRouter;
  }
}
