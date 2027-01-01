// The new interface's runtime (ADR-0083): the parts both interfaces share (app/createRuntime.ts)
// with this one's router.
import type { ApiClient } from "../api/ApiClient";
import { createRuntime, type Runtime } from "../app/createRuntime";
import { createNextRouter, type NextRouter } from "./router";

/** The new interface's state; see app/createRuntime.ts. */
export type NextRuntime = Runtime<NextRouter>;

/** The new interface's runtime over the platform's `apiClient`. */
export function createNextRuntime(apiClient: ApiClient): NextRuntime {
  return createRuntime(apiClient, {
    createRouter: createNextRouter,
    // The start until there's a door (number 19): first away from the screens, then the cache.
    async sessionEnded(router, queryClient) {
      await router.navigate({ to: "/" });
      queryClient.clear();
    },
  });
}
