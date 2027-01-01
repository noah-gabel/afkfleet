// Today's interface's runtime (Plan.md P8.6, ADR-0017): the shared parts (createRuntime.ts) with
// today's router, whose session ends at /login with a toast (leave.ts).
import type { ApiClient } from "../api/ApiClient";
import { createRuntime, type Runtime } from "./createRuntime";
import { endSession } from "./leave";
import { type AppRouter, createAppRouter } from "./router";

/** One App's state; see createRuntime.ts. */
export type AppRuntime = Runtime<AppRouter>;

/** The runtime of an App over the platform's `apiClient`. */
export function createAppRuntime(apiClient: ApiClient): AppRuntime {
  return createRuntime(apiClient, { createRouter: createAppRouter, sessionEnded: endSession });
}
