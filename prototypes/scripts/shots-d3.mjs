// Screenshots of the D3 prototype for people who can't run it, with the clicks that led to each picture
// listed in index.md beside them. Option A, the jobs the user decided on, step by step: a schedule set
// with the wheels, the payout it brings, the one that was missed, and what else only happens now and
// then. Options B and C as they were compared. The task a friend tries first ("make this bot sell sweet
// berries, and pay out every two days") is one picture per click, and its clicks are counted.
//
// Run `pnpm single` first, then from this folder: `node scripts/shots-d3.mjs`. It needs what
// `shots.mjs` needs: the installed Edge, and `pnpm install` once at the repository's root. Letters of
// options (`a`, `b`, `c`) picture only those. Where the user's own file is there too (`pnpm mine`), it
// also pictures option A in Mojang's textures; those are named `…-mine-…` and are the user's alone.
// Output: target/shots/d3/ (git ignores target/).
import { existsSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const require = createRequire(join(here, "../../apps/desktop/package.json"));
const { chromium } = require("@playwright/test");

const FILES = {
  friends: pathToFileURL(join(here, "../target/afkfleet-prototype.html")).href,
  mine: join(here, "../target/afkfleet-prototype-mine.html"),
};
const asked = process.argv.slice(2).filter((one) => ["a", "b", "c"].includes(one));
const OPTIONS = asked.length === 0 ? ["a", "b", "c"] : asked;
const OUT = join(here, "../target/shots/d3");
rmSync(OUT, { recursive: true, force: true });
mkdirSync(OUT, { recursive: true });

const browser = await chromium.launch({ channel: "msedge" });
const index = ["# The D3 prototype's screenshots", ""];
const failed = [];
let taken = 0;

/** Until the app says `words` somewhere, such as the turn that's meant to be in the picture. */
const until = (words, name) => ({ until: words, name });
/** Where the walk must not be: a payout that came before its time. */
const never = (words) => ({ never: words });
/** A picture of what's there now. */
const picture = (name) => ({ name });
/** The page scrolled to where `words` stand. */
const to = (words) => ({ to: words });
/** A click on a button of the prototype's bar or tuning panel. It isn't one of the app's clicks. */
const frame = (button) => ({ frame: button });
/** Something out of the bar's "Make it happen". */
const make = (what) => ({ make: what });
/** `text` typed into the field called `field`, and Enter. */
const type = (field, text) => ({ field, text });
/** The wheel called `wheel` dragged by `rows`, up for a later time, as a hand would. */
const drag = (wheel, rows) => ({ wheel, rows });
/** What was copied before, pasted into the field called `field`; the last error, where nothing was. */
const pasted = (field) => ({ pasted: field });
/** Keys, wherever the focus is. */
const keys = (...pressed) => ({ keys: pressed });
/** The part called `part` scrolled into sight. */
const show = (part) => ({ show: part });
/** The pointer over the part called `part`, as the Names switch shows it. */
const over = (part) => ({ over: part });
/** A picture of the whole page, the bar and the panel included. */
const wholePage = (name) => ({ name, page: true });

/**
 * One way through the app on a fresh page. A step is a button's name to click, or one of those
 * above. The clicks between two pictures are listed with the second.
 */
async function walk(
  title,
  option,
  { who = "user", width = 800, theme = "light", preset = "on", more = "", kind = "friends" },
  steps,
) {
  index.push("", `### ${title}`, "");
  const start = `topic=d3&o=${option}&who=${who}&w=${width}&t=${theme}&p=${preset}${more}`;
  index.push(`Opened with \`#${start}\`.`, "");
  const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
  if (kind === "friends") {
    await page.context().grantPermissions(["clipboard-read", "clipboard-write"]);
  }
  const win = page.locator('[data-slot="app-window"]');
  const slug = `${option}-${kind === "mine" ? "mine-" : ""}${title.toLowerCase().replace(/[^a-z0-9]+/g, "-")}`;
  let said = [];
  let number = 0;
  let clicks = 0;
  try {
    await page.goto(`${kind === "mine" ? pathToFileURL(FILES.mine).href : FILES.friends}#${start}`);
    for (const step of steps) {
      if (step instanceof RegExp) {
        const sheets = win.getByRole("dialog");
        const open = await sheets.count();
        const top = open > 0 ? sheets.nth(open - 1) : win;
        const button = top
          .getByRole("button", { name: step })
          .or(top.getByRole("switch", { name: step }))
          .filter({ visible: true })
          .first();
        said.push(
          await button.evaluate(
            (el) => el.getAttribute("aria-label") ?? el.innerText.split("\n")[0],
            undefined,
            { timeout: 4000 },
          ),
        );
        await button.click({ timeout: 4000 });
        clicks += 1;
        await page.waitForTimeout(300);
        continue;
      }
      if (step.to !== undefined) {
        await win.getByText(step.to).first().scrollIntoViewIfNeeded({ timeout: 4000 });
        continue;
      }
      if (step.frame !== undefined) {
        await page.getByRole("button", { name: step.frame, exact: true }).click({ timeout: 4000 });
        said.push(`${step.frame} (in the bar)`);
        await page.waitForTimeout(300);
        continue;
      }
      if (step.make !== undefined) {
        const menu = page.locator('[data-slot="make-it-happen"]');
        await menu.getByRole("button", { name: "Make it happen" }).click({ timeout: 4000 });
        await menu.getByRole("button", { name: step.make }).click({ timeout: 4000 });
        said.push(`Make it happen: ${step.make} (in the bar)`);
        await page.waitForTimeout(500);
        continue;
      }
      if (step.field !== undefined) {
        const field = win.getByLabel(step.field, { exact: true }).filter({ visible: true }).last();
        await field.fill(step.text, { timeout: 4000 });
        await page.keyboard.press("Enter");
        said.push(`${step.text} typed into ${step.field}`);
        await page.waitForTimeout(300);
        continue;
      }
      if (step.pasted !== undefined) {
        const said1 = await win.getByText(/The last one: F-/).innerText({ timeout: 4000 });
        const id = /F-[0-9A-F]{3}-[0-9A-F]{3}/.exec(said1)?.[0] ?? "";
        await win.getByLabel(step.pasted).fill(`Wed 23 Dec, 14:33, ${id}`);
        said.push("the copied line pasted");
        await page.waitForTimeout(300);
        continue;
      }
      if (step.wheel !== undefined) {
        const wheel = win.getByRole("spinbutton", { name: step.wheel, exact: true });
        await wheel.scrollIntoViewIfNeeded({ timeout: 4000 });
        await page.waitForTimeout(300);
        const box = await wheel.boundingBox();
        const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
        await page.mouse.move(x, y);
        await page.mouse.down();
        await page.mouse.move(x, y - step.rows * 30, { steps: 12 });
        // Held for a moment, so it isn't thrown.
        await page.waitForTimeout(150);
        await page.mouse.up();
        said.push(`${step.wheel} dragged by ${step.rows}`);
        await page.waitForTimeout(900);
        continue;
      }
      if (step.keys !== undefined) {
        for (const key of step.keys) {
          await page.keyboard.press(key);
        }
        said.push(`keys: ${step.keys.join(" ")}`);
        await page.waitForTimeout(1_200);
        continue;
      }
      if (step.show !== undefined) {
        const part = win.locator(`[data-name="${step.show}"]`).first();
        await part.scrollIntoViewIfNeeded({ timeout: 4000 });
        await page.waitForTimeout(200);
        continue;
      }
      if (step.never !== undefined) {
        if ((await win.getByText(step.never).count()) > 0) {
          throw new Error(`the app says ${step.never}, too early`);
        }
        continue;
      }
      if (step.over !== undefined) {
        await win.locator(`[data-name="${step.over}"]`).first().hover({ timeout: 4000 });
        continue;
      }
      if (step.until !== undefined) {
        await win
          .getByText(step.until)
          .filter({ visible: true })
          .first()
          .waitFor({ timeout: 40_000 });
      }
      await page.waitForTimeout(150);
      number += 1;
      const name = `${slug}-${String(number).padStart(2, "0")}-${step.name}.png`;
      await (step.page === true ? page : win).screenshot({ path: join(OUT, name) });
      taken += 1;
      const way = said.map((one) => `"${one.trim()}"`).join(" → ");
      index.push(
        `${number}. \`${name}\`: ${way === "" ? (step.until === undefined ? "as it is" : "waited") : way}`,
      );
      said = [];
    }
  } catch (error) {
    failed.push(`${title}, option ${option}: ${String(error.message).split("\n")[0]}`);
  }
  await page.close();
  return clicks;
}

const NAMES = {
  a: "Option A, jobs: what the user decided on",
  b: "Option B, templates",
  c: "Option C, the routine",
};

/**
 * The first task, from the overview; the first click opens the bot's page. The bot then sells every few
 * minutes, and pays out every two days.
 */
const TASK = {
  b: [
    picture("overview"),
    /^AfkBot1/,
    picture("bot"),
    /^Change template/,
    picture("the-templates"),
    /^Farm and sell/,
    picture("the-form"),
    /^What to sell/,
    picture("which-items"),
    /^Sweet berries/,
    picture("berries-picked"),
    /^Done/,
    picture("items-filled"),
    /^By time/,
    picture("by-time"),
    /^AfkMain/,
    picture("who-gets-it"),
    /^More, Pay out every/,
    picture("every-two-days"),
    /^Start/,
    picture("set-up"),
  ],
  c: [
    picture("overview"),
    /^AfkBot1/,
    picture("bot"),
    /^Add something/,
    picture("the-lines"),
    /^Add: Sell/,
    picture("sell-with-a-blank"),
    /^Items/,
    picture("which-items"),
    /^Sweet berries/,
    picture("berries-picked"),
    /^Done/,
    picture("it-sells"),
    /^Add something/,
    picture("the-lines-again"),
    /^Add: Pay out/,
    picture("payout-with-a-blank"),
    /^Who gets/,
    picture("who-gets-it"),
    /^AfkMain/,
    /^Done/,
    picture("payout-filled"),
    /^When: not/,
    picture("when"),
    /^By time/,
    picture("every-day"),
    /^More/,
    picture("every-two-days"),
    /^Done/,
    picture("set-up"),
  ],
};

/** Where the payout stands on the bot's page, and what says when it comes next. */
const NEXT = { b: "Next payout", c: "Pay out to" };

/** The clicks that make AfkBot1 sell, and then pay out to AfkMain above an amount. */
const upTo = (steps, step) =>
  steps.slice(
    0,
    steps.findIndex((one) => String(one) === step),
  );
const ABOVE = {
  b: [...upTo(TASK.b, "/^By time/"), /^Above an amount/, /^AfkMain/, /^Start/],
  c: [...upTo(TASK.c, "/^By time/"), /^By balance/, /^Done/],
};

/** The second way to do something else and back, to see that no setting is lost. */
const SWITCH = {
  b: [
    /^BerryBot/,
    /^Change template/,
    /^Stay online/,
    /^Start/,
    picture("stays-online"),
    /^Change template/,
    /^Farm and sell/,
    picture("as-it-was"),
    /^Start/,
    picture("sells-again"),
  ],
  c: [
    /^BerryBot/,
    /^What it does/,
    picture("the-choices"),
    /^Stand still/,
    picture("stands-still"),
    /^What it does/,
    /^Hold right-click/,
    picture("farms-again"),
  ],
};

/** Three clicks on something while the bot is busy: the second waits, the third is refused. */
const BUSY = {
  b: [/^Pay out now/, /^Check balance/, picture("waits"), /^Check balance/, picture("refused")],
  c: [
    /^Do it now: Pay out/,
    /^Do it now: Sell/,
    picture("waits"),
    /^Do it now: Sell/,
    picture("refused"),
  ],
};
/** Where the payout of BerryBot stands. */
const PAY = { b: "Quick actions", c: "Pay out to" };
const AUCTION = {
  b: [
    /^Change template/,
    /^Auction lister/,
    /^Pick items/,
    /^Sweet berries/,
    /^Bread/,
    /^Done/,
    picture("prices"),
  ],
  c: [
    /^Add something/,
    /^Add: List/,
    /^Items/,
    /^Pick items/,
    /^Sweet berries/,
    /^Bread/,
    /^Done/,
    picture("prices"),
    /^Done/,
    picture("line"),
  ],
};

/** The first task in option A: the first click opens the bot's page. */
const SELLS = [
  /^AfkBot1/,
  picture("bot"),
  /^Change job/,
  picture("the-six-jobs"),
  /^Sell/,
  picture("which-items"),
  /^Sweet berries/,
  picture("berries-picked"),
  /^Next/,
  picture("how-it-goes-about-it"),
  /^Start/,
  picture("it-sells"),
];
const PAYS = [
  show("background-tasks"),
  /^Pay out$/,
  picture("payout-on"),
  type("To", "AfkMain"),
  /^On a schedule/,
  /^Every … days/,
  show("time-picker"),
  picture("every-two-days"),
];
/** What BerryBot needs for a payout every day at 18:00. */
const DAILY = [/^BerryBot/, show("background-tasks"), /^Settings of Pay out/, /^On a schedule/];

/** Option A, step by step. Says how many clicks the first task took. */
async function jobs(kind) {
  const as = (more = {}) => ({ kind, ...more });
  const clicks = await walk("Sell sweet berries, pay out every two days", "a", as(), [
    picture("overview"),
    ...SELLS,
    ...PAYS,
    show("next-line"),
    picture("in-plain-words"),
    show("job-card"),
    until(/last sale/, "sold"),
    show("task-state"),
    frame("Skip to the next payout"),
    never(/Paid out/),
    show("task-state"),
    picture("just-before-it"),
    until(/Paid out .*: its schedule is every 2 days at 18:00/, "paid-out"),
    never(/it had more than/),
    show("timeline"),
    picture("an-hour-is-one-line"),
  ]);
  await walk("The time, with the wheels", "a", as({ width: 1100 }), [
    ...DAILY,
    show("time-picker"),
    picture("at-18-00"),
    drag("Hour", 3),
    picture("hour-dragged"),
    keys("ArrowUp"),
    picture("one-more-with-a-key"),
    keys("0", "8", "3", "0"),
    show("next-line"),
    picture("0830-typed"),
    /^Chosen days/,
    show("next-line"),
    picture("chosen-days"),
    /^Mon$/,
    show("next-line"),
    picture("monday-and-friday"),
    drag("Minute", -2),
    show("next-line"),
    picture("round-past-the-hour"),
    type("Time zone", "Tokyo"),
    show("next-line"),
    picture("in-tokyo"),
  ]);
  await walk("The payout that was missed", "a", as({ width: 1100 }), [
    ...DAILY,
    /^Settings of Pay out/,
    make("Stop it over a due payout"),
    show("job-card"),
    picture("was-due"),
    /^Start BerryBot/,
    until(/Paid out .*: it was due while the bot was off/, "paid-once"),
    show("timeline"),
    picture("timeline"),
  ]);
  await walk("From an amount", "a", as(), [
    /^BerryBot/,
    show("background-tasks"),
    picture("how-far-it-is"),
    frame("Skip to the next payout"),
    until(/Paid out .*: it had more than 300M/, "paid-out"),
  ]);
  await walk("Mine and AFK have no payout", "a", as({ width: 1100 }), [
    /^AfkBot1/,
    picture("afk"),
    /^Change job/,
    /^Mine/,
    picture("which-blocks"),
    /^Next/,
    picture("the-block-it-looks-at"),
    /^Start/,
    until(/Mining stone/, "mine"),
  ]);
  await walk("Another job and back", "a", as(), [
    /^BerryBot/,
    show("background-tasks"),
    picture("before"),
    /^Change job/,
    /^AFK/,
    picture("afk"),
    /^Change job/,
    picture("what-was-set-up-before"),
    /^Sell/,
    picture("as-you-left-it"),
    /^Start/,
    show("background-tasks"),
    picture("switched-as-before"),
  ]);
  await walk("Off its spot and back", "a", as({ width: 1100 }), [
    /^BerryBot/,
    picture("on-its-spot"),
    make("Move it off its spot"),
    picture("off-its-spot"),
    make("Put it back"),
    until(/Back on its spot, goes on in/, "back"),
    until(/^Farming/, "goes-on"),
    make("The server restarts"),
    picture("in-the-lobby"),
  ]);
  await walk("A shared bot, with Control", "a", as({ who: "admin", width: 1100 }), [
    /^Miner_2/,
    picture("miner"),
    show("background-tasks"),
    /^Settings of Pay out/,
    show("quick-actions"),
    picture("set-by-its-owner"),
    /^What it sent and read/,
    picture("without-who-and-how-much"),
  ]);
  await walk(
    "A shared bot, with Manage",
    "a",
    as({ who: "admin", width: 1100, more: "&right=manage" }),
    [
      /^Miner_2/,
      picture("miner"),
      show("background-tasks"),
      /^Settings of Pay out/,
      show("quick-actions"),
      picture("everything"),
      frame("Skip to the next payout"),
      until(/Paid out \S+ at 20:00: its schedule/, "paid-out"),
      /^What it sent and read/,
      picture("who-and-how-much"),
    ],
  );
  await walk("What it sent and read", "a", as({ width: 1100 }), [
    /^BerryBot/,
    show("timeline"),
    /^What it sent and read/,
    picture("grouped"),
    /\/sell/,
    picture("opened"),
  ]);
  await walk("The chat's sales", "a", as({ width: 1100 }), [
    /^BerryBot/,
    show("chat"),
    picture("one-line"),
    /^You sold/,
    picture("one-by-one"),
  ]);
  await walk("A fault in the job", "a", as({ width: 1100 }), [
    /^BerryBot/,
    make("A fault in its job"),
    picture("one-sentence"),
    /^Copy the time/,
    picture("copied"),
  ]);
  await walk("The admin looks an error up", "a", as({ who: "admin", width: 1100 }), [
    /^BerryBot/,
    make("A fault in its job"),
    /^Look it up/,
    picture("in-the-workshop"),
    pasted("Somebody whose job stopped can copy its error ID for you. Paste it here:"),
    picture("found"),
  ]);
  await walk("What else can go wrong", "a", as(), [
    /^BerryBot/,
    make("No sale for 5 minutes"),
    until(/No sale for 5 minutes/, "no-sale"),
    make("It sells again"),
    make("The server doesn't answer a payout"),
    until(/didn't answer \/balance in time/, "no-answer"),
    make("A kick"),
    until(/Goes on as soon as/, "kicked"),
  ]);
  await walk("Items at auction, at a time", "a", as(), [
    /^AfkBot1/,
    /^Change job/,
    /^Auction/,
    /^Pick items/,
    /^Sweet berries/,
    /^Bread/,
    /^Done/,
    picture("prices"),
    /^Next/,
    /^Every day at a time/,
    show("time-picker"),
    picture("the-same-wheels"),
    /^Start/,
    picture("lists-next"),
  ]);
  await walk("While the bot is busy", "a", as(), [
    /^BerryBot/,
    show("quick-actions"),
    /^Pay out now/,
    /^Check balance/,
    picture("waits"),
    /^Check balance/,
    picture("refused"),
  ]);
  await walk("Set up like BerryBot", "a", as(), [
    /^AfkBot1/,
    /^Set up like/,
    picture("which-bot"),
    /BerryBot/,
    picture("set-up"),
  ]);
  await walk("The preset off", "a", as({ preset: "off" }), [
    /^BerryBot/,
    picture("what-runs-goes-on"),
    /^AfkBot1/,
    /^Change job/,
    picture("what-is-offered"),
  ]);
  await walk("The Workshop", "a", as({ who: "admin", width: 1100 }), [
    /^Workshop/,
    picture("list"),
    /^How a script becomes/,
    picture("example"),
  ]);
  await walk("The three looks", "a", as({ width: 1100, more: "&look=1" }), [
    ...DAILY,
    show("time-picker"),
    picture("graphite"),
    frame("3 · Quiet"),
    show("time-picker"),
    picture("quiet"),
  ]);
  await walk("Dark", "a", as({ theme: "dark" }), [
    picture("overview"),
    ...DAILY,
    show("time-picker"),
    picture("the-wheels"),
    make("Move it off its spot"),
    show("job-card"),
    picture("off-its-spot"),
  ]);
  return clicks - 1;
}

const counted = [];
if (OPTIONS.includes("a")) {
  index.push("", `## ${NAMES.a}`);
  counted.push(`- ${NAMES.a}: ${await jobs("friends")}`);
}
for (const o of OPTIONS.filter((one) => one !== "a")) {
  index.push("", `## ${NAMES[o]}`);
  const clicks = await walk("Sell sweet berries, pay out every two days", o, {}, [
    ...TASK[o],
    until(/Sold [\d.]+ sweet berries/, "sold"),
    to(NEXT[o]),
    picture("waits-two-days"),
    frame("Skip a day"),
    never(/were over|it had more than/),
    to(NEXT[o]),
    picture("a-day-later"),
    frame("Skip a day"),
    until(/Paid out .* to AfkMain: 2 days were over/, "paid-out"),
    never(/it had more than/),
    to(NEXT[o]),
    picture("waits-again"),
  ]);
  counted.push(`- ${NAMES[o]}: ${clicks - 1}`);
  await walk("Pay out above an amount", o, {}, [
    // The same clicks up to the choice, so only what's new is in the pictures.
    ...ABOVE[o].filter((step) => step instanceof RegExp),
    never(/it had more than/),
    to(NEXT[o]),
    picture("set-up"),
    frame("Skip a day"),
    until(/Paid out .* to AfkMain: it had more than 10M/, "paid-out"),
    never(/were over/),
    to(NEXT[o]),
    picture("why"),
  ]);
  await walk("Nobody set up a payout", o, {}, [
    /^AfkBot1/,
    frame("Skip a day"),
    frame("Skip a day"),
    never(/were over|it had more than/),
    to("Inventory"),
    picture("two-days-later"),
  ]);
  await walk("While the bot is busy", o, {}, [/^BerryBot/, to(PAY[o]), ...BUSY[o]]);
  await walk("Something else and back", o, {}, SWITCH[o]);
  await walk("The payout that hangs", o, {}, [
    /^SpareAlt/,
    picture("stopped"),
    /^Start/,
    until(/[Pp]aying out, as/, "no-answer-yet"),
    until(/didn't answer \/balance in time/, "tried-again-later"),
  ]);
  await walk("Set up like BerryBot", o, {}, [
    /^AfkBot1/,
    /^Set up like/,
    picture("which-bot"),
    /BerryBot/,
    picture("set-up"),
  ]);
  await walk("Items at auction", o, {}, [/^AfkBot1/, ...AUCTION[o]]);
  await walk("The preset off", o, { preset: "off" }, [
    /^BerryBot/,
    picture("what-runs-goes-on"),
    to("Inventory"),
    picture("further-down"),
    /^Open Servers/,
    picture("servers"),
  ]);
  await walk("The preset off, a plain bot", o, { preset: "off" }, [
    /^AfkBot1/,
    { b: /^Change template/, c: /^Add something/ }[o],
    picture("what-is-offered"),
  ]);
  await walk("A server without a preset", o, { who: "admin", width: 1100 }, [
    /^Miner_2/,
    picture("miner"),
    { b: /^Change template/, c: /^Add something/ }[o],
    picture("what-is-offered"),
  ]);
  await walk("The Workshop", o, { who: "admin", width: 1100 }, [
    /^Workshop/,
    picture("list"),
    /^How a script becomes/,
    picture("example"),
  ]);
  await walk("A problem, for the admin", o, { who: "admin", width: 1100 }, [
    /^SpareAlt/,
    /^Start/,
    until("Open in the Workshop", "open-in-the-workshop"),
  ]);
  await walk("The bot's page, 1100×720", o, { width: 1100 }, [
    picture("overview"),
    /^BerryBot/,
    picture("berrybot"),
    /^SpareAlt/,
    picture("sparealt"),
  ]);
  await walk("Dark", o, { theme: "dark" }, [
    picture("overview"),
    /^BerryBot/,
    picture("berrybot"),
    /^Show the bots' names/,
    picture("names-shown"),
  ]);
}

if (OPTIONS.includes("a") && existsSync(FILES.mine)) {
  index.push("", "## Option A in Mojang's textures: the user's own, never passed on");
  await jobs("mine");
}

index.push("", "## The prototype's own bar");
await walk("What can be made to happen", "a", { width: 1100 }, [
  /^BerryBot/,
  frame("Make it happen"),
  wholePage("the-menu"),
]);
await walk("The tuning panel", "c", { width: 1100, more: "&panel=open" }, [
  /^BerryBot/,
  wholePage("as-designed"),
]);
await walk(
  "The tuning panel, tuned",
  "c",
  { width: 1100, more: "&panel=open&tune=spacing:1.2,hue:150,tint:warm,radius:12,bounce:0.4" },
  [/^BerryBot/, wholePage("green-warm-and-round")],
);
await walk("The names", "c", { width: 1100 }, [
  /^BerryBot/,
  frame("Names"),
  over("line-blank"),
  wholePage("a-part-and-its-name"),
]);

await browser.close();
index.splice(
  1,
  0,
  "",
  "The friend's task, “make this bot sell sweet berries, and pay out every two days”, in clicks from the bot's page:",
  "",
  ...counted,
);
if (failed.length > 0) {
  index.push("", "## Not taken", "", ...failed.map((line) => `- ${line}`));
}
writeFileSync(join(OUT, "index.md"), `${index.join("\n").replace(/\n{3,}/g, "\n\n")}\n`);
console.log(`${taken} pictures in ${OUT}`);
console.log(counted.join("\n"));
for (const line of failed) {
  console.log("not taken:", line);
}
process.exitCode = failed.length > 0 ? 1 : 0;
