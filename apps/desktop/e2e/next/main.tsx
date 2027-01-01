// The new interface's e2e build (ADR-0083): ../app/main.tsx with the other interface, over the same
// fetchInvoke, fake backend and live events hook, under the same CSP. Only vite.e2e.next.config.ts
// builds it, into dist-e2e-next/, never the app's own build.
import "@afkfleet/ui/next/styles.css";

import { App } from "@afkfleet/ui/next";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { TauriApiClient } from "../../src/TauriApiClient";
import { fetchInvoke } from "../app/fetchInvoke";
import { E2E_MARKER } from "../app/marker";
import { pushableChannel } from "../app/push";

const root = document.getElementById("root");
if (root === null) {
  throw new Error("e2e/next/index.html has no #root element");
}
root.dataset.build = E2E_MARKER;
// Nothing moves here, so a spec and a picture find everything at its end; `?motion` lets it.
if (!new URLSearchParams(location.search).has("motion")) {
  document.documentElement.dataset.motion = "off";
}
createRoot(root).render(
  <StrictMode>
    <App apiClient={new TauriApiClient(fetchInvoke(), pushableChannel())} />
  </StrictMode>,
);
