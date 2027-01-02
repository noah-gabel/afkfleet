// Every part of the new interface, on the page that shows them all (docs/design/build-plan.md, number
// 2): its contrast in both themes, and its baselines, roomy and compact.
import { expect, fakeBackend, nextTest as test } from "../../fixtures";
import { inScheme, lines, switchedOff } from "../theme";
import { row } from "./row";

test("the parts", async ({ page, context }) => {
  await fakeBackend(context);
  await page.goto("/");
  await page.getByRole("link", { name: "Show the parts" }).click();
  await expect(page.getByRole("heading", { name: "Parts" })).toBeVisible();
  // Seven fields, three switches and ticks that are on or off, none of them switched off.
  expect((await lines(page)).walked).toBe(10);

  await row(page, "The parts", { height: 2100, small: true, smallHeight: 2100 });
});

// WCAG exempts what's switched off; D2-5 wants it measured all the same. These are its numbers, so a
// change of the look that makes it fainter shows here.
test("what's switched off is no fainter than at the 65 % the maintainer chose", async ({
  page,
  context,
}) => {
  await fakeBackend(context);
  await page.goto("/");
  await page.getByRole("link", { name: "Show the parts" }).click();

  for (const [scheme, lowest] of [
    ["dark", { text: "Off, removing", ratio: 3.62 }],
    ["light", { text: "Off, removing", ratio: 3.06 }],
  ] as const) {
    await inScheme(page, scheme);
    const off = [...(await switchedOff(page))].sort((a, b) => a.ratio - b.ratio);
    expect(off.length).toBe(7);
    expect(off[0], scheme).toMatchObject(lowest);
  }
});
