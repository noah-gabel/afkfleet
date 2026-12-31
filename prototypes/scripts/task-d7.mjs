// Does D7's task in each option and both ways of playing: "BerryBot stands in its farm. Is anybody near it? Then
// play as it for a moment, leave it somewhere else, and give it back. Does it go on selling?" By mouse and by
// the keys alone, at both sizes, counting what it takes in the app: the clicks, the drags, how far something is
// scrolled, the Tab key and the other keys. What the person does in their own game is pretended and isn't
// counted. The first question is answered by the words under the picture; it's told whether they're there at
// once, whether Fieldmouse is in the picture at once too, and what it takes to bring it there where it isn't.
// The second is answered once the page says that the job waits, and then it's looked at for a while whether
// that's true. Every stop of the Tab key has to show its focus whole. The friends'
// file is dark at 800×600 and light at 1100×720, the user's own the other way round.
//
// Run `pnpm single` first, then from this folder: `node scripts/task-d7.mjs`; with `mine`, in the user's own
// file; with `a`, `b` or `c`, only that option. It writes target/shots/d7/task.md (`task-mine.md`; with some of
// them alone their names behind it), and ends with 1 if the task couldn't be done somewhere. About eight
// minutes for all three.
import { existsSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import process from "node:process";
import { game, isNear, NAMES, until, untilDrawn, WAYS, wordsOf } from "./d7.mjs";
import {
  app,
  askedOf,
  chromium,
  FILE,
  focused,
  load,
  MINE,
  named,
  OUT as OUT_D2,
} from "./edge.mjs";

const OUT = join(OUT_D2, "../d7");
const isMine = process.argv.includes("mine");
const given = process.argv.slice(2).filter((one) => one !== "mine");
const file = isMine ? MINE : FILE;
if (!existsSync(file)) {
  throw new Error(`${file} isn't there: run pnpm ${isMine ? "mine" : "single"} first`);
}
const asked = askedOf(Object.keys(NAMES), given);

mkdirSync(OUT, { recursive: true });
const browser = await chromium.launch({ channel: "msedge" });
const failed = [];

/** How far everything that scrolls in the app is scrolled, added up. */
const depthOf = (page) =>
  app(page).evaluate((frame) =>
    [...frame.querySelectorAll("*")].reduce((sum, one) => sum + one.scrollTop, 0),
  );

/** The game, as the person plays it: they walk away in it. */
async function plays(page) {
  await until(page, async () => (await wordsOf(page, "on-its-way")) !== null, "it's on its way");
  await game(page, "Your Minecraft joins");
  await until(
    page,
    async () => (await named(page, "give-back").count()) > 0,
    "they're in, and can give it back",
    25,
  );
  await page.waitForTimeout(800);
  await game(page, "Walk 40 blocks away");
}

/** The answer to the second question, and whether it's true a while later too. */
async function answer(page, way) {
  const said = await until(page, () => wordsOf(page, "where-it-is"), "it says what came of it");
  if (!/its job waits/i.test(said)) {
    throw new Error(`it says “${said}”`);
  }
  // Longer than a bot waits before it goes on with its job.
  await page.waitForTimeout(12_000);
  if (way === "page") {
    const line = await wordsOf(page, "job-line");
    if (!/not on its spot/.test(line)) {
      throw new Error(`the job's line says “${line}”`);
    }
  }
  if ((await wordsOf(page, "where-it-is")) !== said) {
    throw new Error("it says something else a while later");
  }
  return said;
}

/** Whether the words name who's near, and can be read without scrolling. */
const isSaid = async (page) => {
  const words = named(page, "who-is-near").first();
  if ((await words.count()) === 0 || !/Fieldmouse/.test(await words.innerText())) {
    return false;
  }
  const [box, window] = [await words.boundingBox(), await app(page).boundingBox()];
  return box.y >= window.y && box.y + box.height <= window.y + window.height;
};

async function byMouse(page, way) {
  const count = { clicks: 0, drags: 0, scrolled: 0 };
  const words = await isSaid(page);
  const isThere = await isNear(page);
  // A drag from one side of the picture to the other, until somebody is in it.
  while (!(await isNear(page))) {
    if (count.drags > 8) {
      throw new Error("no drag brings anybody into the picture");
    }
    const box = await named(page, "view-grip").first().boundingBox();
    const y = box.y + box.height * 0.55;
    await page.mouse.move(box.x + box.width - 24, y);
    await page.mouse.down();
    await page.mouse.move(box.x + 24, y, { steps: 12 });
    await page.mouse.up();
    count.drags += 1;
    await page.waitForTimeout(400);
  }
  const click = async (part) => {
    const from = await depthOf(page);
    await named(page, part).first().click({ timeout: 6_000 });
    count.scrolled += Math.abs((await depthOf(page)) - from);
    count.clicks += 1;
    await page.waitForTimeout(400);
  };
  await click("play-as");
  await plays(page);
  await click("give-back");
  return { ...count, words, isThere, said: await answer(page, way) };
}

async function byKeys(page, way, where) {
  const count = { tabs: 0, others: 0 };
  const key = async (name) => {
    await page.keyboard.press(name);
    count[name.endsWith("Tab") ? "tabs" : "others"] += 1;
    await page.waitForTimeout(name.endsWith("Tab") ? 60 : 160);
    const stop = await page.evaluate(`(${focused})()`);
    if (stop !== null && stop.problem !== null && !stop.isPutThere) {
      failed.push(`${where}: “${stop.name}” ${stop.problem}`);
    }
  };
  const isOn = (part) =>
    page.evaluate((name) => document.activeElement?.closest(`[data-name="${name}"]`) != null, part);
  const tabUntil = async (part) => {
    const isBefore = await page.evaluate((name) => {
      const one = [...document.querySelectorAll(`[data-name="${name}"]`)].find((it) =>
        it.checkVisibility(),
      );
      const on = document.activeElement;
      return (
        on !== null && (on.compareDocumentPosition(one) & Node.DOCUMENT_POSITION_PRECEDING) !== 0
      );
    }, part);
    for (let i = 0; !(await isOn(part)); i += 1) {
      if (i > 60) {
        throw new Error(`Tab never comes to ${part}`);
      }
      await key(isBefore ? "Shift+Tab" : "Tab");
    }
  };
  // From the bot's page on: what the column has before it is the same in every option.
  await app(page)
    .locator("main")
    .evaluate((one) => {
      one.tabIndex = -1;
      one.focus({ preventScroll: true });
    });
  const isThere = await isNear(page);
  if (!isThere) {
    await tabUntil("view-grip");
    for (let i = 0; !(await isNear(page)); i += 1) {
      if (i > 60) {
        throw new Error("the arrows never bring anybody into the picture");
      }
      await key("ArrowRight");
    }
  }
  await tabUntil("play-as");
  await key("Enter");
  await plays(page);
  await tabUntil("give-back");
  await key("Enter");
  return { ...count, isThere, said: await answer(page, way) };
}

/** The task on a fresh page; what went wrong is told, with a picture of how it was then. */
async function run(where, choices, does) {
  const page = await browser.newPage({ viewport: { width: 1500, height: 1050 } });
  page.on("pageerror", (error) => failed.push(`${where}: ${error.message}`));
  try {
    await load(page, file, { topic: "d7", ...choices });
    await untilDrawn(page, choices.o);
    await page.waitForTimeout(1_500);
    const found = await does(page);
    console.log(`${where}: done. ${found.said}`);
    return found;
  } catch (error) {
    const what = `${where}: ${String(error.message).split("\n")[0]}`;
    console.log(`FAILED ${what}`);
    failed.push(what);
    await app(page).screenshot({
      path: join(OUT, `failed-task-${choices.o}-${choices.playing}-${choices.w}.png`),
    });
    return null;
  } finally {
    await page.close();
  }
}

/** The two windows, and the theme each has in this file. */
const WINDOWS = isMine
  ? [
      [800, "light"],
      [1100, "dark"],
    ]
  : [
      [800, "dark"],
      [1100, "light"],
    ];
const said = [
  `# D7's task${isMine ? ", in the user's own file" : ""}`,
  "",
  "| Option | Playing | Window | Who's near, in words at once | Fieldmouse in the picture at once | Clicks | Drags to see it too | Scrolled | By keys: Tab | By keys: other keys |",
  "|---|---|---|---|---|---|---|---|---|---|",
];
for (const option of asked) {
  for (const [way, wayName] of Object.entries(WAYS)) {
    for (const [w, t] of WINDOWS) {
      const size = w === 800 ? "800×600" : "1100×720";
      const at = `${NAMES[option]}, ${wayName}, ${size}, ${t}`;
      const choices = { o: option, playing: way, w, t };
      const mouse = await run(`${at}, by mouse`, choices, (page) => byMouse(page, way));
      if (mouse?.words === false) {
        failed.push(`${at}: the words don't say at once who's near`);
      }
      const keys = await run(`${at}, by keys`, choices, (page) =>
        byKeys(page, way, `${at}, by keys`),
      );
      const [words, there, clicks, drags, far] =
        mouse === null
          ? ["not done", "", "", "", ""]
          : [
              mouse.words ? "yes" : "no",
              mouse.isThere ? "yes" : "no",
              mouse.clicks,
              mouse.drags,
              `${Math.round(mouse.scrolled)} px`,
            ];
      const [tabs, others] = keys === null ? ["not done", ""] : [keys.tabs, keys.others];
      said.push(
        `| ${NAMES[option]} | ${wayName} | ${size}, ${t} | ${words} | ${there} | ${clicks} | ${drags} | ${far} | ${tabs} | ${others} |`,
      );
    }
  }
}
await browser.close();
said.push(
  "",
  "The keys are counted from the bot's page on: the column before it is the same in every option. What's done in the person's own game is pretended, and isn't counted.",
  "",
  ...(failed.length === 0 ? ["Nothing failed."] : failed.map((one) => `- FAILED ${one}`)),
);
writeFileSync(
  join(OUT, `${["task", ...(isMine ? ["mine"] : []), ...given].join("-")}.md`),
  `${said.join("\n")}\n`,
);
console.log(said.join("\n"));
process.exitCode = failed.length === 0 ? 0 : 1;
