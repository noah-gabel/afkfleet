// The e2e build's CSP (Plan.md P8.9): the release CSP of tauri.conf.json with only
// `connect-src` changed, and what the page is really served with (e2e/fixtures.ts).
import { readFileSync } from "node:fs";

import { directives, e2eCsp } from "../csp";
import { expect, fakeBackend, test } from "../fixtures";

/** The release CSP, as tauri.conf.json holds it. */
const RELEASE: string = JSON.parse(
  readFileSync(new URL("../../src-tauri/tauri.conf.json", import.meta.url), "utf8"),
).app.security.csp;

test("is the release CSP with only connect-src 'self'", () => {
  const release = directives(RELEASE);
  const e2e = directives(e2eCsp(RELEASE));

  expect(e2e.get("connect-src")).toBe("'self'");
  release.delete("connect-src");
  e2e.delete("connect-src");
  expect(e2e).toEqual(release);
  expect(release.size).toBeGreaterThan(0);
});

test("is what the page is served with, on every route of the app", async ({ context, page }) => {
  await fakeBackend(context);

  for (const path of ["/", "/a/route/of/the/app"]) {
    const served = await page.goto(path);

    expect(served?.status(), path).toBe(200);
    expect(served?.headers()["content-security-policy"], path).toBe(e2eCsp(RELEASE));
  }
});
