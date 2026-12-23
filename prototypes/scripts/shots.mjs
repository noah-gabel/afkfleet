// Screenshots of the D1 prototype for people who can't run it (reviewers, a chat message):
// every option as every person, at both window sizes, with the clicks that led to each
// picture listed in index.md beside them.
//
// Run `pnpm single` first, then from this folder: `node scripts/shots.mjs`. It opens the one
// HTML file from the disk in the installed Edge. Playwright isn't a package of this project:
// it's borrowed from apps/desktop, so the repository's root needs `pnpm install` once.
// Output: target/shots/d1/ (git ignores target/).
import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const require = createRequire(join(here, "../../apps/desktop/package.json"));
const { chromium } = require("@playwright/test");

const FILE = pathToFileURL(join(here, "../target/afkfleet-prototype.html")).href;
const OUT = join(here, "../target/shots/d1");
rmSync(OUT, { recursive: true, force: true });
mkdirSync(OUT, { recursive: true });

const browser = await chromium.launch({ channel: "msedge" });
const index = ["# The D1 prototype's screenshots", ""];
const failed = [];

/** How each option reaches a screen: the buttons to click, in order. */
const WAY = {
  a: {
    bot: (name) => [new RegExp(`^${name}`)],
    accounts: [/^Accounts/],
    servers: [/^Servers/],
    profile: (who) => [new RegExp(`^${who}`), /^Profile/],
    workshop: [/^Workshop/],
    people: [/^Admin/, /^People/],
    agents: [/^Admin/, /^Agents/],
    audit: [/^Admin/, /^Audit log/],
  },
  b: {
    bot: (name) => [new RegExp(`^${name}`)],
    accounts: [/^Settings/, /^Accounts/],
    servers: [/^Settings/, /^Servers/],
    profile: () => [/^Settings/, /^Profile/],
    workshop: [/^Settings/, /^Workshop/],
    people: [/^Settings/, /^Admin/, /^People/],
    agents: [/^Settings/, /^Admin/, /^Agents/],
    audit: [/^Settings/, /^Admin/, /^Audit log/],
  },
  c: {
    bot: (name) => [new RegExp(`^${name}`)],
    accounts: [/^Setup/, /^Accounts/],
    servers: [/^Setup/, /^Servers/],
    profile: () => [/^Setup/, /^Profile/],
    workshop: [/^Setup/, /^Workshop/],
    people: [/^Setup/, /^Admin/, /^People/],
    agents: [/^Setup/, /^Admin/, /^Agents/],
    audit: [/^Activity/],
  },
};
// D keeps A's sidebar, so its ways are A's.
WAY.d = WAY.a;
// E's column has A's entries too, under other marks.
WAY.e = WAY.a;
const PERSON = { new: "robin", user: "kim", admin: "alex" };

/** One picture: a fresh page, the clicks, an optional last step, then the app window. */
async function shot(option, who, width, screen, clicks, { theme = "light", after } = {}) {
  const name = `${option}-${who}-${width}-${theme}-${screen}.png`;
  const page = await browser.newPage({ viewport: { width: 1240, height: 860 } });
  const win = page.locator('[data-slot="app-window"]');
  const said = [];
  try {
    await page.goto(`${FILE}#topic=d1&o=${option}&who=${who}&w=${width}&t=${theme}`);
    for (const click of clicks) {
      const button = win.getByRole("button", { name: click }).filter({ visible: true }).first();
      said.push(await button.evaluate((el) => el.getAttribute("aria-label") ?? el.textContent));
      await button.click({ timeout: 4000 });
      await page.waitForTimeout(350);
    }
    if (after !== undefined) {
      said.push(await after({ page, win }));
    }
    await page.waitForTimeout(200);
    await win.screenshot({ path: join(OUT, name) });
    const way =
      said.length === 0 ? "as the app opens" : said.map((s) => `"${s.trim()}"`).join(" → ");
    index.push(`- \`${name}\`: ${way}`);
  } catch (error) {
    failed.push(`${name}: ${String(error.message).split("\n")[0]}`);
  }
  await page.close();
}

const RUN = [/^Next/, /^Next/, /^Next/];
const RUN_END = [/^Next/, /^Next/, /^Next/, /^Next/, /^Next/, /^(Next|Open the app)/];
const scroll =
  (to, words) =>
  async ({ win }) => {
    // The page's scroller differs by option: take the tallest element that scrolls.
    await win.evaluate((frame, top) => {
      const scrollers = [...frame.querySelectorAll("*")].filter(
        (el) =>
          el.scrollHeight > el.clientHeight + 4 &&
          ["auto", "scroll"].includes(getComputedStyle(el).overflowY),
      );
      scrollers.sort((one, other) => other.clientHeight - one.clientHeight);
      scrollers[0]?.scrollTo(0, top);
    }, to);
    return words;
  };

for (const o of ["a", "b", "c", "d", "e"]) {
  const way = WAY[o];
  index.push("", `## Option ${o.toUpperCase()}`, "", "### A new friend (no bots yet)");
  await shot(o, "new", 800, "01-welcome", []);
  await shot(o, "new", 800, "02-where-do-your-bots-play", RUN);
  await shot(o, "new", 800, "03-after-the-welcome", RUN_END);
  await shot(o, "new", 800, "04-link-an-account", [...RUN_END, /^Link an account/]);
  await shot(o, "new", 800, "05-the-code", [...RUN_END, /^Link an account/, /^Next/]);
  await shot(o, "new", 800, "06-the-first-bot", [...RUN_END, /^Link an account/, /^Next/, /^Done/]);

  index.push("", "### A normal user (3 bots), 800×600");
  await shot(o, "user", 800, "01-as-it-opens", []);
  await shot(o, "user", 800, "02-berrybot", way.bot("BerryBot"));
  await shot(o, "user", 800, "03-berrybot-further-down", way.bot("BerryBot"), {
    after: scroll(430, "scrolled down"),
  });
  await shot(o, "user", 800, "04-berrybot-the-end", way.bot("BerryBot"), {
    after: scroll(5000, "scrolled to the end"),
  });
  await shot(o, "user", 800, "05-sell-now", [...way.bot("BerryBot"), /^Sell now/], {
    after: async ({ page }) => {
      await page.waitForTimeout(1600);
      return "waited";
    },
  });
  await shot(o, "user", 800, "06-afkbot1", way.bot("AfkBot1"));
  await shot(o, "user", 800, "07-change-job", [...way.bot("AfkBot1"), /^Change job/]);
  await shot(o, "user", 800, "08-sparealt-stopped", way.bot("SpareAlt"));
  await shot(o, "user", 800, "09-accounts", way.accounts);
  await shot(o, "user", 800, "10-servers", way.servers);
  await shot(o, "user", 800, "11-profile", way.profile(PERSON.user));
  await shot(o, "user", 800, "12-as-it-opens", [], { theme: "dark" });
  await shot(o, "user", 800, "13-berrybot", way.bot("BerryBot"), { theme: "dark" });

  index.push("", "### A normal user (3 bots), 1100×720");
  await shot(o, "user", 1100, "01-as-it-opens", []);
  await shot(o, "user", 1100, "02-berrybot", way.bot("BerryBot"));
  await shot(o, "user", 1100, "03-afkbot1", way.bot("AfkBot1"));

  index.push("", "### An admin who also writes scripts (5 bots)");
  await shot(o, "admin", 1100, "01-as-it-opens", []);
  await shot(o, "admin", 1100, "02-starcollector-waiting", way.bot("StarCollector"));
  await shot(o, "admin", 1100, "03-people", way.people);
  await shot(o, "admin", 1100, "04-agents", way.agents);
  await shot(o, "admin", 1100, "05-audit-log", way.audit);
  await shot(o, "admin", 1100, "06-workshop", way.workshop);
  await shot(o, "admin", 1100, "07-servers", way.servers);
  await shot(o, "admin", 800, "01-as-it-opens", []);
  await shot(o, "admin", 800, "02-audit-log", way.audit);
  await shot(o, "admin", 800, "03-people", way.people);
}

index.push("", "## Option E, folded and unfolded by hand");
await shot("e", "user", 800, "20-names-shown", [/^Show the bots' names/]);
await shot("e", "user", 800, "21-names-shown-berrybot", [/^Show the bots' names/, /^BerryBot/]);
await shot("e", "admin", 800, "20-names-shown", [/^Show the bots' names/]);
await shot("e", "admin", 1100, "20-only-heads", [/^Show only the heads/]);

await browser.close();
if (failed.length > 0) {
  index.push("", "## Not taken", "", ...failed.map((line) => `- ${line}`));
}
writeFileSync(join(OUT, "index.md"), `${index.join("\n")}\n`);
console.log(`${index.filter((line) => line.startsWith("- `")).length} pictures in ${OUT}`);
for (const line of failed) {
  console.log("not taken:", line);
}
process.exitCode = failed.length > 0 ? 1 : 0;
