// The new interface's empty window over a FakeApiClient (ADR-0083): it runs on the layer under the
// screens that today's interface runs on.
import { act, render, screen, waitFor } from "@testing-library/react";
import { StrictMode } from "react";
import { expect, it, vi } from "vitest";

import { FakeApiClient, fakeApiError, fakeWatch } from "../api/FakeApiClient";
import { AppRoot } from "./App";
import { createNextRuntime } from "./runtime";

/** The new interface over a fake that answers what the shared layer asks at a start. */
function renderNext(handlers: ConstructorParameters<typeof FakeApiClient>[0] = {}) {
  const fake = new FakeApiClient({
    watchEvents: fakeWatch().handler,
    setWindowTheme: async () => {},
    ...handlers,
  });
  const runtime = createNextRuntime(fake);
  const view = render(
    <StrictMode>
      <AppRoot runtime={runtime} />
    </StrictMode>,
  );
  return { runtime, ...view };
}

it("says whose window it is, and that it's the new interface", async () => {
  renderNext();

  await screen.findByRole("heading", { name: "afkfleet" });
  screen.getByText("This is the new interface. So far you can look at its parts.");
});

it("tells the window its theme, as today's interface does: that's what shows the window", async () => {
  const setWindowTheme = vi.fn(async () => {});
  renderNext({ setWindowTheme });
  await screen.findByRole("heading", { name: "afkfleet" });

  await waitFor(() => expect(setWindowTheme).toHaveBeenCalledWith("windows"));
});

it("empties what it knows of the server when the session ends during use", async () => {
  const { runtime } = renderNext({
    bots: async () => {
      throw fakeApiError("no_session");
    },
  });
  await screen.findByRole("heading", { name: "afkfleet" });
  act(() => runtime.stores.session.getState().signIn());
  runtime.queryClient.setQueryData(["left"], "over");

  await expect(runtime.apiClient.bots()).rejects.toThrow();

  await waitFor(() => expect(runtime.queryClient.getQueryData(["left"])).toBeUndefined());
  expect(runtime.router.state.location.pathname).toBe("/");
});
