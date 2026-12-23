// Screenshots of the D3 prototype for people who can't run it: what a bot does, said in three ways,
// with the clicks that led to each picture listed in index.md beside them. The task a friend tries first
// ("make this bot sell sweet berries, and pay out every two days") is one picture per click, up to the
// first payout, and its clicks are counted.
//
// Run `pnpm single` first, then from this folder: `node scripts/shots-d3.mjs`. It needs what
// `shots.mjs` needs: the installed Edge, and `pnpm install` once at the repository's root.
// Output: target/shots/d3/ (git ignores target/).
import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const require = createRequire(join(here, "../../apps/desktop/package.json"));
const { chromium } = require("@playwright/test");

const FILE = pathToFileURL(join(here, "../target/afkfleet-prototype.html")).href;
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
  { who = "user", width = 800, theme = "light", preset = "on", more = "" },
  steps,
) {
  index.push("", `### ${title}`, "");
  const start = `topic=d3&o=${option}&who=${who}&w=${width}&t=${theme}&p=${preset}${more}`;
  index.push(`Opened with \`#${start}\`.`, "");
  const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
  const win = page.locator('[data-slot="app-window"]');
  const slug = `${option}-${title.toLowerCase().replace(/[^a-z0-9]+/g, "-")}`;
  let said = [];
  let number = 0;
  let clicks = 0;
  try {
    await page.goto(`${FILE}#${start}`);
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

const NAMES = { a: "Option A, jobs", b: "Option B, templates", c: "Option C, the routine" };

/**
 * The first task, from the overview; the first click opens the bot's page. The bot then sells every few
 * minutes, and pays out every two days.
 */
const TASK = {
  a: [
    picture("overview"),
    /^AfkBot1/,
    picture("bot"),
    /^Change job/,
    picture("the-six-jobs"),
    /^Sell/,
    picture("its-spot"),
    /^Next/,
    picture("which-items"),
    /^Sweet berries/,
    picture("berries-picked"),
    /^Next/,
    picture("how-often"),
    /^Start/,
    picture("it-sells"),
    to("Background tasks"),
    /^Pay out$/,
    picture("payout-on"),
    /^AfkMain/,
    picture("who-gets-it"),
    /^By time/,
    picture("every-day"),
    /^More, Every/,
    picture("every-two-days"),
  ],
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
const NEXT = { a: "Background tasks", b: "Next payout", c: "Pay out to" };

/** The clicks that make AfkBot1 sell, and then pay out to AfkMain above an amount. */
const upTo = (steps, step) =>
  steps.slice(
    0,
    steps.findIndex((one) => String(one) === step),
  );
const ABOVE = {
  a: [...upTo(TASK.a, "/^By time/"), /^Above an amount/],
  b: [...upTo(TASK.b, "/^By time/"), /^Above an amount/, /^AfkMain/, /^Start/],
  c: [...upTo(TASK.c, "/^By time/"), /^By balance/, /^Done/],
};

/** The second way to do something else and back, to see that no setting is lost. */
const SWITCH = {
  a: [
    /^BerryBot/,
    /^Change job/,
    /^AFK/,
    picture("afk-is-known"),
    /^Start/,
    picture("afk"),
    /^Change job/,
    /^Sell/,
    picture("as-it-was"),
    /^Start/,
    picture("sells-again"),
  ],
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
  a: [/^Pay out now/, /^Check balance/, picture("waits"), /^Check balance/, picture("refused")],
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
const PAY = { a: "Quick actions", b: "Quick actions", c: "Pay out to" };
const AUCTION = {
  a: [
    /^Change job/,
    /^Auction/,
    /^Pick items/,
    /^Sweet berries/,
    /^Bread/,
    /^Done/,
    picture("prices"),
  ],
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

const counted = [];
for (const o of ["a", "b", "c"]) {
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
    { a: /^Change job/, b: /^Change template/, c: /^Add something/ }[o],
    picture("what-is-offered"),
  ]);
  await walk("A server without a preset", o, { who: "admin", width: 1100 }, [
    /^Miner_2/,
    picture("miner"),
    { a: /^Change job/, b: /^Change template/, c: /^Add something/ }[o],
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

index.push("", "## The prototype's own bar");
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
