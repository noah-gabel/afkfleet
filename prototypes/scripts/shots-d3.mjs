// Screenshots of the D3 prototype for people who can't run it: what a bot does, said in three ways,
// with the clicks that led to each picture listed in index.md beside them. The first task a friend tries
// ("make this bot sell sweet berries") is one picture per click, and its clicks are counted.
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
/** A picture of what's there now. */
const picture = (name) => ({ name });
/** The page scrolled to where `words` stand. */
const to = (words) => ({ to: words });

/**
 * One way through the app on a fresh page. A step is a button's name to click, or one of the three
 * above. The clicks between two pictures are listed with the second.
 */
async function walk(
  title,
  option,
  { who = "user", width = 800, theme = "light", preset = "on" },
  steps,
) {
  index.push("", `### ${title}`, "");
  const start = `topic=d3&o=${option}&who=${who}&w=${width}&t=${theme}&p=${preset}`;
  index.push(`Opened with \`#${start}\`.`, "");
  const page = await browser.newPage({ viewport: { width: 1240, height: 860 } });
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
      await win.screenshot({ path: join(OUT, name) });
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

/** The clicks of the first task, from the overview; the first one opens the bot's page. */
const SELL = {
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
    picture("set-up"),
  ],
  b: [
    picture("overview"),
    /^AfkBot1/,
    picture("bot"),
    /^Change template/,
    picture("the-templates"),
    /^Sell items/,
    picture("the-form"),
    /^Items/,
    picture("which-items"),
    /^Sweet berries/,
    picture("berries-picked"),
    /^Done/,
    picture("the-form-filled"),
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
    picture("line-with-a-blank"),
    /^Items/,
    picture("which-items"),
    /^Sweet berries/,
    picture("berries-picked"),
    /^Done/,
    picture("set-up"),
  ],
};

/** The clicks that make AfkBot1 pay out to AfkMain, from the bot's page. */
const PAYOUT = {
  a: [/^Pay out$/, /^AfkMain/],
  b: [/^Add$/, /^Pay out/, /^AfkMain/, /^Add/],
  c: [/^Add something/, /^Add: Pay out/, /^Who gets/, /^AfkMain/, /^Done/],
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
  const clicks = await walk("Sell sweet berries", o, {}, [
    ...SELL[o],
    until(/selling…|Selling…/, "while-it-sells"),
    until(/Sold 232 sweet berries/, "sold"),
  ]);
  counted.push(`- ${NAMES[o]}: ${clicks - 1}`);
  await walk("Pay out to AfkMain", o, {}, [
    /^AfkBot1/,
    ...PAYOUT[o],
    picture("set-up"),
    until(/paying out…|Paying out…/, "while-it-pays-out"),
    until(/Paid out .* to AfkMain/, "paid"),
  ]);
  await walk("While the bot is busy", o, {}, [/^BerryBot/, to(PAY[o]), ...BUSY[o]]);
  await walk("Something else and back", o, {}, SWITCH[o]);
  await walk("The payout that hangs", o, {}, [
    /^SpareAlt/,
    picture("stopped"),
    /^Start/,
    until(/paying out…/, "no-answer-yet"),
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

await browser.close();
index.splice(
  1,
  0,
  "",
  "The friend's task, “make this bot sell sweet berries”, in clicks from the bot's page:",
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
