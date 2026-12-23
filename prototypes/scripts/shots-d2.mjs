// Screenshots of the D2 prototype: the three looks on the screens that matter, and the motions, frame by
// frame. For people who can't run it, and to look at a motion without having to catch it.
//
// Run `pnpm single` first, then from this folder: `node scripts/shots-d2.mjs`. With the user's own file
// there too (`pnpm mine`), it also pictures the items in Mojang's textures; those are named `…-mine-…`
// and, like the file, are the user's alone. Playwright is borrowed from apps/desktop, as in shots.mjs.
// Output: target/shots/d2/ (git ignores target/), with index.md saying what each picture shows.
import { existsSync, mkdirSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const { chromium } = createRequire(join(here, "../../apps/desktop/package.json"))(
  "@playwright/test",
);
const FILES = {
  own: join(here, "../target/afkfleet-prototype.html"),
  mine: join(here, "../target/afkfleet-prototype-mine.html"),
};
const OUT = join(here, "../target/shots/d2");
mkdirSync(OUT, { recursive: true });
// What measure-d2.mjs wrote stays.
for (const name of readdirSync(OUT)) {
  if (name.endsWith(".png")) {
    rmSync(join(OUT, name));
  }
}

const LOOKS = { 1: "Graphite", 2: "Soft depth", 3: "Quiet" };
const STYLES = { 1: "Travel", 2: "Settle", 3: "Dissolve" };
const WHEN = "2026-12-23T12:00:00";
const browser = await chromium.launch({ channel: "msedge" });
const index = ["# The D2 prototype's screenshots", ""];
const failed = [];
let taken = 0;

async function open(file, choices, { byHand = false, width = 1420, height = 900 } = {}) {
  const page = await browser.newPage({ viewport: { width, height } });
  page.on("pageerror", (error) => failed.push(`${JSON.stringify(choices)}: ${error}`));
  page.on("console", (line) => {
    if (line.type() === "error") {
      failed.push(`${JSON.stringify(choices)}: ${line.text().slice(0, 200)}`);
    }
  });
  if (byHand) {
    await page.clock.install({ time: new Date(WHEN) });
  }
  await page.goto(`${pathToFileURL(file).href}#${new URLSearchParams(choices)}`);
  return page;
}
const save = async (what, name) => {
  await what.screenshot({ path: join(OUT, name) });
  taken += 1;
};

// ---- the screens

/** What each picture is: who, where, and the buttons to click. */
const SCREENS = [
  { name: "overview", says: "a normal user's overview, three bots" },
  { name: "overview-admin", says: "the admin's, five bots and more", who: "admin" },
  { name: "bot", says: "a bot's page", steps: [/^BerryBot/] },
  { name: "bot-below", says: "the same, its slots", steps: [/^BerryBot/], to: "inventory" },
  {
    name: "items",
    says: "a sheet over it: the item window",
    topic: "d3",
    steps: [/^BerryBot/, /^Change job/, /^Auction/, /^Pick items/],
  },
  { name: "menu", says: "a menu", steps: [/^kim/] },
  { name: "note", says: "a note", steps: [/^BerryBot/], note: true },
  { name: "audit", says: "the admin's audit log", who: "admin", steps: [/^Admin/, /^Audit log/] },
  { name: "agents", says: "the admin's agents", who: "admin", steps: [/^Admin/, /^Agents/] },
  { name: "first-run", says: "the first run's first step", who: "new" },
  {
    name: "jobs",
    says: "D3's option A: the six jobs",
    topic: "d3",
    steps: [/^BerryBot/, /^Change job/],
  },
  {
    name: "job-best",
    says: "option A at its best: the bot farms and sells",
    topic: "d3",
    steps: [/^BerryBot/],
  },
  {
    name: "job-worst",
    says: "option A at its worst: an auction with two prices",
    topic: "d3",
    steps: [
      /^BerryBot/,
      /^Change job/,
      /^Auction/,
      /^Pick items/,
      /^Sweet berries/,
      /^Bread/,
      /^Done/,
    ],
  },
];

async function screen(look, theme, size, one) {
  const { name, topic = "d1", who = "user", steps = [], to, note = false } = one;
  const page = await open(FILES.own, {
    topic,
    o: topic === "d1" ? "e" : "a",
    look,
    m: 1,
    who,
    w: size,
    t: theme,
  });
  const app = page.locator('[data-slot="app-window"]');
  const file = `${look}-${name}-${size}-${theme}.png`;
  try {
    for (const step of steps) {
      const sheets = app.getByRole("dialog");
      const count = await sheets.count();
      await (count > 0 ? sheets.nth(count - 1) : app)
        .getByRole("button", { name: step })
        .filter({ visible: true })
        .first()
        .click({ timeout: 4_000 });
      await page.waitForTimeout(450);
    }
    if (to !== undefined) {
      await app.locator(`[data-name="${to}"]`).first().scrollIntoViewIfNeeded();
      await page.waitForTimeout(150);
    }
    if (note) {
      await app.locator('[data-name="take-over"]').first().click();
      await app.locator('[data-name="note"]').first().waitFor({ timeout: 9_000 });
      await page.waitForTimeout(600);
    }
    await page.waitForTimeout(150);
    await save(app, file);
  } catch (error) {
    failed.push(`${file}: ${String(error.message).split("\n")[0]}`);
  }
  await page.close();
  return file;
}

// ---- the motions

/** Lets `ms` of the page's own time go by, in steps that leave React its turns. */
async function pass(page, ms) {
  for (let left = ms; left > 0; left -= 100) {
    await page.clock.runFor(Math.min(left, 100));
    await page.evaluate(() => {});
  }
}

/** Several pictures of the same thing as one, beside each other or below, each with its time. */
async function strip(shots, name, columns) {
  const page = await browser.newPage({ viewport: { width: 400, height: 300 } });
  await page.setContent(
    `<body style="margin:0;background:#777;display:inline-grid;grid-template-columns:repeat(${columns},max-content);gap:6px;padding:6px">${shots
      .map(
        ([label, data]) =>
          `<div style="font:13px system-ui;color:#fff"><div style="padding:0 0 4px 2px">${label}</div><img src="data:image/png;base64,${data}" style="display:block"></div>`,
      )
      .join("")}</body>`,
  );
  await save(page.locator("body"), name);
  await page.close();
}

/** The motions of the panel's list, in the app itself: what to open first, and when to look. */
const MOTIONS = [
  [
    "Grow from the source",
    "sheet",
    [/^BerryBot/],
    [30, 90, 500, 1_110, 1_170, 1_500],
    "a sheet grows out of its button, and goes back into it",
  ],
  [
    "Grow: a menu",
    "user-menu",
    [],
    [30, 70, 500, 1_100, 1_140, 1_500],
    "the person's menu, from the button it belongs to",
  ],
  [
    "Move, don't jump",
    "reorder",
    [],
    [16, 90, 200, 600],
    "a bot needs somebody and comes first; the others make room",
  ],
  [
    "Become",
    "become",
    [/^BerryBot/],
    [30, 100, 400, 2_600],
    "a quick action in its own button: at work, then done",
  ],
  [
    "Become: start and stop",
    "start-stop",
    [/^BerryBot/],
    [30, 100, 400, 3_000],
    "a bot stops: the button and the state change where they are",
  ],
  ["Roll", "roll", [], [30, 90, 160, 500], "a balance counts to its new value"],
  [
    "The fold",
    "fold",
    [],
    [16, 70, 130, 500],
    "the column folds; the page gets the room as it comes free",
  ],
  [
    "An item into its slot",
    "item",
    [/^BerryBot/],
    [16, 90, 180, 500],
    "a stack comes into its slot",
  ],
  [
    "An item to another slot",
    "item-moved",
    [/^BerryBot/],
    [16, 70, 130, 500],
    "a stack goes to another slot",
  ],
  [
    "Items leave",
    "items-leave",
    [/^BerryBot/],
    [30, 90, 180, 500],
    "four stacks are sold, one shortly after the other",
  ],
  [
    "Hearts and hunger",
    "hearts",
    [/^BerryBot/],
    [60, 130, 200, 600],
    "a hit: the hearts go one after the other",
  ],
  [
    "Arrive and leave",
    "line",
    [/^BerryBot/],
    [30, 90, 180, 600],
    "a chat line and an event come in",
  ],
  [
    "Turn around: Grow from the source",
    "sheet-turned",
    [/^BerryBot/],
    [60, 92, 130, 400],
    "the sheet is closed on its way, at 94 ms, and goes back from where it is",
  ],
  [
    "Turn around: The fold",
    "fold-turned",
    [],
    [60, 92, 130, 500],
    "the column is opened again on its way, at 94 ms",
  ],
  [
    "Turn around: Become",
    "become-turned",
    [/^BerryBot/],
    [400, 1_090, 1_160, 1_600],
    "the quick action is taken back at 1,100 ms",
  ],
];
/** Where to look: the part of the window the motion is in. */
const SCROLLED = {
  item: "inventory",
  "item-moved": "inventory",
  "items-leave": "inventory",
  line: "chat",
};

async function motion([label, slug, steps, times, says]) {
  const page = await open(
    FILES.own,
    { topic: "d1", o: "e", look: 2, m: 1, who: "user", w: 1100, t: "light" },
    { byHand: true, width: 1500 },
  );
  const file = `motion-${slug}.png`;
  try {
    const app = page.locator('[data-slot="app-window"]');
    for (const step of steps) {
      await app.getByRole("button", { name: step }).filter({ visible: true }).first().click();
      await pass(page, 700);
    }
    await page.getByRole("button", { name: "Tuning", exact: true }).click();
    if (SCROLLED[slug] !== undefined) {
      await app.locator(`[data-name="${SCROLLED[slug]}"]`).first().scrollIntoViewIfNeeded();
    }
    await page.clock.pauseAt(new Date(new Date(WHEN).getTime() + 60_000));
    await page
      .getByRole("button", {
        name: new RegExp(label.startsWith("Turn") ? `^${label}$` : `^Play ?: ${label}$`),
      })
      .evaluate((button) => button.click());
    const shots = [];
    let now = 0;
    for (const time of times) {
      await pass(page, time - now);
      now = time;
      shots.push([`${time} ms`, (await app.screenshot()).toString("base64")]);
    }
    await strip(shots, file, 2);
  } catch (error) {
    failed.push(`${file}: ${String(error.message).split("\n")[0]}`);
  }
  await page.close();
  index.push(`- \`${file}\`: ${says}. At ${times.join(", ")} ms.`);
}

/** The lab's six moments: when to look, and what's to be seen then, in each style. */
const MOMENTS = {
  sheet: {
    name: "A sheet opens",
    times: [30, 80, 140, 220, 450],
    shows: {
      1: [
        "it leaves the button, still its size",
        "on its way and growing, the page behind blurs",
        "nearly there, all to be read",
        "there, a few pixels past its place",
        "at rest",
      ],
      2: [
        "seen faintly a little under its place, a little smaller",
        "nearly all there, still coming up",
        "all there but for a few pixels",
        "at rest",
        "at rest",
      ],
      3: [
        "in its place, hardly to be seen",
        "half there, the page behind shows through",
        "nearly there, it hasn't moved",
        "there",
        "there",
      ],
    },
  },
  pickup: {
    name: "An item arrives",
    times: [20, 70, 130, 200, 450],
    shows: {
      1: [
        "it leaves the bot's head",
        "between the head and its slot",
        "nearly there",
        "in its slot, a little past its middle",
        "at rest",
      ],
      2: [
        "over its slot, large and faint",
        "still a little too large",
        "nearly set down",
        "in its slot",
        "at rest",
      ],
      3: [
        "a faint blur in its slot",
        "half there, getting sharp",
        "nearly there",
        "there",
        "there",
      ],
    },
  },
  move: {
    name: "An item moves to another slot",
    times: [20, 60, 110, 180, 450],
    shows: {
      1: [
        "it leaves its slot",
        "on its way in a straight line",
        "nearly there",
        "in the new slot, a little past its middle",
        "at rest",
      ],
      2: [
        "lifted: a little larger",
        "carried over, larger still",
        "nearly there",
        "being put down",
        "at rest",
      ],
      3: [
        "still in the old slot",
        "faint in both slots",
        "in the new one, a trace in the old",
        "there",
        "there",
      ],
    },
  },
  hearts: {
    name: "Hearts and hunger",
    times: [40, 100, 160, 220, 500],
    shows: {
      1: [
        "the first heart, at the end, goes",
        "two gone, the next on its way",
        "all but the half one gone",
        "the hit is over",
        "at rest",
      ],
      2: [
        "the first heart sinks in",
        "two gone, the next sinking",
        "all but the half one gone",
        "the hit is over",
        "at rest",
      ],
      3: [
        "the first heart fades",
        "two fading at once",
        "nearly all gone",
        "the hit is over",
        "at rest",
      ],
    },
  },
  pay: {
    name: "“Pay out now” runs",
    times: [40, 110, 900, 1_130, 3_100],
    shows: {
      1: [
        "the button's words go up and out",
        "“Paying out…” comes up from below",
        "at work, the bar behind the words goes on",
        "the result comes up, the button gets its width",
        "a button again",
      ],
      2: [
        "the button's words shrink away",
        "“Paying out…” is set down",
        "at work, the bar behind the words goes on",
        "the result is set down, the button gets its width",
        "a button again",
      ],
      3: [
        "the button's words fade",
        "“Paying out…” fades in, in their place",
        "at work, the bar behind the words goes on",
        "the result fades in, the button gets its width",
        "a button again",
      ],
    },
  },
  list: {
    name: "A line comes in",
    times: [40, 100, 170, 260, 500],
    shows: {
      1: [
        "the lines below make room",
        "it slides in from under the line above",
        "nearly there",
        "there",
        "at rest",
      ],
      2: [
        "the lines below make room",
        "it's set down, a little too large",
        "nearly there",
        "there",
        "at rest",
      ],
      3: [
        "the lines below make room",
        "it fades in where it stays",
        "nearly there",
        "there",
        "there",
      ],
    },
  },
};

async function moment(kind, id, style) {
  const { times, name, shows } = MOMENTS[id];
  const file = `lab-${kind === "mine" ? "mine-" : ""}${id}-${style}-${STYLES[style].toLowerCase()}.png`;
  const page = await open(
    FILES[kind],
    { topic: "d1", o: "e", look: 2, m: 1, t: "light", lab: "open" },
    { byHand: true, width: 1500, height: 1200 },
  );
  try {
    await page.clock.runFor(500);
    const stage = page.locator(`[data-name="lab-${id}-${style}"]`);
    await stage.scrollIntoViewIfNeeded();
    await page.clock.pauseAt(new Date(new Date(WHEN).getTime() + 60_000));
    await page
      .locator(`[data-name="lab-${id}-${style}-play"]`)
      .evaluate((button) => button.click());
    const shots = [];
    let now = 0;
    for (const time of times) {
      await pass(page, time - now);
      now = time;
      shots.push([`${time} ms`, (await stage.screenshot()).toString("base64")]);
    }
    await strip(shots, file, times.length);
  } catch (error) {
    failed.push(`${file}: ${String(error.message).split("\n")[0]}`);
  }
  await page.close();
  index.push(
    `- \`${file}\`: ${name}, ${STYLES[style]}. ${times.map((time, at) => `${time} ms: ${shows[style][at]}`).join("; ")}.`,
  );
}

const asked = process.argv.slice(2);
const wants = (part) => asked.length === 0 || asked.includes(part);
if (wants("screens")) {
  for (const look of [1, 2, 3]) {
    index.push("", `## Look ${look}, ${LOOKS[look]}`, "");
    for (const one of SCREENS) {
      const files = await Promise.all(
        ["light", "dark"].flatMap((theme) =>
          [800, 1100].map((size) => screen(look, theme, size, one)),
        ),
      );
      index.push(`- ${one.says}: ${files.map((file) => `\`${file}\``).join(", ")}`);
    }
  }
}
if (wants("motions")) {
  index.push(
    "",
    "## Each motion in the app, look 2",
    "",
    "Style 1, Travel, at 1×, with the page's clock stepped by hand: the times are the motion's own.",
    "",
  );
  for (const one of MOTIONS) {
    await motion(one);
  }
}
if (wants("lab")) {
  index.push("", "## The motion lab's six moments, in each style, look 2", "");
  for (const id of Object.keys(MOMENTS)) {
    for (const style of [1, 2, 3]) {
      await moment("own", id, style);
    }
  }
  if (existsSync(FILES.mine)) {
    index.push(
      "",
      "### The same from the user's own file",
      "",
      "**These show Mojang's textures: they are the user's alone, like the file. Don't pass them on.**",
      "",
    );
    for (const id of ["pickup", "move", "hearts"]) {
      for (const style of [1, 2, 3]) {
        await moment("mine", id, style);
      }
    }
  }
}
await browser.close();
if (asked.length === 0) {
  writeFileSync(join(OUT, "index.md"), `${index.join("\n")}\n`);
}
console.log(`${taken} pictures in target/shots/d2/`);
if (failed.length > 0) {
  console.error(failed.join("\n"));
  process.exitCode = 1;
}
