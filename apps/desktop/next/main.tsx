// The new interface's page in the desktop app (ADR-0083): ../src/main.tsx with the other interface.
// Only `just dev-app next` opens it, through vite.next.config.ts; no build that ships knows it.
// Number 21 of docs/design/build-plan.md moves its two imports into ../src/main.tsx.
import "@afkfleet/ui/next/styles.css";

import { App } from "@afkfleet/ui/next";
import { Channel, invoke } from "@tauri-apps/api/core";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { type OpenChannel, TauriApiClient } from "../src/TauriApiClient";

/** A Tauri channel whose messages go to `onMessage`. */
const openChannel: OpenChannel = (onMessage) => new Channel(onMessage);

const root = document.getElementById("root");
if (root === null) {
  throw new Error("next/index.html has no #root element");
}
createRoot(root).render(
  <StrictMode>
    <App apiClient={new TauriApiClient(invoke, openChannel)} />
  </StrictMode>,
);
