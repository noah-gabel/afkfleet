// Does D5's task in each option: "BerryBot's chat on HugoSMP is full of the server's adverts. Did its last
// payout arrive? Did a player say something to it? Then make the vote adverts look like what they are, so they
// stop getting in the way." By mouse and by the keys alone, at both sizes, counting what it takes: the presses,
// how far the chat is scrolled, the letters that have to be typed, the Tab key, and how many lines had to be
// passed to find the payout. An answer counts as found once its line is wholly in sight; the adverts are done
// once every one of them has a class that's quiet, or is folded away. Every stop of the Tab key has to show its
// focus whole. The friends' file is dark at 800×600 and light at 1100×720, the user's own the other way round.
//
// Run `pnpm single` first, then from this folder: `node scripts/task-d5.mjs`; with `mine`, in the user's own
// file; with `a`, `b` or `c`, only that option. It writes target/shots/d5/task.md (`task-mine.md`; with some
// of them alone their names behind it), and ends with 1 if the task couldn't be done somewhere. About two
// minutes for each option.
import { existsSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import process from "node:process";
import { ADVERT, LINE, lies, linesOf, NAMES, PAYOUT, passedTo, STREAM, WHISPER } from "./d5.mjs";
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

const OUT = join(OUT_D2, "../d5");
const isMine = process.argv.includes("mine");
const given = process.argv.slice(2).filter((one) => one !== "mine");
const file = isMine ? MINE : FILE;
if (!existsSync(file)) {
  throw new Error(`${file} isn't there: run pnpm ${isMine ? "mine" : "single"} first`);
}
const asked = askedOf(Object.keys(NAMES), given);
/** What's typed in option A, where a rule and a class are written. */
const RULE = "[Vote] {any}";
const CLASS = "Vote advert";

mkdirSync(OUT, { recursive: true });
const browser = await chromium.launch({ channel: "msedge" });
const failed = [];

const textOf = (page, words) =>
  app(page)
    .locator(LINE)
    .filter({ hasText: words })
    .last()
    .evaluate((one) => one.innerText.replace(/\s+/g, " ").trim());
const depthOf = (page) =>
  app(page)
    .locator(STREAM)
    .evaluate((one) => one.scrollTop);

/** Whether each vote advert has a class that's quiet, or stands in a fold. */
async function votesAreQuiet(page) {
  const wrong = await app(page).evaluate(
    (frame, words) =>
      [...frame.querySelectorAll('[data-name="stream"] > li')].filter(
        (one) =>
          one.dataset.name === "chat-line" &&
          one.dataset.ghost === undefined &&
          one.querySelector('[data-name="line-text"]').textContent.startsWith(words) &&
          one.dataset.class === "",
      ).length,
    ADVERT,
  );
  if (wrong > 0) {
    throw new Error(`${wrong} vote adverts still look like any other line`);
  }
  const folds = await app(page)
    .locator('[data-name="fold-noise"]')
    .filter({ hasText: "of noise" })
    .count();
  const { lines } = await linesOf(page);
  const classes = new Set(lines.filter(({ text }) => text.startsWith(ADVERT)).map(({ is }) => is));
  return folds > 0 && classes.size === 0 ? "folded" : `as ${[...classes].join(", ")}`;
}

async function byMouse(page, option) {
  const count = { clicks: 0, scrolled: 0, typed: 0 };
  const answers = [];
  const click = async (part, words = "") => {
    await named(page, part).filter({ hasText: words }).last().click({ timeout: 6_000 });
    count.clicks += 1;
    await page.waitForTimeout(450);
  };
  const typed = async (part, text) => {
    await named(page, part).fill(text);
    count.typed += text.length;
  };
  /** Turns the wheel over the chat until the line is in sight. */
  const scrollTo = async (words) => {
    const box = await app(page).locator(STREAM).boundingBox();
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    await page.waitForTimeout(150);
    const from = await depthOf(page);
    for (let i = 0; i < 200; i += 1) {
      const side = await lies(page, LINE, words);
      if (side === null) {
        throw new Error(`no line says "${words}"`);
      }
      if (side === 0) {
        count.scrolled += Math.abs((await depthOf(page)) - from);
        return;
      }
      await page.mouse.wheel(0, side * 60);
      await page.waitForTimeout(150);
    }
    throw new Error(`"${words}" never comes into sight`);
  };
  /** An option's own way to one of the two lines. */
  const find = async (words, chip) => {
    if (option === "b" && (await lies(page, LINE, words)) !== 0) {
      await click(chip);
    }
    const passed = await passedTo(page, words);
    await scrollTo(words);
    answers.push(await textOf(page, words));
    return passed;
  };
  const passed = await find(PAYOUT, "chip-money");
  await find(WHISPER, "chip-bot");
  if (option === "a") {
    await click("chat-rules");
    await click("new-rule");
    await typed("rule-text", RULE);
    await click("rule-new-class");
    await typed("class-name", CLASS);
    await click("keep");
    await click("keep");
    await click("back");
  } else if (option === "b") {
    if ((await named(page, "chip-all").getAttribute("aria-pressed")) !== "true") {
      await click("chip-all");
    }
    await scrollTo(ADVERT);
    await named(page, "chat-line")
      .filter({ hasText: ADVERT })
      .last()
      .locator('[data-name="line"]')
      .click();
    count.clicks += 1;
    await page.waitForTimeout(450);
    await click("choose-announcement");
    await click("keep");
  } else {
    await click("chat-rules");
    await click("known-noise");
    for (const nth of [0, 1]) {
      await named(page, "to-tick").filter({ hasText: ADVERT }).nth(nth).click();
      count.clicks += 1;
    }
    await click("keep");
    await app(page).locator('[role="dialog"]').getByRole("button", { name: "Close" }).click();
    count.clicks += 1;
  }
  await page.waitForTimeout(700);
  answers.push(await votesAreQuiet(page));
  return { ...count, passed, answers };
}

async function byKeys(page, option, where) {
  const count = { tabs: 0, others: 0 };
  const answers = [];
  const key = async (name) => {
    await page.keyboard.press(name);
    count[name.endsWith("Tab") ? "tabs" : "others"] += 1;
    await page.waitForTimeout(name.endsWith("Tab") ? 60 : 140);
    const stop = await page.evaluate(`(${focused})()`);
    if (stop !== null && stop.problem !== null && !stop.isPutThere) {
      failed.push(`${where}: “${stop.name}” ${stop.problem}`);
    }
  };
  const type = async (text) => {
    await page.keyboard.type(text);
    count.others += text.length;
  };
  const tabUntil = async (what, step = "Tab") => {
    for (let i = 0; !(await isOn(what)); i += 1) {
      if (i > 60) {
        throw new Error(`${step} never comes to ${what}`);
      }
      await key(step);
    }
  };
  const isOn = (selector) =>
    page.evaluate((what) => document.activeElement?.closest(what) != null, selector);
  const part = (name) => `[data-name="${name}"]`;
  /** The key that leads up in the chat, until the line is in sight. */
  const up = async (words, step) => {
    for (let i = 0; (await lies(page, LINE, words)) !== 0; i += 1) {
      if (i > 120) {
        throw new Error(`${step} never leads to "${words}"`);
      }
      await key(step);
      await page.waitForTimeout(120);
    }
    answers.push(await textOf(page, words));
  };
  // From the bot's page on: what the column has before it is the same in every option.
  await app(page)
    .locator("main")
    .evaluate((one) => {
      one.tabIndex = -1;
      one.focus({ preventScroll: true });
    });
  if (option === "b") {
    await tabUntil(part("chips"));
    for (const name of ["ArrowRight", "ArrowRight", "ArrowRight", "Enter"]) {
      await key(name);
    }
    await up(PAYOUT, "End");
    for (const name of ["ArrowLeft", "ArrowLeft", "Enter"]) {
      await key(name);
    }
    await up(WHISPER, "End");
    for (const name of ["ArrowLeft", "Enter"]) {
      await key(name);
    }
    await tabUntil(part("line"));
    for (let i = 0; ; i += 1) {
      const on = await page.evaluate(
        () =>
          document.activeElement?.closest("[data-row]")?.querySelector('[data-name="line-text"]')
            ?.textContent ?? "",
      );
      if (on.startsWith(ADVERT)) {
        break;
      }
      if (i > 60) {
        throw new Error("the arrows never come to a vote advert");
      }
      await key("ArrowUp");
    }
    await key("Enter");
    await page.waitForTimeout(500);
    await tabUntil(part("class-choice"));
    for (let i = 0; !(await isOn(part("choose-announcement"))); i += 1) {
      if (i > 12) {
        throw new Error("the arrows never come to Announcement");
      }
      await key("ArrowRight");
    }
    await key("Enter");
    await tabUntil(part("keep"));
    await key("Enter");
  } else {
    // The newest whisper is on the way up to the payout.
    await tabUntil(option === "a" ? part("stream") : `${STREAM}`);
    await up(WHISPER, "PageUp");
    await up(PAYOUT, "PageUp");
    await tabUntil(part("chat-rules"));
    await key("Enter");
    await page.waitForTimeout(600);
    if (option === "a") {
      await tabUntil(part("new-rule"));
      await key("Enter");
      await tabUntil(part("rule-text"));
      await type(RULE);
      await tabUntil(part("rule-new-class"));
      await key("Enter");
      await page.waitForTimeout(500);
      await tabUntil(part("class-name"));
      await type(CLASS);
      await tabUntil(part("keep"));
      await key("Enter");
      await page.waitForTimeout(500);
      await tabUntil(part("keep"));
      await key("Enter");
      await page.waitForTimeout(400);
      await tabUntil(part("back"), "Shift+Tab");
      await key("Enter");
    } else {
      await tabUntil(part("known-noise"));
      await key("Enter");
      await page.waitForTimeout(300);
      for (let ticked = 0; ticked < 2; ) {
        await tabUntil(part("to-tick"));
        const isAdvert = await page.evaluate(
          (words) => document.activeElement.closest("label").innerText.includes(words),
          ADVERT.trim(),
        );
        if (isAdvert) {
          await key("Space");
          ticked += 1;
        }
        if (ticked < 2) {
          await key("Tab");
        }
      }
      await tabUntil(part("keep"));
      await key("Enter");
      await page.waitForTimeout(300);
      await key("Escape");
    }
  }
  await page.waitForTimeout(900);
  answers.push(await votesAreQuiet(page));
  return { ...count, answers };
}

/** The task on a fresh page; what went wrong is told, with a picture of how it was then. */
async function run(where, choices, does) {
  const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
  page.on("pageerror", (error) => failed.push(`${where}: ${error.message}`));
  try {
    await load(page, file, { topic: "d5", ...choices });
    await page.waitForTimeout(700);
    const found = await does(page);
    console.log(`${where}: done. ${found.answers.join(" | ")}`);
    return found;
  } catch (error) {
    const what = `${where}: ${String(error.message).split("\n")[0]}`;
    console.log(`FAILED ${what}`);
    failed.push(what);
    await app(page).screenshot({ path: join(OUT, `failed-task-${choices.o}-${choices.w}.png`) });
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
  `# D5's task${isMine ? ", in the user's own file" : ""}`,
  "",
  "| Option | Window | Lines passed to the payout | Clicks | Scrolled | Letters typed | By keys: Tab | By keys: other keys |",
  "|---|---|---|---|---|---|---|---|",
];
for (const option of asked) {
  for (const [w, t] of WINDOWS) {
    const size = w === 800 ? "800×600" : "1100×720";
    const at = `${NAMES[option]}, ${size}, ${t}`;
    const choices = { o: option, w, t };
    const mouse = await run(`${at}, by mouse`, choices, (page) => byMouse(page, option));
    const keys = await run(`${at}, by keys`, choices, (page) =>
      byKeys(page, option, `${at}, by keys`),
    );
    const [passed, clicks, far, typed] =
      mouse === null
        ? ["not done", "", "", ""]
        : [mouse.passed, mouse.clicks, `${Math.round(mouse.scrolled)} px`, mouse.typed];
    const [tabs, others] = keys === null ? ["not done", ""] : [keys.tabs, keys.others];
    said.push(
      `| ${NAMES[option]} | ${size}, ${t} | ${passed} | ${clicks} | ${far} | ${typed} | ${tabs} | ${others} |`,
    );
  }
}
await browser.close();
said.push(
  "",
  "The keys are counted from the bot's page on: the column before it is the same in every option. A letter that's typed is a key too.",
  "",
  ...(failed.length === 0 ? ["Nothing failed."] : failed.map((one) => `- FAILED ${one}`)),
);
writeFileSync(
  join(OUT, `${["task", ...(isMine ? ["mine"] : []), ...given].join("-")}.md`),
  `${said.join("\n")}\n`,
);
console.log(said.join("\n"));
process.exitCode = failed.length === 0 ? 0 : 1;
