// What the scripts share that picture whole ways through a topic (shots-d6.mjs, shots-d9.mjs): the steps a
// way is made of, and walking it on a fresh page. Each picture is listed in index.md with the clicks that led
// to it. A way stops where something it needs isn't there or the page reports an error, and then the script
// ends with 1 and says which. It needs what `shots.mjs` needs: the installed Edge, and `pnpm install` once at
// the repository's root.
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium, FILE, load, MINE } from "./edge.mjs";

/** A picture of what's there now. */
export const picture = (name) => ({ name });
/** Until the app says `words` somewhere, and a picture of it. */
export const until = (words, name) => ({ until: words, name });
/** Until the app says `words`, without a picture. */
export const wait = (words) => ({ wait: words });
/** The part that must not be there any more. */
export const gone = (part) => ({ gone: part });
/** Something out of the bar's "Make it happen". */
export const make = (what) => ({ make: what });
/** `text` typed into the field called `field`. */
export const type = (field, text) => ({ field, text });
/** `option` chosen in the list called `field`. */
export const choose = (field, option) => ({ field, option });
/** The part called `part` scrolled into sight, the one with `words` in it. */
export const show = (part, words = "") => ({ show: part, words });
/** A click on the part called `part`, the one with `words` in it. */
export const press = (part, words = "") => ({ press: part, words });
/** Keys pressed one after the other. */
export const keys = (...all) => ({ keys: all });
/** A button of the prototype's own bar. */
export const bar = (button) => ({ bar: button });
/** The app's own Back. */
/** Whatever else: `act` gets the page and the app's window, and `says` is how the list calls it. */
export const does = (says, act) => ({ says, act });
export const BACK = /^Back/;

/** The list as it `was`, with what's in `now` in the place of the same ways, or after them. */
function joined(was, now) {
  const [head, ...ways] = was.split(/^(?=### )/m);
  const titleOf = (way) => way.slice(0, way.indexOf("\n"));
  const all = new Map(ways.map((way) => [titleOf(way), way]));
  for (const way of now.split(/^(?=### )/m).slice(1)) {
    all.set(titleOf(way), `${way.trimEnd()}\n\n`);
  }
  return `${[head, ...all.values()].join("").trimEnd()}\n`;
}

/**
 * Walks the ways of `topic`, each opened with `first` and its own choices. Words on the command line take
 * only the ways whose title has one of them.
 */
export async function startWalks(topic, title, first = {}) {
  const asked = process.argv.slice(2).map((one) => one.toLowerCase());
  const OUT = join(dirname(fileURLToPath(import.meta.url)), `../target/shots/${topic}`);
  if (asked.length === 0) {
    rmSync(OUT, { recursive: true, force: true });
  }
  mkdirSync(OUT, { recursive: true });
  const browser = await chromium.launch({ channel: "msedge" });
  const index = [`# ${title}`, ""];
  const failed = [];
  let taken = 0;

  /** One way through the app on a fresh page. The clicks between two pictures are listed with the second. */
  async function walk(title, { width = 800, theme = "dark", mine = false, ...others }, steps) {
    if (asked.length > 0 && !asked.some((word) => title.toLowerCase().includes(word))) {
      return;
    }
    const choices = {
      topic,
      ...first,
      ...others,
      w: width,
      t: theme,
    };
    index.push("", `### ${title}${mine ? ", in the user's own file" : ""}`, "");
    index.push(`Opened with \`#${new URLSearchParams(choices)}\`.`, "");
    // D7 has the pretended game under the app: the large window is whole only on a higher page.
    const height = topic === "d7" ? 1050 : 900;
    const page = await browser.newPage({ viewport: { width: 1400, height } });
    if (!mine) {
      await page.context().grantPermissions(["clipboard-read", "clipboard-write"]);
    }
    const broke = [];
    page.on("pageerror", (error) => broke.push(error.message));
    page.on("console", (line) => {
      if (line.type() === "error") {
        broke.push(line.text());
      }
    });
    const win = page.locator('[data-slot="app-window"]');
    const slug = `${title.toLowerCase().replace(/[^a-z0-9]+/g, "-")}${mine ? "-mine" : ""}`;
    let said = [];
    let number = 0;
    let last = "the start";
    /** A sheet's own parts come first while one is open; `anywhere` also takes what lies under it. */
    const part = async (name, words, anywhere = false) => {
      const sheets = win.locator('[role="dialog"]:not([data-ghost] *)');
      const open = anywhere ? 0 : await sheets.count();
      return (open > 0 ? sheets.nth(open - 1) : win)
        .locator(`[data-name="${name}"]:not([data-ghost] *)`)
        .filter({ visible: true, hasText: words })
        .first();
    };
    try {
      await load(page, mine ? MINE : FILE, choices);
      for (const step of steps) {
        last = step instanceof RegExp ? String(step) : JSON.stringify(step);
        if (step instanceof RegExp) {
          const sheets = win.locator('[role="dialog"]:not([data-ghost] *)');
          const open = await sheets.count();
          const top = open > 0 ? sheets.nth(open - 1) : win;
          const button = top
            .getByRole("button", { name: step })
            .or(top.getByRole("switch", { name: step }))
            .filter({ visible: true })
            .first();
          said.push(
            await button.evaluate(
              (el) => el.getAttribute("aria-label") ?? el.innerText.split("\n")[0],
              undefined,
              { timeout: 4000 },
            ),
          );
          await button.click({ timeout: 4000 });
          await page.waitForTimeout(400);
        } else if (step.press !== undefined) {
          const one = await part(step.press, step.words);
          said.push(
            await one.evaluate(
              (el) => el.getAttribute("aria-label") ?? el.innerText.split("\n")[0],
              undefined,
              { timeout: 4000 },
            ),
          );
          await one.click({ timeout: 4000 });
          await page.waitForTimeout(400);
        } else if (step.make !== undefined) {
          const menu = page.locator('[data-slot="make-it-happen"]');
          await menu.getByRole("button", { name: "Make it happen" }).click({ timeout: 4000 });
          await menu.getByRole("button", { name: step.make, exact: true }).click({ timeout: 4000 });
          said.push(`Make it happen: ${step.make} (in the bar)`);
          await page.waitForTimeout(600);
        } else if (step.bar !== undefined) {
          await page
            .locator('[data-slot="prototype-bar"]')
            .getByRole("button", { name: step.bar, exact: true })
            .click({ timeout: 4000 });
          said.push(`${step.bar} (in the bar)`);
          await page.waitForTimeout(300);
        } else if (step.act !== undefined) {
          await step.act(page, win);
          said.push(step.says);
          await page.waitForTimeout(300);
        } else if (step.keys !== undefined) {
          for (const key of step.keys) {
            await page.keyboard.press(key);
            await page.waitForTimeout(80);
          }
          said.push(`the keys ${step.keys.join(", ")}`);
          await page.waitForTimeout(300);
        } else if (step.field !== undefined) {
          // A list's label may stand around it, and then holds the list's own words too.
          const field = win
            .getByLabel(step.field, { exact: step.option === undefined })
            .filter({ visible: true })
            .last();
          if (step.option === undefined) {
            await field.fill(step.text, { timeout: 4000 });
            said.push(`${step.text} typed into ${step.field}`);
          } else {
            await field.selectOption({ label: step.option }, { timeout: 4000 });
            said.push(`${step.option} chosen in ${step.field}`);
          }
          await page.waitForTimeout(250);
        } else if (step.show !== undefined) {
          await (await part(step.show, step.words)).evaluate(
            (el) => el.scrollIntoView({ block: "center" }),
            undefined,
            { timeout: 4000 },
          );
          await page.waitForTimeout(250);
        } else if (step.gone !== undefined) {
          await (await part(step.gone, "", true)).waitFor({ state: "hidden", timeout: 20_000 });
        } else {
          const words = step.until ?? step.wait;
          if (words !== undefined) {
            await win
              .getByText(words)
              .filter({ visible: true })
              .first()
              .waitFor({ timeout: 40_000 });
          }
          if (step.name === undefined) {
            continue;
          }
          await page.waitForTimeout(450);
          number += 1;
          const name = `${slug}-${String(number).padStart(2, "0")}-${step.name}.png`;
          await win.screenshot({ path: join(OUT, name) });
          taken += 1;
          const way = said.map((one) => `"${one.trim()}"`).join(" → ");
          index.push(
            `${number}. \`${name}\`: ${way === "" ? (words === undefined ? "as it is" : "waited") : way}`,
          );
          said = [];
        }
      }
      if (broke.length > 0) {
        throw new Error(`the page reported: ${broke[0]}`);
      }
    } catch (error) {
      failed.push(
        `${title}${mine ? " (mine)" : ""}, at ${last}: ${String(error.message).split("\n")[0]}`,
      );
      await win.screenshot({ path: join(OUT, `failed-${slug}.png`) }).catch(() => {});
    }
    await page.close();
  }

  /** Writes the list, says what went wrong, and closes the browser. */
  async function done() {
    await browser.close();
    const list = join(OUT, "index.md");
    const now = `${index.join("\n")}\n`;
    // Taken in pieces, each piece keeps what the ones before it wrote about their own ways.
    writeFileSync(
      list,
      asked.length > 0 && existsSync(list) ? joined(readFileSync(list, "utf8"), now) : now,
    );
    console.log(`${taken} pictures in ${OUT}`);
    for (const one of failed) {
      console.error(`FAILED ${one}`);
    }
    process.exitCode = failed.length === 0 ? 0 : 1;
  }
  return { walk, done };
}
