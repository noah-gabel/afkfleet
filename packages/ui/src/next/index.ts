// The new interface's entry (docs/design/build-plan.md; ADR-0083). Nothing that ships imports it
// before number 21 of that plan: scripts/next-guard.mjs fails a release's page that holds any of it.
export { App } from "./App";
