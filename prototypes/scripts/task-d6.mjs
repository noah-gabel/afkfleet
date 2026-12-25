// Does D6's task in each option, as a Member and as the Owner: "Your friend invited you. Get a bot online on
// HugoSMP, and then play as it yourself once." Once by mouse, counting the pages one has to do something on,
// the clicks and the fields; and by keyboard alone at both sizes, where every stop of the Tab key on the way
// has to show its focus whole. What isn't the person's own doing (the admin's word) is done for them and
// counts nothing.
//
// Run `pnpm single` first, then from this folder: `node scripts/task-d6.mjs`; with `mine`, in the user's own
// file; with `a`, `b` or `c`, only that option. It writes target/shots/d6/task.md, unless it's asked for some
// options alone, and ends with 1 if the task couldn't be done somewhere. About five minutes.
import { existsSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import process from "node:process";
import { app, askedOf, chromium, FILE, focused, load, MINE, OUT as OUT_D2 } from "./edge.mjs";

const OUT = join(OUT_D2, "../d6");
const INVITATION =
  "You're invited to my afkfleet. Server: https://fleet.example.com · Code: afk_iv_DEMO-7Q2M (works once, until 31 Dec)";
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
const ADMIN = { admin: true };

const DOOR = [
  type("invitation-field", INVITATION),
  press("connect"),
  type("sign-in-name", "robin"),
  type("sign-in-password", "four words in a row"),
  press("make-sign-in"),
  type("six-digits", "246810"),
  press("saved-them"),
  press("codes-done"),
];
const bot = (isMember) => [
  press("get-code"),
  press("open-microsoft"),
  ...(isMember ? [ADMIN, press("go-on")] : []),
  press("plays-on-hugo"),
  press("job-choice", "AFK"),
  press("start-it"),
];
const PRISM = [
  press("choice-card", "Prism"),
  press("next"),
  press("shortcut-drop"),
  press("next"),
  press("test-it"),
];
/** What a person does in each option, the way the option itself leads. */
const TASKS = {
  a: (isMember) => [
    ...DOOR,
    ...bot(isMember),
    ...PRISM,
    press("done"),
    press("later"),
    press("open-app"),
    press("play-as"),
  ],
  b: (isMember) => [
    ...DOOR,
    { role: "button", name: /^Add a bot/, within: "getting-started" },
    ...bot(isMember),
    press("bot-row"),
    press("play-as"),
    ...PRISM,
  ],
  c: (isMember) => [...DOOR, press("add-first-bot"), ...bot(isMember), press("play-as"), ...PRISM],
};
const OPTIONS = { a: "A, one guide", b: "B, a list", c: "C, when needed" };
const asked = askedOf(Object.keys(OPTIONS), given);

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
async function find(page, { role, name, words, within }) {
  for (let i = 0; i < 160; i += 1) {
    const scope = await front(page);
    const one = (
      role === undefined
        ? scope.locator(`[data-name="${name}"]:not([data-ghost] *)`).filter({ hasText: words })
        : scope.locator(`[data-name="${within}"]`).getByRole(role, { name })
    )
      .filter({ visible: true })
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
/** The admin's word, given in the bar; the focus stays where the person has it. */
async function approve(page) {
  await app(page).getByText("waits for an admin").first().waitFor({ timeout: 40_000 });
  await page.evaluate(() => {
    window.had = document.activeElement;
  });
  const menu = page.locator('[data-slot="make-it-happen"]');
  await menu.getByRole("button", { name: "Make it happen" }).click();
  await menu.getByRole("button", { name: "An admin approves your bot", exact: true }).click();
  await page.evaluate(() => window.had?.focus({ preventScroll: true }));
}
const over = (page) =>
  app(page).getByText("You're playing as").first().waitFor({ timeout: 40_000 });

/** The invitation is pasted; the rest is typed, key by key. */
const write = (page, { name, text }) =>
  name === "invitation-field" ? page.keyboard.insertText(text) : page.keyboard.type(text);

async function byMouse(page, steps) {
  const pages = [];
  const count = { clicks: 0, fields: 0 };
  for (const step of steps) {
    if (step.admin) {
      await approve(page);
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
    if (step.admin) {
      await approve(page);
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
      if (stop !== null && stop.problem !== null) {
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
    await app(page).screenshot({ path: join(OUT, `failed-task-${choices.o}.png`) });
    return null;
  } finally {
    await page.close();
  }
}

const said = [`# D6's task${isMine ? ", in the user's own file" : ""}`, ""];
said.push("| Option | As | Pages | Clicks | Fields | By keys at 800×600 | By keys at 1100×720 |");
said.push("|---|---|---|---|---|---|---|");
const lists = [];
for (const o of asked) {
  const option = OPTIONS[o];
  for (const role of ["member", "owner"]) {
    const steps = TASKS[o](role === "member");
    const where = `${option}, ${role}`;
    const mouse = await run(`${where}, by mouse`, { o, role, w: 1100, t: "light" }, (page) =>
      byMouse(page, steps),
    );
    const keys = [];
    for (const [w, t] of [
      [800, "dark"],
      [1100, "light"],
    ]) {
      const at = `${where}, by keys at ${w}`;
      const tabs = await run(at, { o, role, w, t }, (page) => byKeys(page, steps, at));
      keys.push(tabs === null ? "not done" : `done, ${tabs} × Tab`);
    }
    said.push(
      `| ${option} | ${role} | ${mouse?.pages.length ?? "not done"} | ${mouse?.clicks ?? ""} | ${mouse?.fields ?? ""} | ${keys.join(" | ")} |`,
    );
    lists.push("", `## ${where}`, "", ...(mouse?.pages ?? []).map((one, i) => `${i + 1}. ${one}`));
  }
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
if (given.length === 0) {
  writeFileSync(
    join(OUT, `task${isMine ? "-mine" : ""}.md`),
    `${[...said, ...lists].join("\n")}\n`,
  );
}
console.log([...said, ...lists].join("\n"));
process.exitCode = failed.length === 0 ? 0 : 1;
