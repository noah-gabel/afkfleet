// First, so the theme's class is set before anything renders (ADR-0020, S92).
import "../app/themeStart";

import { QueryClientProvider } from "@tanstack/react-query";
import { RouterProvider } from "@tanstack/react-router";
import { useState } from "react";

import type { ApiClient } from "../api/ApiClient";
import { ApiClientProvider } from "../api/context";
import { useAttached } from "../app/attached";
import { StoresProvider } from "../app/context";
import { createNextRuntime, type NextRuntime } from "./runtime";

/**
 * The new interface's root component, over the platform's `apiClient` as today's App is: the same
 * client, queries, live updates and session, with screens of its own. A later `apiClient` is ignored.
 */
export function App({ apiClient }: { apiClient: ApiClient }) {
  const [runtime] = useState(() => createNextRuntime(apiClient));
  return <AppRoot runtime={runtime} />;
}

/** The new interface over an existing runtime, which tests reach through it. */
export function AppRoot({ runtime }: { runtime: NextRuntime }) {
  useAttached(runtime);
  return (
    <ApiClientProvider client={runtime.apiClient}>
      <QueryClientProvider client={runtime.queryClient}>
        <StoresProvider stores={runtime.stores}>
          <RouterProvider router={runtime.router} />
        </StoresProvider>
      </QueryClientProvider>
    </ApiClientProvider>
  );
}
