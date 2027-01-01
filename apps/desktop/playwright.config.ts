// Playwright for the e2e build (Plan.md P8.9, ADR-0017): the installed Microsoft Edge, the
// engine of the app's WebView2, so nothing is downloaded (`channel: "msedge"`; no
// `playwright install`). No server is started: the specs' pages are answered from dist-e2e/,
// or the new interface's dist-e2e-next/, which `just e2e` builds first, by the browser context's routing (e2e/fixtures.ts,
// e2e/served.ts), so `baseURL` is an origin nothing listens on.
// The specs are e2e/**/*.spec.ts: the browser specs in e2e/specs, Node-only ones in e2e/unit.
// Here the sweep's rows measure; the screenshot baselines come only from
// playwright.shots.config.ts in Playwright's pinned image, so nothing here may write one.
import { defineConfig, devices } from "@playwright/test";

import { BASE_URL } from "./e2e/base";

const ci = process.env.CI !== undefined;

export default defineConfig({
  testDir: "e2e",
  testMatch: "**/*.spec.ts",
  // The screenshots' container writes there: nothing in it may ever run here (S130).
  testIgnore: ["baselines/**"],
  outputDir: "test-results",
  updateSnapshots: "none",
  forbidOnly: ci,
  retries: 0,
  reporter: ci ? [["list"], ["github"]] : "list",
  use: {
    ...devices["Desktop Edge"],
    channel: "msedge",
    baseURL: BASE_URL,
    permissions: ["clipboard-read", "clipboard-write"],
  },
});
