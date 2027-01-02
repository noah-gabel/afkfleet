// The start of the new interface (ADR-0083): its rows, which measure in Edge and are their own
// baselines in the screenshots' project, as theme-sweep.spec.ts's are for today's.
import { expect, fakeBackend, nextTest as test } from "../../fixtures";
import { row } from "./row";

test("the start", async ({ page, context }) => {
  await fakeBackend(context);
  await page.goto("/");
  await expect(page.getByRole("heading", { name: "afkfleet" })).toBeVisible();

  await row(page, "The start");
});
