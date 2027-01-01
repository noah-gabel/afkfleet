// What opens in the new interface, in the real engine (docs/design/decisions.md, D2-1, D2-2, D2-7): the focus
// stays in a window, the motion turns around, and nothing of a secret is left.
import type { Page } from "@playwright/test";

import { expect, fakeBackend, nextTest as test } from "../../fixtures";
import { focusProblems, inScheme } from "../theme";

/** The page with the windows; everything moves there with `moves`. */
async function openWindowsPage(page: Page, moves = false): Promise<void> {
  await page.goto(moves ? "/?motion" : "/");
  await page.getByRole("link", { name: "Show the parts" }).click();
  await page.getByRole("link", { name: "Windows and motion" }).click();
  await expect(page.getByRole("heading", { name: "Windows and motion" })).toBeVisible();
}

test.beforeEach(async ({ context }) => {
  await fakeBackend(context);
});

const press = (page: Page, name: string) => page.getByRole("button", { name, exact: true }).click();

test("the Tab key stays in the window, and the focus comes back to what opened it", async ({
  page,
}) => {
  await openWindowsPage(page);
  await page.getByRole("button", { name: "Open a window" }).press("Enter");
  const dialog = page.getByRole("dialog", { name: "AfkBot1" });
  await expect(dialog).toBeFocused();

  const stops: string[] = [];
  for (let at = 0; at < 20; at += 1) {
    await page.keyboard.press("Tab");
    stops.push(
      await page.evaluate(() => {
        const active = document.activeElement;
        if (active === null || active === document.body) {
          return "the browser's own";
        }
        const name = active.getAttribute("aria-label") ?? active.textContent;
        return active.closest("[role=dialog]") === null ? `outside: ${name}` : (name ?? "");
      }),
    );
  }

  expect(stops.filter((stop) => stop.startsWith("outside"))).toEqual([]);
  expect(stops.slice(0, 7)).toEqual([
    "Close",
    "",
    "About: Who may use it",
    "A friendMay control itOnline",
    "Add somebody",
    "Cancel",
    "Save",
  ]);
  // Around the end it's the same window again.
  expect(stops.filter((stop) => stop === "Close").length).toBeGreaterThan(1);

  await page.keyboard.press("Escape");
  await expect(page.getByRole("button", { name: "Open a window" })).toBeFocused();
});

test("a menu in a window goes by the keyboard, and Escape closes one thing at a time", async ({
  page,
}) => {
  await openWindowsPage(page);
  await press(page, "Open a window");
  const add = page.getByRole("button", { name: "Add somebody" });
  await add.press("Enter");
  await page.keyboard.press("ArrowDown");
  await expect(page.getByRole("button", { name: "A friend", exact: true })).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(add).toBeFocused();
  await expect(page.getByRole("button", { name: "Somebody else" })).toBeHidden();

  // What a menu opens comes from the menu's own button, and goes back to it.
  await add.press("Enter");
  await page.getByRole("button", { name: "Somebody else" }).click();
  await expect(page.getByRole("dialog", { name: "A friend" })).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(add).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Open a window" })).toBeFocused();
});

test("one window in another's place gives the focus back to what opened the first", async ({
  page,
}) => {
  await openWindowsPage(page);
  await press(page, "Open a wide one");
  await press(page, "Next");
  await expect(page.getByRole("dialog", { name: "What it does" })).toBeFocused();
  await expect(page.getByRole("dialog")).toHaveCount(1);
  await press(page, "Done");
  await expect(page.getByRole("button", { name: "Open a wide one" })).toBeFocused();
});

test("every entry of an open menu shows its focus in both themes", async ({ page }) => {
  await openWindowsPage(page);
  for (const scheme of ["dark", "light"] as const) {
    await inScheme(page, scheme);
    await press(page, "Server: Survival");
    await expect(page.getByRole("button", { name: "Creative" })).toBeVisible();
    expect(await focusProblems(page), scheme).toEqual([]);
  }
});

test("what floats stays in the window, and opens upwards where there's no room below", async ({
  page,
}) => {
  await openWindowsPage(page);
  const list = page.getByRole("button", { name: "Creative" }).locator("xpath=ancestor::ul/..");
  const places = async () => {
    const button = await page.getByRole("button", { name: "Server: Survival" }).boundingBox();
    const box = await list.boundingBox();
    expect(button !== null && box !== null).toBe(true);
    return { button: button ?? { y: 0, height: 0 }, box: box ?? { y: 0, height: 0 } };
  };
  await press(page, "Server: Survival");
  const below = await places();
  expect(below.box.y).toBeCloseTo(below.button.y + below.button.height + 6, 0);
  await page.keyboard.press("Escape");

  await page.setViewportSize({ width: 800, height: 340 });
  await press(page, "Server: Survival");
  const above = await places();
  expect(above.box.y + above.box.height).toBeCloseTo(above.button.y - 6, 0);
  await page.keyboard.press("Escape");

  await page.setViewportSize({ width: 500, height: 600 });
  await press(page, "About: Menus");
  const words = await page.getByRole("status").locator("> div").boundingBox();
  expect(words?.x).toBeGreaterThanOrEqual(12);
  expect((words?.x ?? 0) + (words?.width ?? 0)).toBeLessThan(489);
});

test("without the blur the page behind a window is darker, and this PC remembers it", async ({
  page,
}) => {
  await openWindowsPage(page);
  const shade = () =>
    page.locator("[data-slot=shade]").evaluate((element) => {
      const { backdropFilter, backgroundColor } = getComputedStyle(element);
      return [backdropFilter, backgroundColor];
    });
  await inScheme(page, "dark");
  await press(page, "Open a window");
  expect(await shade()).toEqual(["blur(5px)", "rgba(7, 9, 11, 0.5)"]);
  await page.keyboard.press("Escape");
  await page.getByRole("switch", { name: "Blur" }).click();

  await openWindowsPage(page);
  await press(page, "Open a window");

  expect(await shade()).toEqual(["none", "rgba(7, 9, 11, 0.75)"]);
});

test("a switch's knob goes on the spring, at once with less motion, and not at all when it's off", async ({
  page,
}) => {
  const knob = () =>
    page
      .getByRole("switch", { name: "Blur" })
      .locator("[data-slot=track] > span")
      .evaluate((element) => {
        const { transitionProperty, transitionDuration } = getComputedStyle(element);
        const at = transitionProperty.split(", ").indexOf("translate");
        return transitionDuration.split(", ")[at] ?? "off";
      });
  await openWindowsPage(page, true);
  expect(await knob()).toBe("0.393s");

  await page.emulateMedia({ reducedMotion: "reduce" });
  expect(await knob()).toBe("0s");

  await openWindowsPage(page);
  expect(await knob()).toBe("off");
});

test.describe("on a clock that the test moves", () => {
  const FRAME = 16;
  /** What a window moves between two frames at most, in pixels; its whole way is some 60. */
  const STEP = 5;
  /** What's seen of the window, open or closing. */
  const seen = (page: Page) =>
    page.evaluate(() => {
      const panel = document.querySelector<HTMLElement>("[data-slot=shade] + div");
      return panel === null
        ? null
        : {
            left: panel.getBoundingClientRect().left,
            opacity: Number(getComputedStyle(panel).opacity),
            isClosing: panel.closest("[data-ghost]") !== null,
          };
    });

  test.beforeEach(async ({ page }) => {
    await page.clock.install();
    await openWindowsPage(page, true);
    await page.clock.pauseAt(Date.now() + 60_000);
  });

  test("a window turns around in the middle, closing and opening again, without a jump", async ({
    page,
  }) => {
    await press(page, "Open a window");
    await page.clock.runFor(3 * FRAME);
    const opening = await seen(page);
    expect(opening?.opacity).toBeGreaterThan(0);
    expect(opening?.opacity).toBeLessThan(1);

    await page.keyboard.press("Escape");
    const closing = await seen(page);
    expect(closing?.isClosing).toBe(true);
    expect(Math.abs((closing?.left ?? 0) - (opening?.left ?? 0))).toBeLessThan(STEP);
    expect(Math.abs((closing?.opacity ?? 0) - (opening?.opacity ?? 0))).toBeLessThan(0.2);

    await page.clock.runFor(FRAME);
    const before = await seen(page);
    await page.keyboard.press("Enter");
    const again = await seen(page);
    expect(again?.isClosing).toBe(false);
    expect(Math.abs((again?.left ?? 0) - (before?.left ?? 0))).toBeLessThan(STEP);

    await page.clock.runFor(60 * FRAME);
    expect((await seen(page))?.opacity).toBe(1);
    await page.keyboard.press("Escape");
    await page.clock.runFor(60 * FRAME);
    expect(await seen(page)).toBeNull();
  });

  test("a press where the X will be closes the window, however far it has come", async ({
    page,
  }) => {
    await press(page, "Open a window");
    await page.clock.runFor(60 * FRAME);
    const box = await page.getByRole("button", { name: "Close" }).boundingBox();
    const at = { x: (box?.x ?? 0) + 18, y: (box?.y ?? 0) + 18 };
    await page.keyboard.press("Escape");
    await page.clock.runFor(60 * FRAME);

    await page.getByRole("button", { name: "Open a window" }).press("Enter");
    for (let frame = 0; frame < 30; frame += 1) {
      const isClosing = await page.evaluate(
        ({ x, y }) =>
          document.elementFromPoint(x, y)?.closest("[data-slot=shade], [aria-label=Close]") != null,
        at,
      );
      expect(isClosing, `frame ${frame}`).toBe(true);
      await page.clock.runFor(FRAME);
    }
  });

  test("a window with a secret leaves nothing behind, in the very moment it closes", async ({
    page,
  }) => {
    await press(page, "Open one with a secret");
    await page.clock.runFor(60 * FRAME);
    await expect(page.getByText("EXAMPLE1")).toBeVisible();

    await page.keyboard.press("Escape");

    expect(await seen(page)).toBeNull();
    expect(await page.evaluate(() => document.body.innerHTML.includes("EXAMPLE1"))).toBe(false);
  });
});
