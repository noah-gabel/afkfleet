// Screenshots of the D2 prototype for people who can't run it: the screens in the user's decision, each
// entry of "Problems and alternatives" beside their own version, what they decided about moving and sheets,
// and the motions, frame by frame.
//
// Run `pnpm single` first, then from this folder: `node scripts/shots-d2.mjs`, or name the parts to take:
// `screens`, `problems`, `decided`, `motions`, `lab`. With the user's own file there too (`pnpm mine`), it
// also pictures what differs in it; those are named `…-mine-…` and, like the file, are the user's alone.
// Output: target/shots/d2/ (git ignores target/), with index.md saying what each picture shows.
import { existsSync, mkdirSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import process from "node:process";
import { app, askedOf, chromium, FILE, load, MINE, named, OUT, STYLES, walkTo } from "./edge.mjs";

const PARTS = ["screens", "problems", "decided", "motions", "lab"];
const given = process.argv.slice(2);
const parts = askedOf(PARTS, given);
const FILES = { own: FILE, mine: MINE };
const HAS_MINE = existsSync(MINE);
mkdirSync(OUT, { recursive: true });
// What the measuring scripts wrote stays, and so does what this run doesn't take.
if (given.length === 0) {
  for (const name of readdirSync(OUT)) {
    if (name.endsWith(".png")) {
      rmSync(join(OUT, name));
    }
  }
}

const WHEN = "2026-12-23T12:00:00";
const browser = await chromium.launch({ channel: "msedge" });
const index = [
  "# The D2 prototype's screenshots",
  "",
  "Look 2 and motion 2 with the user's values, in the dark where nothing else is said. What has `-mine-` in its name shows Mojang's textures: it's the user's alone, like the file. Don't pass it on.",
];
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
  await load(page, file, choices);
  await page.waitForTimeout(300);
  return page;
}
const save = async (what, name) => {
  await what.screenshot({ path: join(OUT, name) });
  taken += 1;
};
const shoot = async (what) => (await what.screenshot()).toString("base64");
/** Does `take`; what goes wrong is said at the end, and the other pictures are still taken. */
async function trying(file, take) {
  try {
    await take();
  } catch (error) {
    failed.push(`${file}: ${String(error.message).split("\n")[0]}`);
  }
}

/** Several pictures of the same thing as one, beside each other or below, each with what it is. */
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

// ---- the screens

const D1 = { topic: "d1", o: "e" };
const D3 = { topic: "d3", o: "a" };
const AUCTION = [/^BerryBot/, /^Change job/, /^Auction/, /^Pick items/, /^Sweet berries/, /^Bread/];
const into = (name) => (page) => named(page, name).first().scrollIntoViewIfNeeded();
const press = (name) => (page) => named(page, name).first().click();

/** What each picture is: who, where, and the way there. */
const SCREENS = [
  { name: "overview", says: "a normal user's overview, three bots" },
  { name: "overview-admin", says: "the admin's, five bots and more", who: "admin" },
  { name: "bot", says: "a bot's page", steps: [/^BerryBot/] },
  { name: "bot-below", says: "the same, its slots", steps: [/^BerryBot/, into("inventory")] },
  {
    name: "items",
    says: "a sheet over it: the item window",
    topic: D3,
    steps: AUCTION.slice(0, 4),
  },
  { name: "menu", says: "a menu", steps: [/^kim/] },
  { name: "note", says: "a note", steps: [/^BerryBot/, press("take-over")] },
  { name: "audit", says: "the admin's audit log", who: "admin", steps: [/^Admin/, /^Audit log/] },
  { name: "agents", says: "the admin's agents", who: "admin", steps: [/^Admin/, /^Agents/] },
  { name: "first-run", says: "the first run's first step", who: "new" },
  {
    name: "jobs",
    says: "D3's option A: the six jobs",
    topic: D3,
    steps: [/^BerryBot/, /^Change job/],
  },
  {
    name: "job-best",
    says: "option A at its best: the bot farms and sells",
    topic: D3,
    steps: [/^BerryBot/],
  },
  {
    name: "job-worst",
    says: "option A at its worst: an auction with two prices",
    topic: D3,
    steps: [...AUCTION, /^Done/],
  },
];

async function screen(file, theme, size, { name, topic = D1, who = "user", steps = [] }) {
  const picture = `${name}-${file === "mine" ? "mine-" : ""}${size}-${theme}.png`;
  const page = await open(FILES[file], { ...topic, who, w: size, t: theme });
  await trying(picture, async () => {
    await walkTo(page, steps);
    await page.waitForTimeout(300);
    await save(app(page), picture);
  });
  await page.close();
  return picture;
}

async function screens() {
  index.push("", "## The screens", "");
  const views = ["dark", "light"].flatMap((theme) => [800, 1100].map((size) => [theme, size]));
  for (const one of SCREENS) {
    const files = await Promise.all(views.map((view) => screen("own", ...view, one)));
    index.push(`- ${one.says}: ${files.map((file) => `\`${file}\``).join(", ")}`);
  }
  if (HAS_MINE) {
    index.push("", "### Where the user's own file looks different", "");
    for (const one of SCREENS.filter(({ name }) =>
      ["overview", "bot", "bot-below", "items", "job-best"].includes(name),
    )) {
      const files = await Promise.all(views.map((view) => screen("mine", ...view, one)));
      index.push(`- ${one.says}: ${files.map((file) => `\`${file}\``).join(", ")}`);
    }
  }
}

// ---- the problems and their alternatives

/** Pays out on BerryBot's card, and waits for five seconds once it says what was paid. */
async function payOut(page) {
  const card = app(page).locator('li[data-key="BerryBot"]');
  await card.getByRole("button", { name: /^Pay out now/ }).click();
  await card.getByRole("button").filter({ hasText: /^Paid/ }).waitFor({ timeout: 15_000 });
  await page.waitForTimeout(5_000);
}
/** Each entry of the tuning panel, on the screen its button leads to. */
const PROBLEMS = {
  tight: { says: "two whole bots at 800×600", who: "admin", w: 800 },
  inventory: { says: "no inventory at 800×600", w: 800, steps: [/^BerryBot/] },
  fix: { says: "“Start” is the loudest", who: "admin", w: 1100 },
  labels: { says: "labels look like buttons", w: 1100, steps: [/^SpareAlt/] },
  result: { says: "a result, five seconds after it came", w: 1100, steps: [payOut] },
};

async function problems() {
  index.push(
    "",
    "## Problems and alternatives",
    "",
    "Left the user's version, right the other.",
    "",
  );
  for (const [id, { says, who = "user", w, steps = [] }] of Object.entries(PROBLEMS)) {
    const files = [];
    // Only these two are another picture with the textures.
    for (const file of HAS_MINE && ["tight", "inventory"].includes(id)
      ? ["own", "mine"]
      : ["own"]) {
      for (const theme of ["dark", "light"]) {
        const picture = `problem-${id}-${file === "mine" ? "mine-" : ""}${theme}.png`;
        await trying(picture, async () => {
          const pair = await Promise.all(
            [{}, { alt: id }].map(async (alternative) => {
              const page = await open(FILES[file], { ...D3, who, w, t: theme, ...alternative });
              await walkTo(page, steps);
              await page.mouse.move(2, 2);
              await page.waitForTimeout(400);
              const shot = await shoot(app(page));
              await page.close();
              return shot;
            }),
          );
          await strip(
            [
              ["Yours", pair[0]],
              ["The alternative", pair[1]],
            ],
            picture,
            2,
          );
          files.push(picture);
        });
      }
    }
    index.push(`- ${says}: ${files.map((file) => `\`${file}\``).join(", ")}`);
  }
}

// ---- what was decided about moving and sheets

const tuning = (page, name) =>
  page.locator('[data-slot="tuning-panel"]').getByRole("button", { name });
const tap = (button) => button.evaluate((one) => one.click());

/** A bot begins to need its person while the pointer is on the overview; then the offer is taken. */
async function offered() {
  const page = await open(FILES.own, { ...D3, who: "admin", w: 1100, panel: "open" });
  await named(page, "overview-summary").hover();
  const before = await shoot(app(page));
  await tap(tuning(page, "Play : Move, don't jump").or(tuning(page, "Play: Move, don't jump")));
  await page.waitForTimeout(700);
  const during = await shoot(app(page));
  await named(page, "overview").locator('[data-name="order-offer"]').click();
  await page.waitForTimeout(700);
  const after = await shoot(app(page));
  await page.close();
  return [
    ["The pointer is on the overview", before],
    ["BerryBot needs somebody: a mark on its head, and a line that offers the order", during],
    ["The line was pressed", after],
  ];
}

async function paused() {
  const page = await open(FILES.own, { ...D3, w: 1100 });
  await walkTo(page, [/^BerryBot/, into("pause-updates")]);
  await app(page).getByRole("switch", { name: "Pause updates" }).click();
  await page.waitForTimeout(400);
  const before = await shoot(app(page));
  await page.getByRole("button", { name: /^Skip to the next payout/ }).click();
  await page.waitForTimeout(9_000);
  const during = await shoot(app(page));
  await app(page).getByRole("switch", { name: "Pause updates" }).click();
  await page.waitForTimeout(600);
  const after = await shoot(app(page));
  await page.close();
  return [
    ["Updates are paused", before],
    ["Nine seconds later: the chat and the timeline stand still, what's new is counted", during],
    ["Switched off again: all of it is there", after],
  ];
}

/** The Microsoft code's sheet closes: it's gone in the next frame, and nothing is seen leaving. */
async function secret() {
  const page = await open(FILES.own, { ...D3, w: 1100 }, { byHand: true });
  await app(page)
    .getByRole("button", { name: /^Sign in again/ })
    .first()
    .click();
  await pass(page, 1_000);
  await page.clock.pauseAt(new Date(new Date(WHEN).getTime() + 60_000));
  const shots = [["Open", await shoot(app(page))]];
  await tap(app(page).getByRole("dialog").getByRole("button", { name: "Close" }));
  await pass(page, 17);
  shots.push(["One frame after it was closed", await shoot(app(page))]);
  await page.close();
  return shots;
}

async function blurred(theme) {
  const shots = [];
  for (const [says, blur] of [
    ["Blur 5, as decided", {}],
    ["Blur off: what's behind is darker instead", { tune: "blur:0" }],
  ]) {
    const page = await open(FILES.own, { ...D3, w: 1100, t: theme, ...blur });
    await walkTo(page, AUCTION.slice(0, 4));
    shots.push([says, await shoot(app(page))]);
    await page.close();
  }
  return shots;
}

async function goingBack() {
  const page = await open(FILES.own, { ...D3, w: 1100 });
  const shots = [["The first screen: the row over it is empty", await shoot(app(page))]];
  await walkTo(page, [/^BerryBot/]);
  shots.push(["A bot's page: Back leads to the overview", await shoot(app(page))]);
  await named(page, "back").click();
  await page.waitForTimeout(450);
  shots.push(["Back was pressed", await shoot(app(page))]);
  await page.close();
  return shots;
}

async function decided() {
  index.push("", "## What was decided about moving, sheets and the way back", "");
  for (const [name, says, take, columns] of [
    ["offered", "a new order is offered, not made", offered, 3],
    ["paused", "“Pause updates” on a bot's page", paused, 3],
    ["secret", "a sheet with a secret closes: it's gone at once, without a fade", secret, 2],
    ["blur-dark", "a sheet with the blur and without it, dark", () => blurred("dark"), 2],
    ["blur-light", "the same, light", () => blurred("light"), 2],
    ["back", "the way back", goingBack, 3],
  ]) {
    const picture = `decided-${name}.png`;
    await trying(picture, async () => strip(await take(), picture, columns));
    index.push(`- ${says}: \`${picture}\``);
  }
}

// ---- the motions

/** Lets `ms` of the page's own time go by, in steps that leave React its turns. */
async function pass(page, ms) {
  for (let left = ms; left > 0; left -= 100) {
    await page.clock.runFor(Math.min(left, 100));
    await page.evaluate(() => {});
  }
}

/** The motions of the panel's list, in the app itself: what to open first, and when to look. */
const MOTIONS = [
  [
    "Grow from the source",
    "sheet",
    [/^BerryBot/],
    [30, 90, 500, 1_110, 1_170, 1_500],
    "a sheet is set down over the page, and lifted off again",
  ],
  [
    "Grow: a menu",
    "user-menu",
    [],
    [30, 70, 500, 1_100, 1_140, 1_500],
    "the person's menu, set down over the button it belongs to",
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
    "the column folds; the page is laid out once, for the room it gets, and moves there",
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
    "the sheet is closed on its way, at 94 ms, and leaves from where it is",
  ],
  [
    "Turn around: The fold",
    "fold-turned",
    [],
    [60, 92, 130, 500],
    "the column is opened again on its way, at 94 ms",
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
  const page = await open(FILES.own, { ...D1, w: 1100 }, { byHand: true, width: 1500 });
  const file = `motion-${slug}.png`;
  try {
    for (const step of steps) {
      await app(page).getByRole("button", { name: step }).filter({ visible: true }).first().click();
      await pass(page, 700);
    }
    await page.getByRole("button", { name: "Tuning", exact: true }).click();
    if (SCROLLED[slug] !== undefined) {
      await app(page).locator(`[data-name="${SCROLLED[slug]}"]`).first().scrollIntoViewIfNeeded();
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
      shots.push([`${time} ms`, await shoot(app(page))]);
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
    { ...D1, lab: "open" },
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
      shots.push([`${time} ms`, await shoot(stage)]);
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

if (parts.includes("screens")) {
  await screens();
}
if (parts.includes("problems")) {
  await problems();
}
if (parts.includes("decided")) {
  await decided();
}
if (parts.includes("motions")) {
  index.push(
    "",
    "## Each motion in the app",
    "",
    "Style 2, Settle, at 1×, with the page's clock stepped by hand: the times are the motion's own.",
    "",
  );
  for (const one of MOTIONS) {
    await motion(one);
  }
}
if (parts.includes("lab")) {
  index.push("", "## The motion lab's six moments, in each style", "");
  for (const id of Object.keys(MOMENTS)) {
    for (const style of [1, 2, 3]) {
      await moment("own", id, style);
    }
  }
  if (HAS_MINE) {
    index.push("", "### The same from the user's own file", "");
    for (const id of ["pickup", "move", "hearts"]) {
      for (const style of [1, 2, 3]) {
        await moment("mine", id, style);
      }
    }
  }
}
await browser.close();
if (given.length === 0) {
  writeFileSync(join(OUT, "index.md"), `${index.join("\n")}\n`);
}
console.log(`${taken} pictures in target/shots/d2/`);
if (failed.length > 0) {
  console.error(failed.join("\n"));
  process.exitCode = 1;
}
