// What D2's scripts share: the installed Edge through apps/desktop's Playwright, a page of the prototype,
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
export const OUT = join(here, "../target/shots/d2");

export const LOOKS = { 1: "Graphite", 2: "Soft depth", 3: "Quiet" };
export const STYLES = { 1: "Travel", 2: "Settle", 3: "Dissolve" };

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

/** Presses the buttons `steps` name, one after the other, each in the sheet that's on top. A step can also do it itself. */
export async function walkTo(page, steps, pause = 450) {
  for (const step of steps) {
    if (typeof step === "function") {
      await step(page);
      await page.waitForTimeout(pause);
      continue;
    }
    await (await buttonOf(page, step)).click({ timeout: 8_000 });
    await page.waitForTimeout(pause);
  }
}

/** Which of `all` the command line asks for, all of them if none; stops at one that isn't there. */
export function askedOf(all, given) {
  const wrong = given.filter((one) => !all.includes(one));
  if (wrong.length > 0) {
    throw new Error(`there's no ${wrong.join(", ")}: there are ${all.join(", ")}`);
  }
  return given.length === 0 ? all : all.filter((one) => given.includes(one));
}

/** Runs in the page: what has the focus in the app, and what's wrong with how it's shown. */
export function focused() {
  const one = document.activeElement;
  const app = document.querySelector('[data-slot="app-window"]');
  if (one === null || !app.contains(one)) {
    return null;
  }
  window.ids ??= new Map();
  const id = window.ids.get(one) ?? window.ids.size;
  window.ids.set(one, id);
  const style = getComputedStyle(one);
  const wide = Number.parseFloat(style.outlineWidth);
  const off = Number.parseFloat(style.outlineOffset);
  const box = one.getBoundingClientRect();
  let problem = style.outlineStyle === "none" || wide < 2 ? "no outline" : null;
  if (box.width < 2 || box.height < 2) {
    problem = "not to be seen";
  }
  const ring = wide + off;
  // What's placed by itself is only cut off by what it's placed in.
  let isFree = false;
  for (let up = one.parentElement; problem === null && up !== null; up = up.parentElement) {
    const { overflowX, overflowY } = getComputedStyle(up);
    const { position } = getComputedStyle(up);
    if (
      (overflowX !== "visible" || overflowY !== "visible") &&
      !(isFree && position === "static")
    ) {
      const edge = up.getBoundingClientRect();
      const cut = Math.max(
        edge.left - (box.left - ring),
        edge.top - (box.top - ring),
        box.right + ring - edge.right,
        box.bottom + ring - edge.bottom,
      );
      if (cut > 1) {
        problem = `cut off by ${Math.round(cut)} px (${up.dataset.name ?? up.className.toString().slice(0, 40)})`;
      }
    }
    isFree = position === "absolute" || (isFree && position === "static");
    if (up === app) {
      break;
    }
  }
  return {
    id,
    problem,
    name: (one.getAttribute("aria-label") ?? one.textContent ?? "").trim().slice(0, 40),
    // The Tab key never stops here: the page put the focus on it itself (a heading that's read out).
    isPutThere: one.getAttribute("tabindex") === "-1",
  };
}
