// Does D6's task as a Member, as an Admin and as the Owner: "Your friend invited you. Get a bot online on
// HugoSMP, and then play as it yourself once." By mouse at both sizes, counting the pages one has to do
// something on, the clicks and the fields; and by keyboard alone at both sizes, where every stop of the Tab
// key on the way has to show its focus whole. The friends' file is dark at 800×600 and light at 1100×720, the
// user's own the other way round, so both together have each size in each theme. What isn't the person's own
// doing (the admin's word) is done for them and counts nothing. Nobody invites the Owner: they type their
// server's address and sign in; and once more for the very first time, when their sign-in was just made on the
// host and their 2FA and their recovery codes come first.
//
// Run `pnpm single` first, then from this folder: `node scripts/task-d6.mjs`; with `mine`, in the user's own
// file; with `member`, `admin`, `owner` or `first-time`, only that one. It writes target/shots/d6/task.md
// (`task-mine.md`; with some of them alone their names behind it), and ends with 1 if the task couldn't be
// done somewhere. About three minutes for each of them.
import { existsSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import process from "node:process";
import { app, askedOf, chromium, FILE, focused, load, MINE, OUT as OUT_D2 } from "./edge.mjs";

const OUT = join(OUT_D2, "../d6");
const INVITATION = `You're invited to afkfleet.

1. Download afkfleet_0.4.1_x64-setup.exe from the releases page: https://example.com/afkfleet/releases/latest

Server: https://fleet.example.com
Invite code: afk_iv_DEMO-7Q2M`;
const isMine = process.argv.includes("mine");
const given = process.argv.slice(2).filter((one) => one !== "mine");
const file = isMine ? MINE : FILE;
if (!existsSync(file)) {
  throw new Error(`${file} isn't there: run pnpm ${isMine ? "mine" : "single"} first`);
}

/** Press the part called `press`, the one with `words` in it. */
const press = (name, words = "") => ({ name, words });
/** Type `text` into the field of the part called `into`. */
const type = (into, text) => ({ name: into, words: "", text });
/** Paste `text` into the field of the part called `into`. */
const paste = (into, text) => ({ ...type(into, text), isPasted: true });
const ADMIN = { admin: true };
/** Until the bot is seen online, before anything else is asked. */
const ONLINE = { online: true };
/** The Owner's sign-in was just made on the host: chosen in the bar, as the admin's word is given there. */
const JUST_MADE = { make: "The Owner's first time: their sign-in was just made on the host" };

const PASSWORD = "four words in a row";
/** The six digits, and what they lead to when 2FA is new: they sign the person in too. */
const TO_THE_CODES = [type("six-digits", "246810"), press("saved-them"), press("codes-done")];
const DOOR = [
  press("way-invitation"),
  paste("invitation-field", INVITATION),
  press("connect"),
  type("sign-in-name", "robin"),
  type("sign-in-password", PASSWORD),
  type("sign-in-again", PASSWORD),
  press("make-sign-in"),
  ...TO_THE_CODES,
];
/** To the Owner's six digits: their sign-in was made on the host. */
const TO_LOG_IN = [
  press("way-sign-in"),
  type("invitation-field", "https://fleet.example.com"),
  press("connect"),
  type("sign-in-name", "robin"),
  type("sign-in-password", PASSWORD),
  press("log-in"),
];
/** The guide: how the account is handled, then their Minecraft with its test. The pictures wait. */
const GUIDE = [
  press("next"),
  press("choice-card", "Prism"),
  press("next"),
  press("choice-card", "Survival"),
  press("next"),
  press("test-it"),
  press("done"),
  press("later"),
];
/** In one sitting. After it an admin approves it, and the bot begins by itself. */
const bot = (waits) => [
  press("add-first-bot"),
  press("open-microsoft"),
  press("plays-on-hugo"),
  press("job-choice", "AFK"),
  press("start-it"),
  ...(waits ? [ADMIN] : []),
  ONLINE,
  press("play-as"),
];
/** Who does it, with their role and all they do. */
const TASKS = {
  member: { as: "Member", role: "member", steps: [...DOOR, ...GUIDE, ...bot(true)] },
  admin: { as: "Admin", role: "admin", steps: [...DOOR, ...GUIDE, ...bot(true)] },
  owner: {
    as: "Owner",
    role: "owner",
    steps: [...TO_LOG_IN, type("six-digits", "246810"), ...GUIDE, ...bot(false)],
  },
  "first-time": {
    as: "Owner, the very first time",
    role: "owner",
    steps: [JUST_MADE, ...TO_LOG_IN, ...TO_THE_CODES, ...GUIDE, ...bot(false)],
  },
};
const asked = askedOf(Object.keys(TASKS), given);

mkdirSync(OUT, { recursive: true });
const browser = await chromium.launch({ channel: "msedge" });
const failed = [];

/** What's in front: the sheet that's on top, or the app. */
async function front(page) {
  const sheets = app(page).locator('[role="dialog"]:not([data-ghost] *)');
  const open = await sheets.count();
  return open > 0 ? sheets.nth(open - 1) : app(page);
}
/** What `step` works on, once it's there and can be pressed. */
async function find(page, { name, words }) {
  for (let i = 0; i < 160; i += 1) {
    const scope = await front(page);
    const one = scope
      .locator(`[data-name="${name}"]:not([data-ghost] *)`)
      .filter({ hasText: words, visible: true })
      .first();
    if ((await one.count()) > 0 && (await one.isEnabled())) {
      return one;
    }
    await page.waitForTimeout(250);
  }
  throw new Error(`${name} never came`);
}
/** The page one is on: which sheet, page or screen, and the heading that says what it asks. */
const pageNow = async (page) =>
  (await front(page)).evaluate((scope) => {
    const heads = [...scope.querySelectorAll("h1, h2, h3")]
      .filter((one) => one.closest("[data-ghost]") === null && one.checkVisibility())
      .map((one) => one.textContent);
    // Of a screen only its title counts, of a page or a sheet the step's question too.
    const isStep = scope.matches('[role="dialog"]') || scope.querySelector("main.surface-sheet");
    return heads.slice(0, isStep ? 2 : 1).join(": ");
  });
/** Something out of the bar, without a press there, so the focus stays where the person has it. */
async function make(page, what) {
  const menu = page.locator('[data-slot="make-it-happen"]');
  for (const name of ["Make it happen", what]) {
    await menu.getByRole("button", { name, exact: true }).evaluate((one) => one.click());
  }
}
/** The admin's word. */
async function approve(page) {
  // In a small window the column holds the same words without showing them.
  await app(page)
    .getByText(/waits? for an admin|Waiting for an admin/)
    .filter({ visible: true })
    .first()
    .waitFor({ timeout: 40_000 });
  await make(page, "An admin approves your bot");
}
const online = (page) =>
  app(page)
    .getByText(/^Online$/)
    .filter({ visible: true })
    .first()
    .waitFor({ timeout: 40_000 });
const over = (page) =>
  app(page).getByText("You're playing as").first().waitFor({ timeout: 40_000 });

/** What isn't the person's own doing; false for a step of theirs. */
async function isDoneForThem(page, step) {
  if (step.make !== undefined) {
    await make(page, step.make);
  } else if (step.admin) {
    await approve(page);
  } else if (step.online) {
    await online(page);
  } else {
    return false;
  }
  return true;
}

/** What's pasted comes in as from the clipboard, which stays as it is; the rest is typed, key by key. */
const write = (page, { text, isPasted }) =>
  isPasted
    ? page.evaluate((message) => {
        const clipboardData = new DataTransfer();
        clipboardData.setData("text", message);
        const event = { clipboardData, bubbles: true, cancelable: true };
        const field = document.activeElement;
        if (field.dispatchEvent(new ClipboardEvent("paste", event))) {
          // Nobody took it over: then the browser puts it in.
          document.execCommand("insertText", false, message);
        }
      }, text)
    : page.keyboard.type(text);

async function byMouse(page, steps) {
  const pages = [];
  const count = { clicks: 0, fields: 0 };
  for (const step of steps) {
    if (await isDoneForThem(page, step)) {
      continue;
    }
    const one = await find(page, step);
    const now = await pageNow(page);
    if (pages.at(-1) !== now) {
      pages.push(now);
    }
    if (step.text === undefined) {
      await one.click({ timeout: 5000 });
      count.clicks += 1;
    } else {
      await one
        .locator("input, textarea")
        .or(one.and(page.locator("input, textarea")))
        .first()
        .click();
      await write(page, step);
      count.fields += 1;
    }
    await page.waitForTimeout(350);
  }
  await over(page);
  return { pages, ...count };
}

async function byKeys(page, steps, where) {
  let tabs = 0;
  // The app opens with the focus on nothing; a person's first Tab goes into it, not into the bar over it.
  await app(page).evaluate((one) => {
    one.tabIndex = -1;
    one.focus({ preventScroll: true });
  });
  for (const step of steps) {
    if (await isDoneForThem(page, step)) {
      continue;
    }
    const one = await find(page, step);
    const has = () =>
      one.evaluate(
        (part) => part === document.activeElement || part.contains(document.activeElement),
      );
    for (let i = 0; !(await has()); i += 1) {
      if (i > 90) {
        throw new Error(`the Tab key never comes to ${step.name}`);
      }
      // The way it lies from here, as somebody who sees it would go.
      const isBefore = await one.evaluate(
        (part) =>
          document.activeElement !== document.body &&
          (part.compareDocumentPosition(document.activeElement) &
            Node.DOCUMENT_POSITION_FOLLOWING) !==
            0,
      );
      await page.keyboard.press(isBefore ? "Shift+Tab" : "Tab");
      tabs += 1;
      const stop = await page.evaluate(`(${focused})()`);
      // A key that ends the welcome moves nothing: the page then puts the focus on the greeting, a heading,
      // which stays plain by the app's own rule for one that takes the focus by script (tokens.css).
      if (stop !== null && stop.problem !== null && !stop.isPutThere) {
        failed.push(`${where}: “${stop.name}” ${stop.problem}`);
      }
      if (stop === null && (await page.evaluate("document.activeElement !== document.body"))) {
        throw new Error(`the Tab key leaves the app before ${step.name}`);
      }
    }
    if (step.text !== undefined) {
      await write(page, step);
    } else {
      const box = await one.evaluate(() => document.activeElement.matches('[type="checkbox"]'));
      await page.keyboard.press(box ? "Space" : "Enter");
    }
    await page.waitForTimeout(350);
  }
  await over(page);
  return tabs;
}

/** The task on a fresh page; what went wrong is told, with what's in front then. */
async function run(where, choices, does) {
  const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
  const since = Date.now();
  try {
    await load(page, file, { topic: "d6", who: "new", ...choices });
    const found = await does(page);
    console.log(`${where}: done in ${Math.round((Date.now() - since) / 1000)} s`);
    return found;
  } catch (error) {
    const what = `${where}: ${String(error.message).split("\n")[0]} (on ${await pageNow(page)})`;
    console.log(`FAILED ${what}`);
    failed.push(what);
    await app(page).screenshot({ path: join(OUT, `failed-task-${choices.role}.png`) });
    return null;
  } finally {
    await page.close();
  }
}

const counted = ({ pages, clicks, fields }) =>
  `${pages.length} pages, ${clicks} clicks, ${fields} fields`;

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

const said = [`# D6's task${isMine ? ", in the user's own file" : ""}`, ""];
const named = WINDOWS.map(([w, t]) => `${w === 800 ? "800×600" : "1100×720"}, ${t}`);
said.push(
  `| As | Pages | Clicks | Fields | ${["By mouse", "By keys"].flatMap((by) => named.map((one) => `${by} at ${one}`)).join(" | ")} |`,
);
said.push("|---|---|---|---|---|---|---|---|");
const lists = [];
for (const who of asked) {
  const { as: where, role, steps } = TASKS[who];
  let mouse = null;
  const done = [];
  for (const [w, t] of WINDOWS) {
    const at = `${where}, by mouse at ${w}`;
    const found = await run(at, { role, w, t }, (page) => byMouse(page, steps));
    done.push(found === null ? "not done" : "done");
    if (mouse !== null && found !== null && counted(mouse) !== counted(found)) {
      failed.push(`${at}: ${counted(found)}, but ${counted(mouse)} in the other window`);
    }
    mouse ??= found;
  }
  for (const [w, t] of WINDOWS) {
    const at = `${where}, by keys at ${w}`;
    const tabs = await run(at, { role, w, t }, (page) => byKeys(page, steps, at));
    done.push(tabs === null ? "not done" : `done, ${tabs} × Tab`);
  }
  said.push(
    `| ${where} | ${mouse?.pages.length ?? "not done"} | ${mouse?.clicks ?? ""} | ${mouse?.fields ?? ""} | ${done.join(" | ")} |`,
  );
  lists.push("", `## ${where}`, "", ...(mouse?.pages ?? []).map((one, i) => `${i + 1}. ${one}`));
}
await browser.close();
said.push(
  "",
  "A page is one that asks the person to do something; a field that's typed into is no click.",
);
said.push(
  "",
  ...(failed.length === 0 ? ["Nothing failed."] : failed.map((one) => `- FAILED ${one}`)),
);
writeFileSync(
  join(OUT, `${["task", ...(isMine ? ["mine"] : []), ...given].join("-")}.md`),
  `${[...said, ...lists].join("\n")}\n`,
);
console.log([...said, ...lists].join("\n"));
process.exitCode = failed.length === 0 ? 0 : 1;
