// The new interface's look in the real engine (docs/design/decisions.md, D2-1, D2-4, D2-11): the user's
// values as they come out, the density that follows the window, and the theme that follows Windows.
import type { Locator, Page } from "@playwright/test";

import { expect, fakeBackend, nextTest as test } from "../../fixtures";
import { focusProblems, inScheme, lines } from "../theme";

/** The page with every part, in a window of `width`. */
async function openParts(page: Page, width = 1280): Promise<void> {
  await page.setViewportSize({ width, height: 800 });
  await page.goto("/");
  await page.getByRole("link", { name: "Show the parts" }).click();
  await expect(page.getByRole("heading", { name: "Parts" })).toBeVisible();
}

/** `property` of `part` as the page computes it, lengths in pixels to a tenth. */
async function computed(part: Locator, property: string): Promise<string> {
  const value = await part.evaluate(
    (element, name) => getComputedStyle(element).getPropertyValue(name),
    property,
  );
  return value.replace(
    /[\d.]+px/g,
    (length) => `${Number(Number.parseFloat(length).toFixed(1))}px`,
  );
}

test.beforeEach(async ({ context }) => {
  await fakeBackend(context);
});

test("the values the user chose: type at 1.07, 8 px corners, the accent of hue 262", async ({
  page,
}) => {
  await openParts(page);
  await inScheme(page, "dark");
  const card = page.getByRole("region", { name: "Buttons" });
  const start = card.getByRole("button", { name: "Start" });

  expect(await computed(page.locator("body"), "font-size")).toBe("15px");
  expect(await computed(page.getByRole("heading", { name: "Parts" }), "font-size")).toBe("24.6px");
  expect(await computed(start, "border-radius")).toBe("8px");
  expect(await computed(card, "border-radius")).toBe("12px");
  expect(await computed(card, "padding")).toBe("19.2px");
  expect(await computed(card, "border-width")).toBe("0px");
  expect(await computed(card, "box-shadow")).not.toBe("none");
  expect(await computed(start, "background-color")).toBe("rgb(162, 192, 245)");
  expect(await computed(page.locator("body"), "background-color")).toBe("rgb(18, 21, 23)");

  await inScheme(page, "light");
  expect(await computed(start, "background-color")).toBe("rgb(44, 89, 176)");
  expect(await computed(page.locator("body"), "background-color")).toBe("rgb(237, 240, 243)");
});

test("a window under 960 px is compact by itself, and a table is in any window", async ({
  page,
}) => {
  await openParts(page, 960);
  const title = page.getByRole("heading", { name: "Parts" });
  const card = page.getByRole("region", { name: "Buttons" });
  const cell = page.getByRole("cell", { name: "Ate a steak" });
  expect(await computed(title, "font-size")).toBe("24.6px");
  expect(await computed(card, "padding")).toBe("19.2px");
  expect(await computed(cell, "font-size")).toBe("14px");

  await page.setViewportSize({ width: 959, height: 800 });

  expect(await computed(title, "font-size")).toBe("19.8px");
  expect(await computed(card, "padding")).toBe("16.1px");
  expect(await computed(page.locator("body"), "font-size")).toBe("14px");
  expect(await computed(cell, "font-size")).toBe("14px");
  // Nobody chose it, and nothing is kept for it.
  expect(await page.evaluate(() => Object.keys(localStorage))).toEqual([]);
});

test("a new PC starts as Windows is and follows it; a choice stays, until Like Windows again", async ({
  page,
}) => {
  await page.emulateMedia({ colorScheme: "light" });
  await openParts(page);
  const html = page.locator("html");
  const theme = page.getByRole("group", { name: "Theme" });
  await expect(theme.getByRole("button", { name: "Like Windows", pressed: true })).toBeVisible();
  await expect(html).toHaveClass(/\blight\b/);

  await page.emulateMedia({ colorScheme: "dark" });
  await expect(html).toHaveClass(/\bdark\b/);

  await theme.getByRole("button", { name: "Light", exact: true }).click();
  await expect(html).toHaveClass(/\blight\b/);

  await openParts(page);
  await expect(html).toHaveClass(/\blight\b/);
  await theme.getByRole("button", { name: "Like Windows" }).click();
  await expect(html).toHaveClass(/\bdark\b/);
});

test("--radius: 0 squares every part but the real circles", async ({ page }) => {
  await openParts(page);
  const rounded = await page.evaluate(() => {
    document.documentElement.style.setProperty("--radius", "0");
    return [...document.body.querySelectorAll("*")]
      .filter((element) => {
        const { width, height } = element.getBoundingClientRect();
        const corner = Number.parseFloat(getComputedStyle(element).borderTopLeftRadius);
        return corner > 0 && !(corner >= 9999 && Math.abs(width - height) <= 0.5);
      })
      .map((element) => element.outerHTML.slice(0, 120));
  });
  expect(rounded).toEqual([]);
});

// WebView2 paints a select's open list from these, and the list isn't in the DOM (ADR-0020, K).
test("the select and its options hold the theme's own grounds", async ({ page }) => {
  await openParts(page);
  const select = page.getByRole("combobox", { name: "Server" });
  const option = select.locator("option").first();
  for (const [scheme, field, popover, text] of [
    ["dark", "rgb(18, 21, 23)", "rgb(40, 42, 45)", "rgb(236, 238, 241)"],
    ["light", "rgb(255, 255, 255)", "rgb(254, 254, 255)", "rgb(30, 33, 36)"],
  ] as const) {
    await inScheme(page, scheme);
    expect(await computed(select, "background-color")).toBe(field);
    expect(await computed(option, "background-color")).toBe(popover);
    expect(await computed(option, "color")).toBe(text);
  }
});

test("the check of a control's line sees one that's too faint, and one that isn't there", async ({
  page,
}) => {
  await openParts(page);
  await inScheme(page, "light");
  const name = page.getByRole("textbox", { name: "Name", exact: true });
  expect((await lines(page)).low).toEqual([]);

  await name.evaluate((element) => element.style.setProperty("border-color", "var(--border)"));
  expect((await lines(page)).low.map(({ text }) => text)).toEqual(["<input> "]);

  await name.evaluate((element) => element.style.setProperty("border-style", "none"));
  expect((await lines(page)).low).toMatchObject([{ color: "no line", ratio: 1 }]);
});

test("a row and a choice say all they hold, word by word, and Enter presses them", async ({
  page,
}) => {
  await openParts(page);
  const row = page.getByRole("button", { name: "AfkBot1 Java Plays on Survival Signed in" });
  await row.focus();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("dialog", { name: "AfkBot1" })).toBeVisible();
  await page.keyboard.press("Escape");

  await page
    .getByRole("button", {
      name: "Everybody in the fleet They see it, and only you can change it.",
    })
    .press("Enter");
  await expect(page.getByRole("button", { name: /^Only me/, pressed: false })).toBeVisible();
});

test("the walk through the page sees a text that's too faint only while it has the focus", async ({
  page,
}) => {
  await openParts(page);
  await inScheme(page, "light");
  expect(await focusProblems(page)).toEqual([]);

  await page.getByRole("button", { name: "Later" }).evaluate((button) => {
    button.addEventListener("focus", () => button.style.setProperty("color", "var(--input)"));
  });

  expect(await focusProblems(page)).toEqual([
    expect.stringMatching(/^<button> Later: "Later" at 3\.\d+:1 while it has the focus$/),
  ]);
});

/** What's around `part` as it's painted, its shadow and an outline with it. */
async function painted(page: Page, part: Locator): Promise<string> {
  const box = await part.boundingBox();
  if (box === null) {
    throw new Error("nothing to see");
  }
  const clip = { x: box.x - 8, y: box.y - 8, width: box.width + 16, height: box.height + 16 };
  return (await page.screenshot({ clip })).toString("base64");
}

/** The largest step of 255 between two pictures of one size, in any pixel's red, green or blue. */
function largestStep(page: Page, before: string, now: string): Promise<number> {
  return page.evaluate(
    async (pictures) => {
      const [one, other] = await Promise.all(
        pictures.map(async (picture) => {
          const bytes = Uint8Array.from(atob(picture), (char) => char.charCodeAt(0));
          const image = await createImageBitmap(new Blob([bytes], { type: "image/png" }));
          const canvas = new OffscreenCanvas(image.width, image.height).getContext("2d");
          canvas?.drawImage(image, 0, 0);
          return canvas?.getImageData(0, 0, image.width, image.height).data;
        }),
      );
      if (one === undefined || other === undefined || one.length !== other.length) {
        throw new Error("two pictures of one size are needed");
      }
      return one.reduce((most, value, at) => Math.max(most, Math.abs(value - (other[at] ?? 0))), 0);
    },
    [before, now],
  );
}

/** The pointer that the page shows over the middle of `part`. */
function pointerOver(part: Locator): Promise<string> {
  return part.evaluate((element) => {
    const { left, top, width, height } = element.getBoundingClientRect();
    const under = document.elementFromPoint(left + width / 2, top + height / 2);
    return under === null ? "nothing there" : getComputedStyle(under).cursor;
  });
}

// The maintainer's: 65 %, and "They must still look clearly switched off: no hover, no press."
test("what's switched off is at 65 % and answers neither the pointer, a press nor a key", async ({
  page,
}) => {
  await openParts(page);
  const off = {
    "a filled button": page.getByRole("button", { name: "Off", exact: true }),
    "an outlined button": page.getByRole("button", { name: "Off, outlined" }),
    "a quiet button": page.getByRole("button", { name: "Off, quiet" }),
    "a removing button": page.getByRole("button", { name: "Off, removing" }),
    "a field": page.getByRole("textbox", { name: "Switched off" }),
    "a switch that's off": page.getByRole("switch", { name: "Fish by itself" }),
    "a switch that's on": page.getByRole("switch", { name: "Farm by itself" }),
    "a tick": page.locator("label", { hasText: "Not now" }),
    "a choice": page.getByRole("button", { name: "A list of people" }),
  };
  // Edge rounds a faded shadow one step up or down from one picture to the next, with nothing touched.
  const ROUNDING = 1;
  const change = async (part: Locator, before: string) =>
    largestStep(page, before, await painted(page, part));
  // All that's switched off on the page, so a new part of it can't be left out here.
  await expect(page.locator(":disabled")).toHaveCount(Object.keys(off).length);

  for (const scheme of ["dark", "light"] as const) {
    await inScheme(page, scheme);
    for (const [what, part] of Object.entries(off)) {
      await part.scrollIntoViewIfNeeded();
      await page.mouse.move(0, 0);
      const before = await painted(page, part);
      const box = await part.boundingBox();
      expect(await computed(part, "opacity"), `${what} in ${scheme}`).toBe("0.65");

      await page.mouse.move((box?.x ?? 0) + 12, (box?.y ?? 0) + (box?.height ?? 0) / 2);
      expect(await pointerOver(part), `${what} in ${scheme}, the pointer`).toBe("auto");
      expect(await change(part, before), `${what} in ${scheme}, hovered`).toBeLessThanOrEqual(
        ROUNDING,
      );

      await page.mouse.down();
      expect(await change(part, before), `${what} in ${scheme}, pressed`).toBeLessThanOrEqual(
        ROUNDING,
      );
      await page.mouse.up();

      // No key reaches it either, since it can't take the focus.
      await part.evaluate((element: HTMLElement) => element.focus());
      await expect(page.locator("body"), `${what} in ${scheme}, by key`).toBeFocused();
      expect(await change(part, before), `${what} in ${scheme}, by key`).toBeLessThanOrEqual(
        ROUNDING,
      );
    }

    // A field lies in the page's grey, and the accent is the one of what's off.
    const ground = (part: Locator) => computed(part, "background-color");
    expect(await ground(off["a field"]), scheme).toBe(await ground(page.locator("body")));
    const accent = await ground(off["a filled button"]);
    expect(await ground(off["a switch that's on"].locator("[data-slot=track]"))).toBe(accent);
    expect(await ground(page.getByRole("button", { name: "Start" })), scheme).not.toBe(accent);

    // The same look sees the difference on one that's on.
    const on = page.getByRole("button", { name: "Change" }).first();
    await on.scrollIntoViewIfNeeded();
    await page.mouse.move(0, 0);
    const before = await painted(page, on);
    await on.hover();
    expect(await pointerOver(on)).toBe("pointer");
    expect(await change(on, before)).toBeGreaterThan(ROUNDING);
  }
});
