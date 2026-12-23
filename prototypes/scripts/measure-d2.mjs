// Measures the D2 prototype in the installed Edge and writes what it found to
// target/shots/d2/measured.md: how long each motion really takes beside its designed time, whether one
// that's turned around keeps its place and its speed, whether anything can't be clicked meanwhile, how
// many frames are dropped, how often the page is laid out, the contrast of every text and every focus
// ring, and, in the user's own file, whether each texture is drawn in whole pixels.
//
// Run `pnpm single` first (and `pnpm mine` for the last part), then: `node scripts/measure-d2.mjs [part …]`,
// with none of the parts for all: times turns clicks frames contrast textures reduced.
import { existsSync, mkdirSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import process from "node:process";
import { fileURLToPath, pathToFileURL } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const { chromium } = createRequire(join(here, "../../apps/desktop/package.json"))(
  "@playwright/test",
);
const FILE = join(here, "../target/afkfleet-prototype.html");
const MINE = join(here, "../target/afkfleet-prototype-mine.html");
const OUT = join(here, "../target/shots/d2");
mkdirSync(OUT, { recursive: true });

const STYLES = { 1: "Travel", 2: "Settle", 3: "Dissolve" };
const LOOKS = { 1: "Graphite", 2: "Soft depth", 3: "Quiet" };
const TEMPO = { 1: 0.8, 2: 1, 3: 0.9 };
/** From src/shared/motion/styles.ts: go, room and fade. */
const DESIGNED = {
  1: { go: 330, room: 290, fade: 170 },
  2: { go: 310, room: 300, fade: 150 },
  3: { go: 240, room: 220, fade: 240 },
};

const browser = await chromium.launch({ channel: "msedge" });
const said = [];
const say = (line = "") => {
  said.push(line);
  process.stdout.write(`${line}\n`);
};
const table = (head, rows) => {
  say(`| ${head.join(" | ")} |`);
  say(`|${head.map(() => "---").join("|")}|`);
  for (const row of rows) {
    say(`| ${row.join(" | ")} |`);
  }
  say();
};

/** A page of the prototype with `choices` in its address. */
async function open(choices, { file = FILE, scaled = null, reduced = false } = {}) {
  const page =
    scaled === null
      ? await browser.newPage({
          viewport: { width: 1420, height: 900 },
          reducedMotion: reduced ? "reduce" : "no-preference",
        })
      : await scaled.newPage({ viewport: null });
  page.on("pageerror", (error) => say(`**An error on the page:** ${error}`));
  await page.goto(`${pathToFileURL(file).href}#${new URLSearchParams(choices)}`);
  await page.waitForTimeout(400);
  await page.evaluate(() => {
    window.rests = [];
    document.addEventListener("motion-rest", ({ detail }) => window.rests.push(detail));
  });
  return page;
}
const app = (page) => page.locator('[data-slot="app-window"]');
const named = (page, name) => app(page).locator(`[data-name="${name}"]`).filter({ visible: true });

const BOT = { topic: "d1", o: "e", who: "user", w: 1100, t: "light" };
async function openBot(choices, options) {
  const page = await open({ ...BOT, ...choices }, options);
  await app(page)
    .getByRole("button", { name: /^BerryBot/ })
    .first()
    .click();
  await page.waitForTimeout(500);
  return page;
}

/** The moments: what sets each off on `page`, the bot's page in option E. */
const press = (selector) => (page) =>
  page.evaluate((one) => {
    const found = [...document.querySelectorAll(`[data-slot="app-window"] ${one}`)].find(
      (el) => el.getBoundingClientRect().width > 0 && el.closest("[inert]") === null,
    );
    found.click();
  }, selector);
const play = (name) => (page) =>
  page.evaluate((label) => {
    const rows = [...document.querySelectorAll('[data-name="tuning-panel"] li')];
    const row = rows.find((one) => one.querySelector(".font-semibold")?.textContent === label);
    [...row.querySelectorAll("button")].at(-1).click();
  }, name);

const parts = {
  times,
  turns,
  clicks,
  frames,
  reduced,
  contrast,
  textures,
};
const asked = process.argv.slice(2);
for (const [name, measure] of Object.entries(parts)) {
  if (asked.length === 0 || asked.includes(name)) {
    await measure();
  }
}
await browser.close();
writeFileSync(
  join(OUT, asked.length === 0 ? "measured.md" : `measured-${asked.join("-")}.md`),
  `# Measured on the D2 prototype\n\nBy \`scripts/measure-d2.mjs\`, ${browserName()}.\n\n${said.join("\n")}\n`,
);

function browserName() {
  return `in the installed Edge without a window (headless), on the page's own clock`;
}

/** How long each moment takes, from the click until the last of it is at rest. */
async function times() {
  say("## How long each motion takes");
  say();
  say(
    "From the click to the moment the last part is at rest, in milliseconds, in the motion lab at 1×. Designed is the longest of the moment's parts with the waits before it.",
  );
  say();
  const moments = ["sheet", "pickup", "move", "hearts", "pay", "list"];
  for (const look of [1, 2, 3]) {
    const page = await open({ ...BOT, look, m: 1, lab: "open" });
    const rows = [];
    for (const moment of moments) {
      const row = [moment];
      for (const style of [1, 2, 3]) {
        const cell = page.locator(`[data-name="lab-${moment}-${style}"]`);
        await cell.scrollIntoViewIfNeeded();
        const button = page.locator(`[data-name="lab-${moment}-${style}-play"]`);
        const measured = async () => {
          const took = await button.evaluate(
            (el) =>
              new Promise((done) => {
                window.rests = [];
                const begin = performance.now();
                el.click();
                let last = 0;
                document.addEventListener("motion-rest", ({ detail }) => {
                  const at = detail.since + detail.took;
                  if (at - begin < 480) {
                    last = Math.max(last, at - begin);
                  }
                });
                setTimeout(() => done(last), 700);
              }),
          );
          return Math.round(took);
        };
        const there = await measured();
        if (moment === "pay") {
          await page.waitForTimeout(3000);
          row.push(`${there}`);
        } else {
          const back = await measured();
          row.push(`${there} / ${back}`);
          await page.waitForTimeout(100);
        }
      }
      rows.push(row);
    }
    say(`Look ${look}, ${LOOKS[look]} (tempo ×${TEMPO[look]}); there / back:`);
    say();
    table(["Moment", ...Object.values(STYLES)], rows);
    await page.close();
  }
  // In the app itself.
  const inApp = [
    ["A sheet opens", press('[data-name="change-job"]')],
    ["and closes", press('[role="dialog"] button[aria-label="Close"]')],
    ["The column folds", press('[data-name="column-fold"]')],
    ["and opens", press('[data-name="column-fold"]')],
    ["A quick action begins", press('[data-name="quick-action"]')],
  ];
  for (const look of [1, 2, 3]) {
    const rows = inApp.map(([name]) => [name]);
    for (const style of [1, 2, 3]) {
      const page = await openBot({ look, m: style });
      for (const [nth, [, act]] of inApp.entries()) {
        await page.evaluate(() => {
          window.rests = [];
          window.begun = performance.now();
        });
        await act(page);
        await page.waitForTimeout(650);
        const took = await page.evaluate(() =>
          Math.max(
            0,
            ...window.rests
              .map((one) => one.since + one.took - window.begun)
              .filter((at) => at < 620),
          ),
        );
        rows[nth].push(String(Math.round(took)));
      }
      await page.close();
    }
    const { [look]: tempo } = TEMPO;
    rows.push([
      "*designed: goes / makes room / fades*",
      ...[1, 2, 3].map((style) =>
        Object.values(DESIGNED[style])
          .map((ms) => Math.round(ms * tempo))
          .join(" / "),
      ),
    ]);
    say(`In the app, look ${look}, ${LOOKS[look]}:`);
    say();
    table(["Motion", ...Object.values(STYLES)], rows);
  }
}

/** Turns each around in the middle and compares its place and its speed before and after the click. */
async function turns() {
  say("## Turned around in the middle");
  say();
  say(
    "Each one is set off, and set off back after about 90 ms. Compared are its place at the click and right after it, and its speed right before and right after, by the engine's own numbers read at each frame: a jump would show as a step in the place, a restart as a speed of nothing.",
  );
  say();
  const cases = [
    ["Sheet", '[data-name="change-job"]', '[role="dialog"] button[aria-label="Close"]', "sheet"],
    ["Fold", '[data-name="column-fold"]', '[data-name="column-fold"]', "fold"],
  ];
  const rows = [];
  for (const style of [1, 2, 3]) {
    for (const [name, there, back, what] of cases) {
      const page = await openBot({ look: 2, m: style });
      const track = await page.evaluate(
        async ({ there, back, what }) => {
          const find = (one) =>
            [...document.querySelectorAll(`[data-slot="app-window"] ${one}`)].find(
              (el) => el.getBoundingClientRect().width > 0 && el.closest("[inert]") === null,
            );
          const column = document.querySelector('[data-name="column"]');
          const read = () => {
            if (what === "fold") {
              return Number(column.style.getPropertyValue("--fold"));
            }
            const sheet = document.querySelector(
              '[data-slot="app-window"] [role="dialog"][aria-modal]',
            );
            if (sheet === null) {
              return null;
            }
            // What the style moves most: the place and size, or the opacity.
            const box = sheet.getBoundingClientRect();
            return box.width * Number(getComputedStyle(sheet).opacity);
          };
          const seen = [];
          const begin = performance.now();
          find(there).click();
          let turned = null;
          await new Promise((done) => {
            const step = () => {
              const now = performance.now();
              if (turned === null && now - begin > 90) {
                seen.push([now - begin, read()]);
                find(back).click();
                turned = performance.now() - begin;
                // Ghosts are put back in a microtask.
                queueMicrotask(() => queueMicrotask(() => seen.push([turned, read()])));
              } else {
                seen.push([now - begin, read()]);
              }
              if (now - begin < 700) {
                requestAnimationFrame(step);
              } else {
                done();
              }
            };
            requestAnimationFrame(step);
          });
          return { seen, turned };
        },
        { there, back, what },
      );
      const { seen, turned } = track;
      const at = seen.findIndex(([when]) => when === turned);
      const [before, after] = [seen[at - 1], seen[at]];
      const slope = (from, to) => (to[1] - from[1]) / (to[0] - from[0]);
      const speeds = [slope(seen[at - 2], before), slope(after, seen[at + 1])];
      const range = Math.max(...seen.map(([, value]) => value ?? 0)) || 1;
      const furthest = seen.slice(at).findIndex(([, value], nth, all) => {
        const next = all[nth + 1]?.[1];
        return next != null && value !== null && Math.sign(next - value) === Math.sign(-speeds[0]);
      });
      rows.push([
        STYLES[style],
        name,
        `${Math.round(turned)} ms`,
        `${((Math.abs(after[1] - before[1]) / range) * 100).toFixed(2)} %`,
        speeds.map((one) => ((one / range) * 100).toFixed(2)).join(" → "),
        furthest < 0 ? "–" : `${Math.round(seen[at + furthest][0] - turned)} ms later`,
      ]);
      await page.close();
    }
  }
  table(
    [
      "Style",
      "What",
      "Turned after",
      "Jump at the click",
      "Speed before → after, % of the way per ms",
      "It goes back from",
    ],
    rows,
  );
  // The lab's cells: the same by the place of what moves.
  const cells = [];
  for (const moment of ["pickup", "move", "list"]) {
    for (const style of [1, 2, 3]) {
      const page = await open({ ...BOT, look: 2, m: 1, lab: "open" });
      const name = `lab-${moment}-${style}`;
      await page.locator(`[data-name="${name}"]`).scrollIntoViewIfNeeded();
      const jump = await page.evaluate(
        async ({ name, moment }) => {
          const stage = document.querySelector(`[data-name="${name}"]`);
          const button = document.querySelector(`[data-name="${name}-play"]`);
          const what = moment === "list" ? "li" : "[data-stack]";
          const words = moment === "list" ? "Auction" : "3";
          const read = () => {
            const all = [...stage.querySelectorAll(what)].filter((one) =>
              moment === "list" ? one.textContent.includes(words) : one.textContent === words,
            );
            // The clearest one, where one fades out as the other fades in.
            const [one] = all.sort(
              (a, b) => Number(getComputedStyle(b).opacity) - Number(getComputedStyle(a).opacity),
            );
            if (one === undefined) {
              return null;
            }
            const box = one.getBoundingClientRect();
            return [box.left, box.top, Number(getComputedStyle(one).opacity)];
          };
          const frame = () => new Promise(requestAnimationFrame);
          button.click();
          const begin = performance.now();
          while (performance.now() - begin < 90) {
            await frame();
          }
          const before = read();
          button.click();
          await Promise.resolve();
          await new Promise((done) => queueMicrotask(done));
          const after = read();
          return { before, after };
        },
        { name, moment },
      );
      const [a, b] = [jump.before, jump.after];
      cells.push([
        STYLES[style],
        moment,
        a === null || b === null
          ? "not there"
          : `${Math.hypot(a[0] - b[0], a[1] - b[1]).toFixed(1)} px, opacity ${a[2]} → ${b[2]}`,
      ]);
      await page.close();
    }
  }
  say("And in the lab, how far what moves jumps at the second click:");
  say();
  table(["Style", "Moment", "Jump"], cells);
}

/** Whether a press of the mouse in the middle of a motion does what it says. */
async function clicks() {
  say("## Presses in the middle of a motion");
  say();
  say(
    "Real presses of the mouse at look 2. The sheet's × is pressed where it's seen at that moment, and where it will be once the sheet is there.",
  );
  say();
  const rows = [];
  for (const style of [1, 2, 3]) {
    const page = await openBot({ look: 2, m: style });
    const centre = async (locator) => {
      const box = await locator.boundingBox();
      return [box.x + box.width / 2, box.y + box.height / 2];
    };
    const live = () => page.locator('[role="dialog"]:not([inert] *)').count();
    const change = await centre(named(page, "change-job").first());
    await page.mouse.click(...change);
    await page.waitForTimeout(500);
    const cross = page.locator('[role="dialog"]:not([inert] *) button[aria-label="Close"]');
    const there = await centre(cross);
    await page.mouse.click(...there);
    await page.waitForTimeout(500);
    const tries = { seen: [], there: [] };
    for (const where of ["seen", "there"]) {
      for (const wait of [40, 80, 120, 160, 200]) {
        await page.mouse.click(...change);
        await page.waitForTimeout(wait);
        await page.mouse.click(...(where === "seen" ? await centre(cross) : there));
        await page.waitForTimeout(30);
        const isClosed = (await live()) === 0;
        tries[where].push(isClosed ? "closes" : "**not**");
        await page.waitForTimeout(500);
        if (!isClosed) {
          await page.keyboard.press("Escape");
          await page.waitForTimeout(500);
        }
      }
    }
    // While it closes, the page below takes the next press at once.
    await page.mouse.click(...change);
    await page.waitForTimeout(500);
    const fold = await centre(named(page, "column-fold").first());
    await page.mouse.click(...there);
    await page.waitForTimeout(30);
    await page.mouse.click(...fold);
    await page.waitForTimeout(50);
    const folding = await page
      .locator('[data-name="column"]')
      .evaluate((el) => Number(el.style.getPropertyValue("--fold")) < 1);
    // While the column folds, a bot in it.
    await page.mouse.click(...(await centre(named(page, "bot-row").nth(0))));
    await page.waitForTimeout(40);
    const opened = await named(page, "bot-header").first().innerText();
    rows.push([
      STYLES[style],
      tries.seen.join(", "),
      tries.there.join(", "),
      folding ? "folds" : "**nothing**",
      opened.includes("BerryBot") ? "**nothing**" : "opens it",
    ]);
    await page.close();
  }
  table(
    [
      "Style",
      "×, 40, 80, 120, 160 and 200 ms into the opening, where it's seen",
      "The same where it will be",
      "The column's button, 30 ms into the closing",
      "A bot in the column, 50 ms into the fold",
    ],
    rows,
  );
}

/** Frames and layouts during the motions, from the browser's own trace. */
async function frames() {
  say("## Frames and layouts");
  say();
  say(
    "From the browser's trace, 450 ms from the click, at 1×. *Late* is a gap between two frames of the page of more than one and a half of its usual ones; *dropped* is what the compositor itself counts.",
  );
  say();
  const cases = [
    ["The sheet opens, blur on", press('[data-name="change-job"]'), ""],
    [
      "The sheet closes, blur on",
      press('[role="dialog"] button[aria-label="Close"]'),
      "",
      press('[data-name="change-job"]'),
    ],
    ["The sheet opens, blur off", press('[data-name="change-job"]'), "sheet:0;overlay:0"],
    [
      "The sheet closes, blur off",
      press('[role="dialog"] button[aria-label="Close"]'),
      "sheet:0;overlay:0",
      press('[data-name="change-job"]'),
    ],
    ["The column folds", press('[data-name="column-fold"]'), ""],
    ["A quick action begins", press('[data-name="quick-action"]'), ""],
    ["Four stacks are sold", play("Items leave"), "", null, true],
    ["A hit: seven hearts and five of hunger", play("Hearts and hunger"), "", null, true],
  ];
  const rows = [];
  for (const [name, act, tune, first, panel] of cases) {
    const row = [name];
    for (const style of [1, 2, 3]) {
      const page = await openBot({ look: 2, m: style, ...(tune === "" ? {} : { tune }) });
      if (panel) {
        await page.getByRole("button", { name: "Tuning", exact: true }).click();
        await named(page, "inventory").first().scrollIntoViewIfNeeded();
        await page.waitForTimeout(300);
      }
      if (first) {
        await first(page);
        await page.waitForTimeout(600);
      }
      await browser.startTracing(page, {
        categories: ["devtools.timeline", "disabled-by-default-devtools.timeline.frame"],
      });
      await page.waitForTimeout(100);
      await page.evaluate(() => {
        window.gaps = [];
        let last = performance.now();
        const begin = last;
        const step = (now) => {
          window.gaps.push(now - last);
          last = now;
          if (now - begin < 450) {
            requestAnimationFrame(step);
          }
        };
        requestAnimationFrame(step);
        performance.mark("begin");
      });
      await act(page);
      await page.waitForTimeout(600);
      const trace = JSON.parse((await browser.stopTracing()).toString());
      const events = trace.traceEvents;
      const layouts = events.filter((one) => one.name === "Layout").length;
      const dropped = events.filter((one) => one.name === "DroppedFrame").length;
      const drawn = events.filter((one) => one.name === "DrawFrame").length;
      const gaps = (await page.evaluate(() => window.gaps)).slice(1);
      const usual = [...gaps].sort((a, b) => a - b)[Math.floor(gaps.length / 2)];
      const late = gaps.filter((gap) => gap > usual * 1.5);
      row.push(
        `${late.length} late of ${gaps.length}${late.length > 0 ? ` (longest ${Math.round(Math.max(...late))} ms)` : ""}, ${dropped} dropped of ${drawn + dropped}, ${layouts} layouts`,
      );
      await page.close();
    }
    rows.push(row);
  }
  table(["Motion", ...Object.values(STYLES)], rows);
}

/** With less motion asked for by the PC, nothing travels and everything still ends where it should. */
async function reduced() {
  say("## Less motion");
  say();
  say(
    "With the PC's own setting: whether anything was given a transform while the moment went on, and that it's seen at all (an opacity on its way).",
  );
  say();
  const rows = [];
  const page = await open({ ...BOT, look: 2, m: 1, lab: "open" }, { reduced: true });
  for (const moment of ["sheet", "pickup", "move", "hearts", "pay", "list"]) {
    const row = [moment];
    for (const style of [1, 2, 3]) {
      const name = `lab-${moment}-${style}`;
      await page.locator(`[data-name="${name}"]`).scrollIntoViewIfNeeded();
      const seen = await page.evaluate(async (name) => {
        const stage = document.querySelector(`[data-name="${name}"]`);
        const [moved, faded] = [new Set(), new Set()];
        document.querySelector(`[data-name="${name}-play"]`).click();
        const begin = performance.now();
        while (performance.now() - begin < 400) {
          await new Promise(requestAnimationFrame);
          for (const one of stage.querySelectorAll("*")) {
            const { transform, opacity } = one.style ?? {};
            if (transform && !/^translate\(0px, 0px\)$/.test(transform)) {
              moved.add(one);
            }
            if (opacity && Number(opacity) > 0.02 && Number(opacity) < 0.98) {
              faded.add(one);
            }
          }
        }
        return [moved.size, faded.size];
      }, name);
      row.push(`${seen[0] === 0 ? "nothing travels" : `**${seen[0]} travel**`}, ${seen[1]} fade`);
    }
    rows.push(row);
  }
  await page.close();
  table(["Moment", ...Object.values(STYLES)], rows);
}

/** Every text and every focus ring on every screen, in each look and theme, against what's behind it. */
async function contrast() {
  say("## Contrast");
  say();
  say(
    "Every visible text on the overview, a bot's page, a sheet, a menu, a note, the first run, the admin's audit log and agents, and D3's three options, with the colours the browser computed, laid over each other. AA asks for 4.5, for large text (24 px, or 19 px bold) for 3; a focus ring and a control's line for 3. Faded and disabled controls don't count and are listed apart.",
  );
  say();
  const walks = [
    ["overview", { topic: "d1", o: "e" }, []],
    ["bot page", { topic: "d1", o: "e" }, [/^BerryBot/]],
    ["job sheet", { topic: "d1", o: "e" }, [/^BerryBot/, /^Change job/]],
    ["menu", { topic: "d1", o: "e" }, [/^kim/]],
    ["first run", { topic: "d1", o: "e", who: "new" }, []],
    ["audit log", { topic: "d1", o: "e", who: "admin" }, [/^Audit log/]],
    ["agents", { topic: "d1", o: "e", who: "admin" }, [/^Agents/]],
    ["D3 A", { topic: "d3", o: "a" }, [/^BerryBot/]],
    ["D3 B", { topic: "d3", o: "b" }, [/^BerryBot/]],
    ["D3 C", { topic: "d3", o: "c" }, [/^BerryBot/]],
    ["D3 C, items", { topic: "d3", o: "c" }, [/^BerryBot/, /sweet berries/]],
  ];
  const rows = [];
  const bad = [];
  for (const look of [1, 2, 3]) {
    for (const theme of ["light", "dark"]) {
      let texts = 0;
      let least = { ratio: 99, text: "" };
      let rings = 99;
      let words = 99;
      for (const [name, choices, steps] of walks) {
        const page = await open({ who: "user", w: 1100, m: 3, ...choices, look, t: theme });
        for (const step of steps) {
          await app(page)
            .getByRole("button", { name: step })
            .filter({ visible: true })
            .first()
            .click();
          await page.waitForTimeout(450);
        }
        const found = await page.evaluate(measureContrast);
        texts += found.texts;
        rings = Math.min(rings, found.ring);
        words = Math.min(words, found.state);
        if (found.least.ratio < least.ratio) {
          least = { ...found.least, text: `“${found.least.text}”, ${name}` };
        }
        for (const one of found.bad) {
          bad.push([`${look} ${theme}`, name, one]);
        }
        await page.close();
      }
      rows.push([
        `${look} · ${LOOKS[look]}`,
        theme,
        texts,
        `${least.ratio.toFixed(2)} (${least.text})`,
        words.toFixed(2),
        rings.toFixed(2),
      ]);
    }
  }
  table(
    [
      "Look",
      "Theme",
      "Texts",
      "Least of the texts",
      "Least of the states' words",
      "Least of the focus ring",
    ],
    rows,
  );
  if (bad.length === 0) {
    say("None below its AA limit.");
  } else {
    say(`**${bad.length} below AA:**`);
    say();
    table(["Look", "Screen", "What"], bad.slice(0, 40));
  }
  say();
}

/** Runs in the page. */
function measureContrast() {
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = 1;
  const pen = canvas.getContext("2d", { willReadFrequently: true });
  const parse = (colour) => {
    pen.clearRect(0, 0, 1, 1);
    pen.fillStyle = colour;
    pen.fillRect(0, 0, 1, 1);
    const [r, g, b, a] = pen.getImageData(0, 0, 1, 1).data;
    return [r, g, b, a / 255];
  };
  const over = (top, below) =>
    [0, 1, 2].map((i) => top[i] * top[3] + below[i] * (1 - top[3])).concat(1);
  const light = ([r, g, b]) => {
    const [x, y, z] = [r, g, b].map((v) => {
      const c = v / 255;
      return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
    });
    return 0.2126 * x + 0.7152 * y + 0.0722 * z;
  };
  const ratio = (one, other) => {
    const [a, b] = [light(one), light(other)].sort((x, y) => y - x);
    return (a + 0.05) / (b + 0.05);
  };
  const app = document.querySelector('[data-slot="app-window"]');
  /** What's painted behind `element`, itself included. */
  const ground = (element) => {
    const layers = [];
    for (let one = element; one !== null; one = one.parentElement) {
      const colour = parse(getComputedStyle(one).backgroundColor);
      if (colour[3] > 0) {
        layers.push(colour);
        if (colour[3] === 1) {
          break;
        }
      }
    }
    return layers.reverse().reduce((below, top) => over(top, below), [255, 255, 255, 1]);
  };
  const dialog = [...app.querySelectorAll('[role="dialog"][aria-modal]')].at(-1);
  const out = { texts: 0, least: { ratio: 99, text: "" }, ring: 99, state: 99, bad: [] };
  const walker = document.createTreeWalker(dialog ?? app, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node !== null; node = walker.nextNode()) {
    const text = node.textContent.trim();
    const element = node.parentElement;
    if (text === "" || element.closest("[inert], .sr-only, [hidden], svg, option") !== null) {
      continue;
    }
    const box = element.getBoundingClientRect();
    const style = getComputedStyle(element);
    if (box.width < 2 || box.height < 2 || style.visibility === "hidden") {
      continue;
    }
    let seen = 1;
    let isOff = false;
    for (let one = element; one !== null; one = one.parentElement) {
      seen *= Number(getComputedStyle(one).opacity);
      isOff ||= one.matches(":disabled, [aria-disabled=true]");
    }
    if (isOff || seen < 0.99) {
      continue;
    }
    const behind = ground(element);
    const value = ratio(over(parse(style.color), behind), behind);
    const size = Number.parseFloat(style.fontSize);
    const needs = size >= 24 || (size >= 18.66 && Number(style.fontWeight) >= 700) ? 3 : 4.5;
    out.texts += 1;
    if (element.closest('[data-name="state"]') !== null) {
      out.state = Math.min(out.state, value);
    }
    if (value < out.least.ratio && needs === 4.5) {
      out.least = { ratio: value, text: text.slice(0, 40) };
    }
    if (value < needs) {
      out.bad.push(`${value.toFixed(2)} “${text.slice(0, 40)}”`);
    }
  }
  const ring = parse(getComputedStyle(app).getPropertyValue("--ring"));
  for (const one of (dialog ?? app).querySelectorAll("button, input, select, a")) {
    if (one.closest("[inert]") === null && one.getBoundingClientRect().width > 0) {
      const behind = ground(one.parentElement);
      out.ring = Math.min(out.ring, ratio(over(ring, behind), behind));
    }
  }
  return out;
}

/** In the user's own file: each texture as it's on the screen beside the same one enlarged by the sum. */
async function textures() {
  say("## The textures' pixels");
  say();
  if (!existsSync(MINE)) {
    say("Not measured: `pnpm mine` hasn't been run.");
    return;
  }
  say(
    "In the user's own file. Each picture in sight is compared with its texture enlarged by a whole number, pixel by pixel, where nothing lies over it.",
  );
  say();
  const rows = [];
  for (const { w, look, ratio, room } of [
    { w: 800, look: 1, ratio: 1 },
    { w: 800, look: 2, ratio: 1 },
    { w: 1100, look: 2, ratio: 1 },
    { w: 1100, look: 2, ratio: 1, room: true },
    { w: 1100, look: 3, ratio: 1.25 },
    { w: 1100, look: 2, ratio: 1.5 },
    { w: 1100, look: 2, ratio: 2 },
  ]) {
    // A screen that's really scaled, as Windows does it. The page's own emulation of one sets pictures on
    // whole pixels of the page, not of the screen.
    const scaled = await chromium.launch({
      channel: "msedge",
      args: [`--force-device-scale-factor=${ratio}`, "--window-size=1500,1000"],
    });
    const page = await openBot(
      { topic: "d3", o: "a", look, m: 1, w, ...(room ? { tune: "type:1.12;density:1.2" } : {}) },
      { file: MINE, scaled },
    );
    const inventory = named(page, "inventory").first();
    await inventory.scrollIntoViewIfNeeded();
    await page.waitForTimeout(500);
    const shot = (await page.screenshot()).toString("base64");
    const found = await page.evaluate(
      async ({ shot, ratio }) => {
        const picture = async (src) => {
          const image = new Image();
          image.src = src;
          await image.decode();
          const canvas = document.createElement("canvas");
          canvas.width = image.naturalWidth;
          canvas.height = image.naturalHeight;
          const pen = canvas.getContext("2d");
          pen.drawImage(image, 0, 0);
          return pen.getImageData(0, 0, canvas.width, canvas.height);
        };
        const screen = await picture(`data:image/png;base64,${shot}`);
        const result = { pictures: 0, pixels: 0, off: 0, scales: new Set() };
        for (const image of document.querySelectorAll('[data-name="inventory"] img')) {
          const box = image.getBoundingClientRect();
          const texture = await picture(image.src);
          const scale = (box.width * ratio) / texture.width;
          result.scales.add(Number(scale.toFixed(3)));
          const [left, top] = [Math.round(box.left * ratio), Math.round(box.top * ratio)];
          const size = Math.round(scale);
          const count = image.closest("[data-stack]")?.querySelector(".text-rimmed");
          const over = count?.getBoundingClientRect();
          if (box.top < 0 || box.bottom > innerHeight) {
            continue;
          }
          result.pictures += 1;
          // The browser sets a picture between two pixels on one of them: the nearest that fits is it.
          let best = null;
          for (let nth = 0; nth < 9; nth += 1) {
            const [dx, dy] = [(nth % 3) - 1, Math.floor(nth / 3) - 1];
            const one = compared(texture, left + dx, top + dy, size, over);
            if (best === null || one.off < best.off) {
              best = one;
            }
          }
          result.pixels += best.pixels;
          result.off += best.off;
        }
        return { ...result, scales: [...result.scales] };

        function compared(texture, left, top, size, over) {
          const result = { pixels: 0, off: 0 };
          for (let y = 0; y < texture.height; y += 1) {
            for (let x = 0; x < texture.width; x += 1) {
              const at = (y * texture.width + x) * 4;
              if (texture.data[at + 3] !== 255) {
                continue;
              }
              for (let i = 0; i < size * size; i += 1) {
                const [sx, sy] = [
                  left + x * size + (i % size),
                  top + y * size + Math.floor(i / size),
                ];
                if (over !== undefined && sx / ratio > over.left - 4 && sy / ratio > over.top - 3) {
                  continue;
                }
                const on = (sy * screen.width + sx) * 4;
                const differs = [0, 1, 2].some(
                  (c) => Math.abs(screen.data[on + c] - texture.data[at + c]) > 2,
                );
                result.pixels += 1;
                result.off += differs ? 1 : 0;
              }
            }
          }
          return result;
        }
      },
      { shot, ratio },
    );
    rows.push([
      `${w} px, look ${look}, ${ratio * 100} %${room ? ", larger type and room" : ""}`,
      found.scales.join(", "),
      found.pictures,
      found.pixels,
      found.off,
    ]);
    await scaled.close();
  }
  table(
    [
      "Window",
      "Screen pixels per texture pixel",
      "Pictures",
      "Pixels compared",
      "Other than the texture's",
    ],
    rows,
  );
}
