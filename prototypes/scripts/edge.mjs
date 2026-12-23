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

/** Presses the buttons `steps` name, one after the other, each in the sheet that's on top. A step can also do it itself. */
export async function walkTo(page, steps, pause = 450) {
  for (const step of steps) {
    if (typeof step === "function") {
      await step(page);
      await page.waitForTimeout(pause);
      continue;
    }
    const sheets = app(page).locator('[role="dialog"]:not([data-ghost] *)');
    const many = await sheets.count();
    await (many > 0 ? sheets.nth(many - 1) : app(page))
      .getByRole("button", { name: step })
      .filter({ visible: true })
      .first()
      .click({ timeout: 8_000 });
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

/** The screens a look is measured on: a name, what to open, and the buttons to press. */
export const WALKS = [
  ["overview", { topic: "d1", o: "e" }, []],
  ["bot page", { topic: "d1", o: "e" }, [/^BerryBot/]],
  ["job sheet", { topic: "d1", o: "e" }, [/^BerryBot/, /^Change job/]],
  ["menu", { topic: "d1", o: "e" }, [/^kim/]],
  ["first run", { topic: "d1", o: "e", who: "new" }, []],
  ["audit log", { topic: "d1", o: "e", who: "admin" }, [/^Admin/, /^Audit log/]],
  ["agents", { topic: "d1", o: "e", who: "admin" }, [/^Admin/, /^Agents/]],
  ["D3 A", { topic: "d3", o: "a" }, [/^BerryBot/]],
  ["D3 A, jobs", { topic: "d3", o: "a" }, [/^BerryBot/, /^Change job/]],
  ["D3 A, spot", { topic: "d3", o: "a" }, [/^AfkBot1/, /^Change job/, /^Click-farm/]],
  ["D3 A, schedule", { topic: "d3", o: "a" }, [/^BerryBot/, /^Settings of Pay/, /^On a sch/]],
  ["D3 A, sent and read", { topic: "d3", o: "a" }, [/^BerryBot/, /^What it sent/, /\/sell/]],
  ["D3 A, Control", { topic: "d3", o: "a", who: "admin" }, [/^Miner_2/, /^Settings of Pay/]],
  ["Workshop", { topic: "d3", o: "a", who: "admin" }, [/^Workshop/]],
  ["D3 B", { topic: "d3", o: "b" }, [/^BerryBot/]],
  ["D3 C", { topic: "d3", o: "c" }, [/^BerryBot/]],
];
