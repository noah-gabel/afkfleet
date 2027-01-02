// The places of the new interface, a folder for each (ADR-0083). A new place adds one line here and
// touches no other file that a second place touches: its route is its folder's route.tsx, its rows
// for the sweep and the screenshots are apps/desktop/e2e/specs/next/<place>.rows.spec.ts.
// scripts/next-places.test.mjs holds all three.
export { route as parts } from "./parts/route";
export { route as start } from "./start/route";
export { route as windows } from "./windows/route";
