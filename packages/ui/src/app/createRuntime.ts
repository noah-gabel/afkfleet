// One App's moving parts (Plan.md P8.6, ADR-0017), built together: the UI stores, the
// QueryClient, the API client (validated, then watched), the router, whose context
// holds the other three, the live events layer (live.ts) and the facts watcher
// (factsWatcher.ts). Building it has no side effects (no timer, no call), since React may build it
// twice in StrictMode; the router's first load starts the launch, and `useAttached` (attached.ts)
// attaches the other two.
//
// It knows no screen: whoever calls it brings the router and says where a session's end leads.
// Today's interface does in runtime.ts, the new one in next/runtime.ts (ADR-0083).
import type { QueryClient } from "@tanstack/react-query";

import type { ApiClient } from "../api/ApiClient";
import { validated } from "../api/validated";
import type { RouterContext } from "./context";
import { createFactsWatcher, type FactsWatcher } from "./factsWatcher";
import { createLiveLayer, type LiveLayer } from "./live";
import { createQueryClient } from "./queryClient";
import { type AppStores, createAppStores } from "./stores";
import { watched } from "./watched";

/** What the runtime asks of a router: to load its routes again once the server answers. */
export interface RuntimeRouter {
  invalidate(): Promise<unknown>;
}

/** One App's state, over its own `Router`; see the module comment. */
export interface Runtime<Router> {
  readonly stores: AppStores;
  readonly queryClient: QueryClient;
  /** The platform's client, validated and watched: the only one the UI uses. */
  readonly apiClient: ApiClient;
  readonly router: Router;
  /** The live events layer: `useAttached` attaches it. */
  readonly live: LiveLayer;
  /** The watcher of the bots' live facts: `useAttached` attaches it. */
  readonly facts: FactsWatcher;
}

/** What an interface brings. */
export interface RuntimeParts<Router> {
  /** Its router, over the context every route receives. */
  createRouter(context: RouterContext): Router;
  /** A session that ended during use: leaves the signed-in screens, then empties the cache. */
  sessionEnded(router: Router, queryClient: QueryClient): Promise<void>;
}

/** The runtime of an interface made of `parts`, over the platform's `apiClient`. */
export function createRuntime<Router extends RuntimeRouter>(
  apiClient: ApiClient,
  parts: RuntimeParts<Router>,
): Runtime<Router> {
  const stores = createAppStores();
  const queryClient = createQueryClient();
  const routerRef: { current: Router | null } = { current: null };
  const liveRef: { current: LiveLayer | null } = { current: null };
  const client = watched(validated(apiClient), stores, {
    sessionEnded() {
      if (routerRef.current !== null) {
        void parts.sessionEnded(routerRef.current, queryClient);
      }
    },
    recovered() {
      void queryClient.refetchQueries({ type: "active" });
      void routerRef.current?.invalidate();
      liveRef.current?.recovered();
    },
  });
  const live = createLiveLayer(client, queryClient, stores);
  liveRef.current = live;
  const facts = createFactsWatcher(client, stores);
  const router = parts.createRouter({ queryClient, apiClient: client, stores });
  routerRef.current = router;
  return { stores, queryClient, apiClient: client, router, live, facts };
}
