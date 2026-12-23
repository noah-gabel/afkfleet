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
/** When the sheet's × is pressed, in milliseconds after the press that opens it. */
const PRESSES = [40, 60, 80, 100, 120, 140, 160, 180, 200, 220, 260];
/** From src/shared/motion/styles.ts: until it's first at its end, and until a fade is over. */
const DESIGNED = {
  goes: 140,
  room: 120,
  fades: { 1: 170, 2: 150, 3: 240 },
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

/** In the page: its time stands still, and goes on, a frame at a time, when `stepBy` says so. */
function clockByHand() {
  let now = 1_000;
  let last = 0;
  const waiting = new Map();
  performance.now = () => now;
  window.requestAnimationFrame = (then) => {
    last += 1;
    waiting.set(last, then);
    return last;
  };
  window.cancelAnimationFrame = (id) => waiting.delete(id);
  window.stepBy = (ms) => {
    now += ms;
    const all = [...waiting.values()];
    waiting.clear();
    for (const then of all) {
      then(now);
    }
  };
}

/** A page of the prototype with `choices` in its address. */
async function open(choices, { file = FILE, scaled = null, reduced = false, byHand = false } = {}) {
  const page =
    scaled === null
      ? await browser.newPage({
          viewport: { width: 1420, height: 900 },
          reducedMotion: reduced ? "reduce" : "no-preference",
        })
      : await scaled.newPage({ viewport: null });
  if (byHand) {
    await page.addInitScript(clockByHand);
  }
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
    const rows = [...document.querySelectorAll('[data-slot="tuning-panel"] li')];
    const row = rows.find((one) => one.querySelector(".font-semibold")?.textContent === label);
    [...row.querySelectorAll("button")].at(-1).click();
  }, name);

/** The screens every look is measured on: a name, what to open, and the buttons to press. */
const WALKS = [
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

async function walkTo(page, steps) {
  for (const step of steps) {
    await app(page)
      .getByRole("button", { name: step })
      .filter({ visible: true })
      .first()
      .click({ timeout: 30_000 });
    await page.waitForTimeout(450);
  }
}

/** Waits until nothing fades or moves any more: a colour read half way through a fade isn't the design's. */
async function settled(page) {
  await page.waitForFunction(
    () =>
      document
        .getAnimations()
        .every(
          (one) => one.playState !== "running" || one.effect?.getTiming().iterations === Infinity,
        ) &&
      document.querySelector(
        '[data-slot="app-window"] [style*="will-change: transform, opacity"]',
      ) === null,
    null,
    { timeout: 30_000, polling: 100 },
  );
}

const parts = {
  times,
  turns,
  clicks,
  frames,
  reduced,
  contrast,
  controls,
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

/** How long each moment takes, from the click until it's there, and until the last of it is at rest. */
async function times() {
  say("## How long each motion takes");
  say();
  say(
    `In milliseconds from the click, at 1×, with the user's spring (bounce 0.35, stiffness 0.5): *there*, from when on nothing is more than a pixel or 3 % of its opacity from its end, and *at rest*, when the engine stops. Designed: what goes somewhere is first at its end after ${DESIGNED.goes} ms, what makes room after ${DESIGNED.room} ms; a long way swings less and takes up to half as long again; fades take ${Object.values(DESIGNED.fades).join(" / ")} ms (Travel / Settle / Dissolve). Waits come before that: up to 130 ms between the hearts, 50 ms for a new line.`,
  );
  say();
  const watch = `(scope, act, within) =>
    new Promise((done) => {
      let rest = 0;
      const courses = new Map();
      const begin = performance.now();
      const onRest = ({ detail }) => {
        const at = detail.since + detail.took - begin;
        if (detail.name !== "number" || at < within) rest = Math.max(rest, at);
      };
      document.addEventListener("motion-rest", onRest);
      act();
      const step = () => {
        const now = performance.now() - begin;
        for (const one of scope.querySelectorAll("[style]")) {
          const { transform, opacity } = one.style;
          const [, x = 0, y = 0] = /translate\\(([-\\d.]+)px, ([-\\d.]+)px/.exec(transform) ?? [];
          const [, wide = 1, high = 1] = /scale\\(([-\\d.]+), ([-\\d.]+)/.exec(transform) ?? [];
          const course = courses.get(one) ?? [];
          courses.set(one, course);
          course.push([
            now,
            Number(x),
            Number(y),
            wide * one.offsetWidth,
            high * one.offsetHeight,
            (opacity === "" ? 1 : Number(opacity)) * 33,
          ]);
        }
        if (now < within) requestAnimationFrame(step);
        else {
          document.removeEventListener("motion-rest", onRest);
          let there = 0;
          for (const [one, course] of courses) {
            // What's gone by now faded to nothing.
            const last = course.at(-1);
            const end = one.isConnected || last[5] > 6 ? last : [0, null, null, null, null, 0];
            for (const at of course) {
              if (at.some((value, i) => i > 0 && end[i] !== null && Math.abs(value - end[i]) > 1)) {
                there = Math.max(there, at[0]);
              }
            }
          }
          done([Math.round(there), Math.round(rest)]);
        }
      };
      requestAnimationFrame(step);
    })`;
  const page = await open({ ...BOT, look: 2, m: 1, lab: "open" });
  const rows = [];
  for (const moment of ["sheet", "pickup", "move", "hearts", "pay", "list"]) {
    const row = [moment];
    for (const style of [1, 2, 3]) {
      const name = `lab-${moment}-${style}`;
      await page.locator(`[data-name="${name}"]`).scrollIntoViewIfNeeded();
      const measured = () =>
        page.evaluate(
          `(${watch})(document.querySelector('[data-name="${name}"]'), () => document.querySelector('[data-name="${name}-play"]').click(), 640)`,
        );
      const there = await measured();
      if (moment === "pay") {
        await page.waitForTimeout(3_000);
        row.push(there.join(" / "));
      } else {
        await page.waitForTimeout(60);
        const back = await measured();
        row.push(`${there.join(" / ")}, back ${back.join(" / ")}`);
        await page.waitForTimeout(100);
      }
    }
    rows.push(row);
  }
  await page.close();
  say("In the motion lab, there / at rest:");
  say();
  table(["Moment", ...Object.values(STYLES)], rows);
  // In the app itself, in each look: the times are the same, whatever the look.
  const inApp = [
    ["A sheet opens", press('[data-name="change-job"]')],
    ["and closes", press('[role="dialog"] button[aria-label="Close"]')],
    ["The column folds", press('[data-name="column-fold"]')],
    ["and opens", press('[data-name="column-fold"]')],
    ["A quick action begins", press('[data-name="quick-action"]')],
  ];
  for (const look of [1, 2, 3]) {
    const found = inApp.map(([name]) => [name]);
    for (const style of [1, 2, 3]) {
      const app = await openBot({ look, m: style });
      for (const [nth, [, act]] of inApp.entries()) {
        await app.evaluate(() => {
          window.rests = [];
          window.begun = performance.now();
        });
        await act(app);
        await app.waitForTimeout(700);
        // The world goes on meanwhile: a number that ticks isn't part of it, nor what begins later, nor,
        // but for a quick action, words that take each other's place.
        const others = nth === inApp.length - 1 ? ["number"] : ["number", "span"];
        const took = await app.evaluate(
          (names) =>
            Math.max(
              0,
              ...window.rests
                .filter(
                  (one) =>
                    !names.includes(one.name) &&
                    one.since > window.begun - 1 &&
                    one.since < window.begun + 120,
                )
                .map((one) => one.since + one.took - window.begun),
            ),
          others,
        );
        found[nth].push(String(Math.round(took)));
      }
      await app.close();
    }
    say(`In the app, look ${look}, ${LOOKS[look]}, until at rest:`);
    say();
    table(["Motion", ...Object.values(STYLES)], found);
  }
}

/** Turns each around in the middle and compares its place and its speed before and after the click. */
async function turns() {
  say("## Turned around in the middle");
  say();
  say(
    "With the page's time stepped by hand, a millisecond at a time, so nothing else happens between two readings. Each is set off, and set off back after 90 ms. *Jump*: how far it's put at the second click itself. *Speed*: how far it goes in the millisecond before that click and in the one after it.",
  );
  say();
  const panel = '[data-slot="app-window"] [role="dialog"]';
  const cases = [
    [
      "Sheet, in the app",
      "app",
      '[data-name="change-job"]',
      '[role="dialog"] button[aria-label="Close"]',
      panel,
    ],
    [
      "The column's fold",
      "app",
      '[data-name="column-fold"]',
      '[data-name="column-fold"]',
      "--fold",
    ],
    ["Sheet", "sheet", "", "", '[role="dialog"]'],
    ["Item arrives", "pickup", "", "", '[data-stack="Diamond"]'],
    ["Item moves", "move", "", "", '[data-stack="Diamond"]'],
    ["Pay out now, its words", "pay", "", "", '[data-name="quick-action"] span span'],
    ["A line comes", "list", "", "", "li"],
  ];
  const rows = [];
  for (const [title, where, there, back, what] of cases) {
    const row = [title];
    for (const style of [1, 2, 3]) {
      const inApp = where === "app";
      const page = await open(
        { ...BOT, look: 2, m: style, ...(inApp ? {} : { lab: "open" }) },
        { byHand: true },
      );
      const stepped = (ms) =>
        page.evaluate((count) => {
          for (let i = 0; i < count; i += 1) {
            window.stepBy(1);
          }
        }, ms);
      if (inApp) {
        await press('[data-name="bot-row"]:nth-of-type(2), [data-name="bot-row"]')(page);
        await stepped(700);
      } else {
        await page.locator(`[data-name="lab-${where}-${style}"]`).scrollIntoViewIfNeeded();
      }
      const found = await page.evaluate(
        async ({ inApp, where, style, there, back, what }) => {
          const scope = inApp
            ? document.querySelector('[data-slot="app-window"]')
            : document.querySelector(`[data-name="lab-${where}-${style}"]`);
          const click = (one) => {
            const all = inApp
              ? scope.querySelectorAll(one)
              : document.querySelectorAll(`[data-name="lab-${where}-${style}-play"]`);
            [...all]
              .find((el) => el.getBoundingClientRect().width > 0 && el.closest("[inert]") === null)
              .click();
          };
          const words = { pay: "Pay out now", list: "Auction" }[where];
          const read = () => {
            if (what === "--fold") {
              const column = scope.querySelector('[data-name="column"]');
              return [Number(column.style.getPropertyValue("--fold")) * 100, 0, 1];
            }
            const all = [
              ...document.querySelectorAll(inApp ? what : `:is([data-stage="${style}"]) ${what}`),
            ].filter(
              (one) =>
                scope.contains(one) && (words === undefined || one.textContent.startsWith(words)),
            );
            const seen = (one) => (one.style.opacity === "" ? 1 : Number(one.style.opacity));
            // The one that's on its way: the other stands for what's there already.
            const [one] = all
              .filter((el) => el.style.opacity !== "" || el.style.transform !== "")
              .sort((a, b) => seen(b) - seen(a));
            const box = (one ?? all[0])?.getBoundingClientRect();
            return box === undefined ? null : [box.left, box.top, seen(one ?? all[0])];
          };
          const settled = async () => {
            await new Promise((done) => setTimeout(done, 30));
          };
          click(there);
          await settled();
          for (let i = 0; i < 89; i += 1) {
            window.stepBy(1);
            if (i % 30 === 0) {
              await settled();
            }
          }
          const a = read();
          window.stepBy(1);
          const b = read();
          click(back);
          // Read before the next frame, once React is done.
          await Promise.resolve();
          await new Promise((done) => queueMicrotask(() => queueMicrotask(done)));
          const c = read();
          window.stepBy(1);
          return [a, b, c, read()];
        },
        { inApp, where, style, there, back, what },
      );
      const [a, b, c, d] = found;
      if (found.some((one) => one === null)) {
        row.push("not there");
      } else {
        const far = (one, other) => Math.hypot(one[0] - other[0], one[1] - other[1]);
        row.push(
          `jump ${far(b, c).toFixed(2)}, ${Math.abs(b[2] - c[2]).toFixed(3)}; speed ${far(a, b).toFixed(2)} → ${far(c, d).toFixed(2)}, ${(b[2] - a[2]).toFixed(3)} → ${(d[2] - c[2]).toFixed(3)}`,
        );
      }
      await page.close();
    }
    rows.push(row);
  }
  say("First the place in pixels (the fold: in percent of its way), then the opacity:");
  say();
  table(["What", ...Object.values(STYLES)], rows);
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
      for (const wait of PRESSES) {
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
      ...[tries.seen, tries.there].map(
        (all) => `closes ${all.filter((one) => one === "closes").length} of ${all.length}`,
      ),
      folding ? "folds" : "**nothing**",
      opened.includes("BerryBot") ? "**nothing**" : "opens it",
    ]);
    await page.close();
  }
  table(
    [
      "Style",
      `×, ${PRESSES[0]} to ${PRESSES.at(-1)} ms into the opening, where it's seen`,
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
    "Every visible text on the overview, a bot's page, a sheet, a menu, the first run, the admin's audit log and agents, and D3's three options (its option A also with its jobs, a spot, a schedule, what a bot sent and a shared bot), with the colours the browser computed, laid over each other. AA asks for 4.5, for large text (24 px, or 19 px bold) for 3; a focus ring and a control's line for 3. Disabled controls aren't measured.",
  );
  say();
  const rows = [];
  const bad = [];
  const strong = { tune: "state:1.75" };
  for (const [look, more] of [[1], [2], [3], [1, strong], [2, strong], [3, strong]]) {
    for (const theme of ["light", "dark"]) {
      let texts = 0;
      let lines = 99;
      let least = { ratio: 99, text: "" };
      let rings = 99;
      let words = 99;
      for (const [name, choices, steps] of WALKS) {
        const page = await open({
          who: "user",
          w: 1100,
          m: 3,
          ...choices,
          ...more,
          look,
          t: theme,
        });
        await walkTo(page, steps);
        await settled(page);
        const found = await page.evaluate(measureContrast);
        texts += found.texts;
        rings = Math.min(rings, found.ring);
        words = Math.min(words, found.state);
        lines = Math.min(lines, found.line);
        if (found.least.ratio < least.ratio) {
          least = { ...found.least, text: `“${found.least.text}”, ${name}` };
        }
        for (const one of found.bad) {
          bad.push([`${look} ${theme}`, name, one]);
        }
        await page.close();
      }
      rows.push([
        `${look} · ${LOOKS[look]}${more ? ", state colours at their strongest" : ""}`,
        theme,
        texts,
        `${least.ratio.toFixed(2)} (${least.text})`,
        words.toFixed(2),
        rings.toFixed(2),
        lines.toFixed(2),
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
      "Least of a field's line",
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

/** Whether every button does something, and whether the keyboard reaches and shows every control. */
async function controls() {
  say("## Every control");
  say();
  say(
    "Buttons: each one on the screen is pressed on a page of its own, with the page's clock stopped, so that whatever changes comes from the press. The one that's chosen already has nothing to do. Focus: the Tab key goes through the screen once; each stop has to show an outline of 2 px or more that nothing cuts off.",
  );
  say();
  const rows = [];
  const bad = [];
  for (const [name, choices, steps] of WALKS) {
    const row = [name];
    const page = await browser.newPage({ viewport: { width: 1420, height: 900 } });
    const url = `${pathToFileURL(FILE).href}#${new URLSearchParams({ who: "user", w: 1100, m: 3, look: 2, t: "light", ...choices })}`;
    const reach = async () => {
      await page.goto("about:blank");
      await page.goto(url);
      for (const step of steps) {
        await app(page)
          .getByRole("button", { name: step })
          .filter({ visible: true })
          .first()
          .click({ timeout: 30_000 });
        await page.clock.runFor(500);
      }
    };
    await page.clock.install({ time: new Date("2026-12-23T12:00:00") });
    await page.clock.pauseAt(new Date("2026-12-23T12:00:01"));
    await reach();
    const pressable = () => {
      const dialog = [...document.querySelectorAll('[role="dialog"][aria-modal]')].at(-1);
      return [
        ...(dialog ?? document.querySelector('[data-slot="app-window"]')).querySelectorAll(
          "button",
        ),
      ].filter(
        (one) =>
          one.getBoundingClientRect().width > 0 &&
          one.closest("[inert]") === null &&
          !one.matches(
            ':disabled, [aria-disabled=true], [aria-pressed=true], [aria-current], [aria-checked=true][role="radio"]',
          ),
      );
    };
    const count = await page.evaluate(`(${pressable})().length`);
    const dead = [];
    for (let nth = 0; nth < count; nth += 1) {
      if (nth > 0) {
        await reach();
      }
      const said = await page.evaluate(`(async () => {
        const one = (${pressable})()[${nth}];
        let changes = 0;
        const watch = new MutationObserver((all) => { changes += all.length; });
        watch.observe(document.body, { subtree: true, childList: true, attributes: true, characterData: true });
        const name = one.getAttribute("aria-label") ?? one.textContent;
        one.click();
        for (let i = 0; i < 6; i += 1) {
          await new Promise((done) => { const c = new MessageChannel(); c.port1.onmessage = done; c.port2.postMessage(0); });
        }
        return changes === 0 ? name : null;
      })()`);
      if (said !== null) {
        dead.push(said);
      }
    }
    await page.close();
    row.push(`${count} pressed, ${dead.length} dead`);
    for (const label of dead) {
      bad.push([name, `dead: “${label.trim().slice(0, 50)}”`]);
    }
    for (const look of [1, 2, 3]) {
      const cell = [];
      for (const w of [800, 1100]) {
        const at = await open({ who: "user", m: 3, t: "light", ...choices, look, w });
        await walkTo(at, steps);
        let stops = 0;
        const seen = new Set();
        for (let i = 0; i < 160; i += 1) {
          await at.keyboard.press("Tab");
          const found = await at.evaluate(focused);
          if (found === null) {
            continue;
          }
          if (seen.has(found.id)) {
            break;
          }
          seen.add(found.id);
          stops += 1;
          if (found.problem !== null) {
            bad.push([`${name}, look ${look}, ${w}`, `${found.problem}: “${found.name}”`]);
          }
        }
        cell.push(stops);
        await at.close();
      }
      row.push(cell.join(" / "));
    }
    rows.push(row);
  }
  table(
    ["Screen", "Buttons", ...Object.values(LOOKS).map((look) => `${look}: stops at 800 / 1100`)],
    rows,
  );
  if (bad.length === 0) {
    say("Every button does something, and every stop shows its focus whole.");
  } else {
    table(["Where", "What"], bad);
  }
  say();
}

/** Runs in the page: what has the focus in the app, and what's wrong with how it's shown. */
function focused() {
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
  };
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
  const out = { texts: 0, least: { ratio: 99, text: "" }, ring: 99, line: 99, state: 99, bad: [] };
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
  for (const field of (dialog ?? app).querySelectorAll("input:not([type=range]), select")) {
    const box = field.getBoundingClientRect();
    if (field.closest("[inert]") === null && box.width > 0 && !field.disabled) {
      const behind = ground(field.parentElement);
      const line = parse(getComputedStyle(field).borderTopColor);
      if (line[3] > 0 && Number.parseFloat(getComputedStyle(field).borderTopWidth) > 0) {
        out.line = Math.min(out.line, ratio(over(line, behind), behind));
      }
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
    // In real time: a fast farm changes the inventory between the picture and the comparison.
    const still = { topic: "d3", o: "a", time: "real" };
    const page = await openBot(
      { ...still, look, m: 1, w, ...(room ? { tune: "type:1.12;density:1.2" } : {}) },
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
                if (over !== undefined && sx / ratio > over.left - 4 && sy / ratio > over.top - 4) {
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
