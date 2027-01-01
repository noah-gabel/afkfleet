// What the browser scripts share: the installed Edge through apps/desktop's Playwright, a page of the prototype,
// and how to find and press what's on it. A setting the prototype doesn't know is an error here: one was
// ignored once, and what was measured then was something else than the table said.
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
export const { chromium } = createRequire(join(here, "../../apps/desktop/package.json"))(
  "@playwright/test",
);
/** The file for friends, and the user's own with Mojang's textures. */
export const FILE = join(here, "../target/afkfleet-prototype.html");
export const MINE = join(here, "../target/afkfleet-prototype-mine.html");

/** The address of `file` with `choices`. */
export const linkTo = (file, choices) =>
  `${pathToFileURL(file).href}#${new URLSearchParams(choices)}`;

/** Loads `file` with `choices` into `page`; stops if the prototype didn't understand one of them. */
export async function load(page, file, choices) {
  await page.goto("about:blank");
  await page.goto(linkTo(file, choices));
  await page.locator("html[data-unread]").waitFor({ state: "attached", timeout: 10_000 });
  const unread = await page.locator("html").getAttribute("data-unread");
  if (unread !== "") {
    throw new Error(
      `the prototype doesn't know this in ${new URLSearchParams(choices)}: ${unread}`,
    );
  }
}

export const app = (page) => page.locator('[data-slot="app-window"]');
export const named = (page, name) =>
  app(page).locator(`[data-name="${name}"]`).filter({ visible: true });

/** The first button called `name` in what's in front: the sheet that's open, or the whole app. */
export async function buttonOf(page, name) {
  const sheets = app(page).locator('[role="dialog"]:not([data-ghost] *)');
  const many = await sheets.count();
  return (many > 0 ? sheets.nth(many - 1) : app(page))
    .getByRole("button", { name })
    .filter({ visible: true })
    .first();
}
