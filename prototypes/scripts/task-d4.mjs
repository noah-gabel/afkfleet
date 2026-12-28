// Does D4's task in each option: "BerryBot is selling. Is it healthy? How much money does it have? Put its
// bread into the hand it doesn't use. And what did the server last tell it?" By mouse and by the keys alone,
// at both sizes, counting what it takes: the presses, the drags, how far the page is scrolled, and the Tab
// key. An answer counts as found once it's wholly in sight with nothing over it; the bread counts as moved
// once the bot says it's in the offhand. Every stop of the Tab key has to show its focus whole. The friends'
// file is dark at 800×600 and light at 1100×720, the user's own the other way round, so both together have
// each size in each theme.
//
// Run `pnpm single` first, then from this folder: `node scripts/task-d4.mjs`; with `mine`, in the user's own
// file; with `a`, `b` or `c`, only that option. It writes target/shots/d4/task.md (`task-mine.md`; with some
// of them alone their names behind it), and ends with 1 if the task couldn't be done somewhere. About a
// minute for each option.
import { existsSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import process from "node:process";
import { app, askedOf, chromium, FILE, focused, load, MINE, OUT as OUT_D2 } from "./edge.mjs";

const OUT = join(OUT_D2, "../d4");
const isMine = process.argv.includes("mine");
const given = process.argv.slice(2).filter((one) => one !== "mine");
const file = isMine ? MINE : FILE;
if (!existsSync(file)) {
  throw new Error(`${file} isn't there: run pnpm ${isMine ? "mine" : "single"} first`);
}
const NAMES = { a: "A · The board", b: "B · The game's screen", c: "C · One glance, then rooms" };
const asked = askedOf(Object.keys(NAMES), given);
/** The bread's slot, and the hand the bot doesn't use, by the slots' numbers. */
const BREAD = 30;
const OFFHAND = 40;

const HEALTH = '[data-name="vitals"]';
const BALANCE = '[data-name="value-balance"]';
const slot = (at) => `[data-slot-at="${at}"]`;
/** The last of the server's own lines in the chat, which is about a sale. */
const SAID = '[data-name="chat-line"]';
const SALE = "You sold";

mkdirSync(OUT, { recursive: true });
const browser = await chromium.launch({ channel: "msedge" });
const failed = [];

/**
 * Whether the last part `selector` finds with `words` in it is wholly in sight, or on which side of its
 * page it lies: 1 under it, -1 over it. Null while there's none, or something is over it.
 */
const lies = (page, selector, words = "") =>
  app(page).evaluate(
    (frame, [what, text]) => {
      const one = [...frame.querySelectorAll(what)]
        .filter(
          (part) =>
            part.textContent.includes(text) &&
            part.checkVisibility() &&
            part.closest("[data-ghost], [inert]") === null,
        )
        .at(-1);
      if (one === undefined) {
        return null;
      }
      const box = one.getBoundingClientRect();
      for (let up = one.parentElement; up !== null; up = up.parentElement) {
        if (up === frame || getComputedStyle(up).overflowY !== "visible") {
          const edge = up.getBoundingClientRect();
          if (box.bottom > edge.bottom + 1) {
            return 1;
          }
          if (box.top < edge.top - 1) {
            return -1;
          }
        }
        if (up === frame) {
          break;
        }
      }
      // The head that stays may lie over it.
      const top = document.elementFromPoint(box.left + box.width / 2, box.top + 2);
      return top !== null && (one.contains(top) || top.contains(one)) ? 0 : -1;
    },
    [selector, words],
  );
const read = (page, selector, words = "") =>
  app(page)
    .locator(selector)
    .filter({ visible: true, hasText: words })
    .last()
    .evaluate((one) => one.innerText.replace(/\s+/g, " ").trim());
/** Whether the bread lies in the offhand, as the page itself says. The move may have to wait for a sale. */
async function untilMoved(page) {
  await app(page)
    .locator(`[data-name="inventory-grid"] ${slot(OFFHAND)}[aria-label^="Bread"]`)
    .filter({ visible: true })
    .waitFor({ timeout: 10_000 });
}
const press = async (page, name) => {
  await app(page)
    .locator(`[data-name="${name}"]`)
    .filter({ visible: true })
    .click({ timeout: 5000 });
  await page.waitForTimeout(450);
};

/** What each option has to open for the bread, and for the chat. */
const OPENS = {
  a: { bread: null, chat: null, closes: false },
  b: { bread: "open-inventory", chat: "open-chat", closes: true },
  c: { bread: "room-inventory", chat: "room-chat", closes: false },
};

/** How far everything around the part is scrolled down. */
const depthOf = (page, selector, words = "") =>
  app(page)
    .locator(selector)
    .filter({ visible: true, hasText: words })
    .last()
    .evaluate((one) => {
      let sum = 0;
      for (let up = one.parentElement; up !== null; up = up.parentElement) {
        // The chat follows its own lines.
        sum += up.matches("ol") ? 0 : up.scrollTop;
      }
      return sum;
    });

const STEP = 40;
/** Turns the wheel at the page's edge until the part is in sight; how far the page went. */
async function scrollTo(page, selector, words) {
  const box = await app(page).locator("main").boundingBox();
  await page.mouse.move(box.x + box.width - 5, box.y + box.height * 0.8);
  if ((await lies(page, selector, words)) === null) {
    throw new Error(`${selector} isn't there`);
  }
  const from = await depthOf(page, selector, words);
  for (let i = 0; i < 100; i += 1) {
    const side = await lies(page, selector, words);
    if (side === 0) {
      return Math.abs((await depthOf(page, selector, words)) - from);
    }
    await page.mouse.wheel(0, side * STEP);
    // The wheel moves the page softly: until it has come to rest.
    await page.waitForTimeout(220);
  }
  throw new Error(`${selector} never comes into sight`);
}

async function byMouse(page, option) {
  const count = { clicks: 0, drags: 0, scrolled: 0 };
  const opens = OPENS[option];
  const answers = [];
  for (const what of [HEALTH, BALANCE]) {
    count.scrolled += await scrollTo(page, what);
    answers.push(await read(page, what));
  }
  if (opens.bread !== null) {
    await press(page, opens.bread);
    count.clicks += 1;
  }
  count.scrolled += await scrollTo(page, slot(BREAD));
  count.scrolled += await scrollTo(page, slot(OFFHAND));
  if ((await lies(page, slot(BREAD))) !== 0) {
    throw new Error("the bread and the offhand aren't in sight together");
  }
  const [from, to] = await Promise.all(
    [BREAD, OFFHAND].map((at) =>
      app(page).locator(slot(at)).filter({ visible: true }).last().boundingBox(),
    ),
  );
  await page.mouse.move(from.x + from.width / 2, from.y + from.height / 2);
  await page.mouse.down();
  await page.mouse.move(to.x + to.width / 2, to.y + to.height / 2, { steps: 15 });
  await page.mouse.up();
  count.drags += 1;
  await untilMoved(page);
  if (opens.closes) {
    await press(page, "close-over");
    count.clicks += 1;
  }
  // On the stage are the chat's last lines alone: once players wrote since, the server's is behind "Chat".
  if (opens.chat !== null && (await lies(page, SAID, SALE)) === null) {
    await press(page, opens.chat);
    count.clicks += 1;
  }
  count.scrolled += await scrollTo(page, SAID, SALE);
  answers.push(await read(page, SAID, SALE));
  return { ...count, answers };
}

async function byKeys(page, option, where) {
  const count = { tabs: 0, others: 0 };
  const answers = [];
  const key = async (name) => {
    await page.keyboard.press(name);
    count[name.endsWith("Tab") ? "tabs" : "others"] += 1;
    await page.waitForTimeout(name.endsWith("Tab") ? 40 : 90);
    const stop = await page.evaluate(`(${focused})()`);
    if (stop !== null && stop.problem !== null && !stop.isPutThere) {
      failed.push(`${where}: “${stop.name}” ${stop.problem}`);
    }
  };
  /** Tab until `isThere` says so. */
  const tabUntil = async (isThere, what) => {
    for (let i = 0; !(await isThere()); i += 1) {
      if (i > 60) {
        throw new Error(`the Tab key never comes to ${what}`);
      }
      await key("Tab");
    }
  };
  const isOn = (selector) => () =>
    page.evaluate((what) => document.activeElement?.closest(what) != null, selector);
  const isSeen = (selector, words) => async () => (await lies(page, selector, words)) === 0;
  // From the bot's page on: what the column has before it is the same in every option.
  await app(page)
    .locator("main")
    .evaluate((one) => {
      one.tabIndex = -1;
      one.focus({ preventScroll: true });
    });
  for (const what of [HEALTH, BALANCE]) {
    await tabUntil(isSeen(what), what);
    answers.push(await read(page, what));
  }
  if (option === "b") {
    await tabUntil(isOn('[data-name="open-inventory"]'), "Inventory");
    await key("Enter");
  } else if (option === "c") {
    await tabUntil(isOn('[data-name="rooms"]'), "the rooms");
    await key("ArrowRight");
  }
  await page.waitForTimeout(400);
  await tabUntil(isOn('[data-name="inventory-grid"] [data-slot-at]'), "the inventory");
  for (const name of [
    "ArrowDown",
    "ArrowDown",
    "ArrowRight",
    "ArrowRight",
    "ArrowRight",
    "Enter",
  ]) {
    await key(name);
  }
  for (const name of ["ArrowUp", "ArrowUp", "ArrowUp", "ArrowRight", "Enter"]) {
    await key(name);
  }
  await untilMoved(page);
  if (option === "b") {
    await key("Escape");
    await page.waitForTimeout(400);
    if ((await lies(page, SAID, SALE)) === null) {
      await tabUntil(isOn('[data-name="open-chat"]'), "Chat");
      await key("Enter");
    }
  } else if (option === "c") {
    for (let i = 0; !(await isOn('[data-name="rooms"]')()); i += 1) {
      if (i > 20) {
        throw new Error("Shift and Tab never come back to the rooms");
      }
      await key("Shift+Tab");
    }
    await key("ArrowRight");
  }
  await page.waitForTimeout(300);
  await tabUntil(isSeen(SAID, SALE), "the server's last line");
  answers.push(await read(page, SAID, SALE));
  return { ...count, answers };
}

/** The task on a fresh page; what went wrong is told, with a picture of how it was then. */
async function run(where, choices, does) {
  const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
  page.on("pageerror", (error) => failed.push(`${where}: ${error.message}`));
  try {
    await load(page, file, { topic: "d4", ...choices });
    await page.waitForTimeout(500);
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
  `# D4's task${isMine ? ", in the user's own file" : ""}`,
  "",
  "| Option | Window | Clicks | Drags | Scrolled | By keys: Tab | By keys: other keys |",
  "|---|---|---|---|---|---|---|",
];
for (const option of asked) {
  for (const [w, t] of WINDOWS) {
    const at = `${NAMES[option]}, ${w === 800 ? "800×600" : "1100×720"}, ${t}`;
    const choices = { o: option, w, t };
    const mouse = await run(`${at}, by mouse`, choices, (page) => byMouse(page, option));
    const keys = await run(`${at}, by keys`, choices, (page) =>
      byKeys(page, option, `${at}, by keys`),
    );
    const [clicks, drags, far] =
      mouse === null
        ? ["not done", "", ""]
        : [mouse.clicks, mouse.drags, `${Math.round(mouse.scrolled)} px`];
    const [tabs, others] = keys === null ? ["not done", ""] : [keys.tabs, keys.others];
    said.push(
      `| ${NAMES[option]} | ${w === 800 ? "800×600" : "1100×720"}, ${t} | ${clicks} | ${drags} | ${far} | ${tabs} | ${others} |`,
    );
  }
}
await browser.close();
said.push(
  "",
  "The keys are counted from the bot's page on: the column before it is the same in every option.",
  "",
  ...(failed.length === 0 ? ["Nothing failed."] : failed.map((one) => `- FAILED ${one}`)),
);
writeFileSync(
  join(OUT, `${["task", ...(isMine ? ["mine"] : []), ...given].join("-")}.md`),
  `${said.join("\n")}\n`,
);
console.log(said.join("\n"));
process.exitCode = failed.length === 0 ? 0 : 1;
