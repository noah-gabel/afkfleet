// Measures what the blur behind a sheet costs on this PC, in a real window.
//
// Run `pnpm mine` first, then from this folder: `node scripts/measure-blur.mjs`. An Edge window opens for
// about a minute and a half with the user's own file at 800×600 and opens and closes a sheet by itself,
// 20 times with the blur and 20 times without it, in dark and then in light. Leave the window in front
// and don't touch anything. The result is in target/shots/d2/blur.md. With Minecraft running beside it
// the numbers say what the blur costs while playing; this script never starts it or looks for it.
//
// A frame's time is the gap between two of the page's own turns, so it shows what a person sees as a
// stutter, whoever caused it: the page, the browser or the graphics card. Exit code 1 if the blur wasn't
// really on, or not really off.
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import process from "node:process";
import { app, chromium, load, MINE, named, OUT } from "./edge.mjs";

const TIMES = 20;
/** How long a sheet is on its way, with some room: every frame in it counts. */
const LOOKED_AT = 450;
mkdirSync(OUT, { recursive: true });
const given = process.argv.slice(2);
if (given.length > 0) {
  throw new Error(`this script takes no settings, and it got ${given.join(" ")}`);
}

const began = new Date();
const browser = await chromium.launch({
  channel: "msedge",
  headless: false,
  args: ["--window-size=1300,860", "--window-position=60,40"],
});
const page = await (await browser.newContext({ viewport: null })).newPage();

/** The gaps between the page's frames in the next `ms`, and whether it had the focus all the time. */
const frames = (ms) =>
  page.evaluate(
    (ms) =>
      new Promise((done) => {
        const gaps = [];
        let hadFocus = document.hasFocus() && document.visibilityState === "visible";
        let last = null;
        let begin = null;
        const step = (now) => {
          begin ??= now;
          if (last !== null) {
            gaps.push(now - last);
          }
          last = now;
          hadFocus &&= document.hasFocus() && document.visibilityState === "visible";
          if (now - begin < ms) {
            requestAnimationFrame(step);
          } else {
            done({ gaps, hadFocus });
          }
        };
        requestAnimationFrame(step);
      }),
    ms,
  );
const median = (numbers) =>
  numbers.toSorted((one, other) => one - other)[Math.floor(numbers.length / 2)];

/** What's really behind the sheet: the strength the browser works with. */
const behind = () =>
  page.evaluate(() => {
    const all = [...document.querySelectorAll('[data-slot="app-window"] *')].map(
      (one) => getComputedStyle(one).backdropFilter,
    );
    return all.find((one) => one !== "none" && one !== "") ?? "none";
  });

const rows = [];
const wrong = [];
let hadFocus = true;
let refresh = 0;
for (const theme of ["dark", "light"]) {
  for (const blur of [5, 0]) {
    // The numbers are the user's: look 2, motion 2. "real" keeps the world's own changes out of it.
    await load(page, MINE, {
      topic: "d3",
      o: "a",
      who: "user",
      look: 2,
      m: 2,
      t: theme,
      w: 800,
      time: "real",
      ...(blur === 5 ? {} : { tune: `blur:${blur}` }),
    });
    await app(page)
      .getByRole("button", { name: /^BerryBot/ })
      .first()
      .click();
    await page.waitForTimeout(700);
    // The screen's own rate, from a second in which nothing happens.
    if (refresh === 0) {
      refresh = median((await frames(1000)).gaps);
    }
    const gaps = { open: [], close: [] };
    const seen = new Set();
    for (let nth = 0; nth < TIMES; nth += 1) {
      for (const way of ["open", "close"]) {
        const looking = frames(LOOKED_AT);
        if (way === "open") {
          await named(page, "change-job").first().click();
        } else {
          await page.keyboard.press("Escape");
        }
        const found = await looking;
        hadFocus &&= found.hadFocus;
        gaps[way].push(...found.gaps);
        if (way === "open") {
          seen.add(await behind());
        }
      }
    }
    const wanted = blur === 0 ? "none" : `blur(${blur}px)`;
    if (seen.size !== 1 || !seen.has(wanted)) {
      wrong.push(`${theme}, blur ${blur}: the browser says ${[...seen].join(", ")}, not ${wanted}`);
    }
    for (const way of ["open", "close"]) {
      const all = gaps[way];
      rows.push({
        theme,
        blur,
        way,
        real: [...seen].join(", "),
        count: all.length,
        median: median(all),
        worst: Math.max(...all),
        late: all.filter((gap) => gap > refresh * 2).length,
      });
    }
  }
}
const { ratio, width, height } = await page.evaluate(() => ({
  ratio: devicePixelRatio,
  width: innerWidth,
  height: innerHeight,
}));
await browser.close();
const seconds = Math.round((Date.now() - began.getTime()) / 1000);

const ms = (value) => value.toFixed(1);
const at = (rate) => Math.round(1000 / rate);
const lines = [
  "# The blur behind a sheet, measured",
  "",
  `Written by \`scripts/measure-blur.mjs\` on ${began.toLocaleDateString("en-GB")} at ${began.toLocaleTimeString("en-GB").slice(0, 5)}, in ${seconds} s. A visible Edge window of ${width} × ${height} at a scaling of ${Math.round(ratio * 100)} %, the user's own file at 800×600, look 2, motion 2. The job sheet of a bot's page was opened and closed ${TIMES} times with each setting, and every frame of the ${LOOKED_AT} ms from each press was timed.`,
  "",
  `- **The screen's refresh rate:** ${at(refresh)} Hz (a frame every ${ms(refresh)} ms), from a second in which nothing happened.`,
  `- **The focus:** ${hadFocus ? "the page had it, and was visible, all the time." : "**the page lost it, or was covered, at some point: run it again before you trust the numbers.**"}`,
  `- **On and off:** ${wrong.length === 0 ? "the browser's own computed style said `blur(5px)` every time it was on and `none` every time it was off." : `**not as asked: ${wrong.join("; ")}.**`}`,
  "",
  "| Theme | Blur | What | Frames | Median | Worst | Longer than two refreshes |",
  "|---|---|---|---|---|---|---|",
  ...rows.map(
    (one) =>
      `| ${one.theme} | ${one.blur === 0 ? "off" : one.blur} | the sheet ${one.way === "open" ? "opens" : "closes"} | ${one.count} | ${ms(one.median)} ms | ${ms(one.worst)} ms | ${one.late} (${((one.late / one.count) * 100).toFixed(1)} %) |`,
  ),
  "",
];
writeFileSync(join(OUT, "blur.md"), `${lines.join("\n")}\n`);
process.stdout.write(`${lines.join("\n")}\n`);
process.exit(wrong.length > 0 ? 1 : 0);
