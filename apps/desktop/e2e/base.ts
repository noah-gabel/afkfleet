// The origin of the specs' pages (Plan.md P8.9): the Playwright configs' base URL, the origin
// the fake's handlers answer on, and the one every context answers from the e2e build on disk
// (fixtures.ts). Nothing listens there: no request of a spec leaves the browser's routing.
export const BASE_URL = "http://127.0.0.1:4173";
