// What opens in the new interface (docs/design/build-plan.md, number 3): its contrast in both themes and its
// baselines, with the blur behind a window and without it.
import type { Page } from "@playwright/test";

import { expect, fakeBackend, nextTest as test } from "../../fixtures";
import { textsInBothThemes } from "../theme";
import { row } from "./row";

test.beforeEach(async ({ page, context }) => {
  await fakeBackend(context);
  await openWindowsPage(page);
});

async function openWindowsPage(page: Page): Promise<void> {
  await page.goto("/");
  await page.getByRole("link", { name: "Show the parts" }).click();
  await page.getByRole("link", { name: "Windows and motion" }).click();
  await expect(page.getByRole("heading", { name: "Windows and motion" })).toBeVisible();
}

test("a question in its place", async ({ page }) => {
  await page.getByRole("button", { name: "Remove AfkBot1" }).click();
  await row(page, "Windows and motion, a question");
});

test("a window, with the blur and without it", async ({ page }) => {
  await page.getByRole("button", { name: "Open a window" }).click();
  await expect(page.getByRole("dialog", { name: "AfkBot1" })).toBeVisible();
  await row(page, "A window");

  await page.keyboard.press("Escape");
  await page.getByRole("switch", { name: "Blur" }).click();
  await page.getByRole("button", { name: "Open a window" }).click();
  await row(page, "A window without the blur", { small: true });
});

// A Tab past their end closes them, as it should; windows.spec.ts goes through their stops.
test("a menu, and the words of a question mark", async ({ page }) => {
  await page.getByRole("button", { name: "Server: Survival" }).click();
  await expect(page.getByRole("button", { name: "Skyblock" })).toBeVisible();
  await textsInBothThemes(page, "A menu");

  await page.getByRole("button", { name: "About: Menus" }).click();
  await expect(page.getByText("Anything longer gets a window.")).toBeVisible();
  await expect(page.getByRole("button", { name: "Skyblock" })).toBeHidden();
  await textsInBothThemes(page, "The words of a question mark");
});
