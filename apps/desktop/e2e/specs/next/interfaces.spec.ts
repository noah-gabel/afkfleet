// The two interfaces' e2e builds, each in Edge under the release CSP (ADR-0083).
import { expect, fakeBackend, nextTest, test } from "../../fixtures";

nextTest(
  "the new interface's window says whose it is and that it's the new one",
  async ({ page, context }) => {
    await fakeBackend(context);
    await page.goto("/");

    await expect(page.getByRole("heading", { name: "afkfleet" })).toBeVisible();
    await expect(
      page.getByText("This is the new interface. So far you can look at its parts."),
    ).toBeVisible();
    await expect(page.getByRole("heading", { name: "Log in" })).toHaveCount(0);
  },
);

nextTest("the new interface takes the theme that today's remembered", async ({ page, context }) => {
  await page.emulateMedia({ colorScheme: "light" });
  await fakeBackend(context);
  await page.goto("/");
  await page.evaluate(() => localStorage.setItem("afkfleet.theme", "dark"));
  await page.reload();

  await expect(page.locator("html")).toHaveClass(/\bdark\b/);
  await expect(page.getByRole("heading", { name: "afkfleet" })).toBeVisible();
});

// Before number 21 of docs/design/build-plan.md nothing at run time switches it: no address, no key
// of localStorage, no setting.
for (const address of ["/next", "/?next", "/?interface=next", "/#next", "/?page=next"]) {
  test(`today's page stays today's at ${address}`, async ({ page, context }) => {
    await fakeBackend(context);
    await page.addInitScript(() => {
      localStorage.setItem("afkfleet.next", "1");
      localStorage.setItem("afkfleet.interface", "next");
    });
    await page.goto(address);

    await expect(page.getByRole("heading", { name: "Log in" })).toBeVisible();
    await expect(page.getByText("This is the new interface.")).toHaveCount(0);
  });
}
