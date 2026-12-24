// Screenshots of the D9 prototype (server presets, three ways) for people who can't run it, with the clicks
// that led to each picture listed in index.md beside them. Every way is walked for a normal user and for
// an admin, through what happens over time: a server renames its menu, a new version of a preset comes, a
// preset appears for a server that had none. It counts what an admin has to click in each of them.
//
// Run `pnpm single` first, then from this folder: `node scripts/shots-d9.mjs`. It needs what `shots.mjs`
// needs: the installed Edge, and `pnpm install` once at the repository's root. Letters of options (`a`,
// `b`, `c`) picture only those. Where the user's own file is there too (`pnpm mine`), it also pictures the
// inventory's slots in Mojang's textures; those are named `…-mine-…` and are the user's alone.
// Output: target/shots/d9/ (git ignores target/).
import { existsSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium, FILE, load, MINE } from "./edge.mjs";

const asked = process.argv.slice(2).filter((one) => ["a", "b", "c"].includes(one));
const OPTIONS = asked.length === 0 ? ["a", "b", "c"] : asked;
const OUT = join(dirname(fileURLToPath(import.meta.url)), "../target/shots/d9");
rmSync(OUT, { recursive: true, force: true });
mkdirSync(OUT, { recursive: true });

const browser = await chromium.launch({ channel: "msedge" });
const index = ["# The D9 prototype's screenshots", ""];
const failed = [];
let taken = 0;

/** A picture of what's there now. */
const picture = (name) => ({ name });
/** Until the app says `words` somewhere, and a picture of it. */
const until = (words, name) => ({ until: words, name });
/** Where the walk must not be. */
const never = (words) => ({ never: words });
/** Something out of the bar's "Make it happen". */
const make = (what) => ({ make: what });
/** `text` typed into the field called `field`. */
const type = (field, text) => ({ field, text });
/** The part called `part` scrolled into sight. */
const show = (part) => ({ show: part });
/** A click on the switch called `name`, where a button has the same name. */
const flip = (name) => ({ flip: name });
/** The app's own Back. */
const BACK = /^Back/;

/** One way through the app on a fresh page. The clicks between two pictures are listed with the second. */
async function walk(
  title,
  option,
  { who = "user", width = 800, theme = "dark", preset = "on", mine = false },
  steps,
) {
  index.push("", `### ${title}`, "");
  const choices = { topic: "d9", o: option, who, w: width, t: theme, p: preset };
  index.push(`Opened with \`#${new URLSearchParams(choices)}\`.`, "");
  const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
  if (!mine) {
    await page.context().grantPermissions(["clipboard-read", "clipboard-write"]);
  }
  const broke = [];
  page.on("pageerror", (error) => broke.push(error.message));
  page.on("console", (line) => {
    if (line.type() === "error") {
      broke.push(line.text());
    }
  });
  const win = page.locator('[data-slot="app-window"]');
  const slug = `${option}-${mine ? "mine-" : ""}${title.toLowerCase().replace(/[^a-z0-9]+/g, "-")}`;
  let said = [];
  let number = 0;
  let clicks = 0;
  try {
    await load(page, mine ? MINE : FILE, choices);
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
        await page.waitForTimeout(350);
      } else if (step.flip !== undefined) {
        const one = win.getByRole("switch", { name: step.flip }).filter({ visible: true }).first();
        said.push(await one.evaluate((el) => `${el.getAttribute("aria-label")} (its switch)`));
        await one.click({ timeout: 4000 });
        clicks += 1;
        await page.waitForTimeout(350);
      } else if (step.make !== undefined) {
        const menu = page.locator('[data-slot="make-it-happen"]');
        await menu.getByRole("button", { name: "Make it happen" }).click({ timeout: 4000 });
        await menu.getByRole("button", { name: step.make }).click({ timeout: 4000 });
        said.push(`Make it happen: ${step.make} (in the bar)`);
        await page.waitForTimeout(600);
      } else if (step.field !== undefined) {
        const field = win.getByLabel(step.field, { exact: true }).filter({ visible: true }).last();
        await field.fill(step.text, { timeout: 4000 });
        await page.keyboard.press("Tab");
        said.push(`${step.text} typed into ${step.field}`);
        clicks += 1;
        await page.waitForTimeout(250);
      } else if (step.show !== undefined) {
        const part = win.locator(`[data-name="${step.show}"]`).first();
        await part.evaluate((el) => el.scrollIntoView({ block: "start" }), undefined, {
          timeout: 4000,
        });
        await page.waitForTimeout(200);
      } else if (step.never !== undefined) {
        if ((await win.getByText(step.never).filter({ visible: true }).count()) > 0) {
          throw new Error(`the app says ${step.never}`);
        }
      } else {
        if (step.until !== undefined) {
          await win
            .getByText(step.until)
            .filter({ visible: true })
            .first()
            .waitFor({ timeout: 40_000 });
        }
        await page.waitForTimeout(200);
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
    }
    if (broke.length > 0) {
      throw new Error(`the page reported: ${broke[0]}`);
    }
  } catch (error) {
    failed.push(`${title}, option ${option}: ${String(error.message).split("\n")[0]}`);
  }
  await page.close();
  return clicks;
}

const NAMES = {
  a: "Option A, from the repository",
  b: "Option B, with its own jobs",
  c: "Option C, the fleet's copy",
};
const RENAME = "HugoSMP renames its sell menu";
const NEW_VERSION = "A new afkfleet brings a new version of HugoSMP's preset";
const APPEARS = "A preset for Example Survival appears";
const WIDE = { who: "admin", width: 1100 };

/** How an admin gets the selling bots going again, from the Servers screen that says it. */
const REPAIR = {
  a: [make(NEW_VERSION), until(/takes? it at/, "a-new-version"), /^Restart/],
  b: [make(NEW_VERSION), until(/takes? it at/, "a-new-version"), /^Restart/],
  c: [
    /^Fix it/,
    picture("at-the-value"),
    /^Use that/,
    picture("taken"),
    /^Save$/,
    picture("who-gets-it"),
    /^Save it for/,
  ],
};

/** What an admin fills in for the server without a preset, so that bots can sell there. */
const FILL_IN = [
  type("Command that opens it", "/sell"),
  /^Open the sell menu now/,
  until(/What AfkBot1 saw/, "what-the-bot-sees"),
  /^Use that/,
  /^Sell all$/,
  type("What the server says after a sale", "Sold {count} {item}, you got {amount}"),
  picture("the-menu-fits"),
  type("Says the balance", "/balance"),
  type("Pays a player", "/pay"),
  /^Coins: /,
  show("details-sidebar"),
  picture("the-balance-is-read"),
];

/** AfkBot1 gets the job Sell on the server that had no preset. */
const SELL_THERE = [
  /^AfkBot1/,
  /^Change job/,
  picture("sell-is-offered"),
  /^Sell/,
  /^Sweet berries/,
  /^Next/,
  /^Start/,
  until(/last sale/, "it-sells"),
];
const FIRST_RUN = [/^Next/, /^Next/, /^Next/];
/** The way to the audit log. */
const AUDIT = [/^Admin/, /^Audit log/];

async function option(o, counted) {
  await walk("Switching a preset on and off", o, { preset: "off" }, [
    /^Servers/,
    picture("servers"),
    flip(/^HugoSMP preset$/),
    picture("what-it-does"),
    /^Switch it on/,
    picture("on"),
    flip(/^HugoSMP preset$/),
    picture("what-goes"),
    /^Switch it off/,
    picture("off-again"),
  ]);
  await walk("A preset's own screen", o, { preset: "off", width: 1100 }, [
    /^Servers/,
    picture("servers"),
    /^HugoSMP preset/,
    picture("the-screen"),
    flip(/^HugoSMP preset$/),
    picture("before-it-is-on"),
    /^Switch it on/,
    show("brings"),
    picture("what-it-brings"),
    show("bots-there"),
    picture("your-bots"),
    BACK,
    picture("back-in-the-list"),
  ]);
  await walk("The first run", o, { who: "new", preset: "off" }, [
    ...FIRST_RUN,
    picture("where-they-play"),
    /^Next/,
    picture("what-the-preset-does"),
    /^Switch it on/,
    picture("goes-on"),
  ]);
  await walk("A server without a preset, for a user", o, { width: 1100 }, [
    /^AfkBot1/,
    picture("the-bot"),
    /^Change job/,
    picture("what-is-offered"),
  ]);
  await walk("The menu is renamed, for a user", o, {}, [
    /^BerryBot/,
    picture("before"),
    make(RENAME),
    until(/The sell menu isn't the one/, "it-stopped"),
    /^Copy what to tell them/,
    picture("copied"),
    ...(o === "c"
      ? [make("Another admin puts HugoSMP's details right")]
      : [make(NEW_VERSION), until(/A restart takes/, "a-newer-version"), /^Restart BerryBot/]),
    until(/^Farming/, "goes-on"),
    never(/The sell menu isn't the one/),
    show("timeline"),
    picture("timeline"),
  ]);
  await walk("The menu is renamed, in the overview", o, { width: 1100 }, [
    make(RENAME),
    until(/The sell menu isn't the one/, "needs-you"),
  ]);
  await walk("The server, for the admin", o, WIDE, [
    /^Servers/,
    picture("servers"),
    /^Details of HugoSMP/,
    picture("details"),
    show(o === "c" ? "details-commands" : "bots-there"),
    picture("further-down"),
    ...(o === "b" ? [/^Sell, by the/, picture("its-own-sell"), BACK, picture("back")] : []),
    ...(o === "c"
      ? [
          /^Open the sell menu now/,
          until(/What \S+ saw/, "tried"),
          show("details-elsewhere"),
          picture("a-value-of-its-own"),
          show("works-there"),
          /^Show the file/,
          show("as-file"),
          picture("as-a-file"),
        ]
      : []),
  ]);
  await walk("The server, for the admin, in the small window", o, { who: "admin" }, [
    /^Servers/,
    picture("servers"),
    /^Details of HugoSMP/,
    picture("details"),
    ...(o === "c"
      ? [
          /^Open the sell menu now/,
          until(/What \S+ saw/, "tried"),
          show("what-it-saw"),
          picture("what-it-saw"),
        ]
      : []),
  ]);
  const clicks = await walk("The menu is renamed, for the admin", o, WIDE, [
    /^Servers/,
    make(RENAME),
    picture("servers-says-it"),
    ...REPAIR[o],
    until(/^Servers$|: details$/, "goes-on"),
    never(/isn't the one its preset/),
    /^BerryBot/,
    until(/^Farming/, "the-bot"),
    show("timeline"),
    picture("timeline"),
  ]);
  counted.push(
    `- ${NAMES[o]}: ${clicks - 2} from the Servers screen${o === "c" ? "" : ", after a new version of afkfleet has come"}`,
  );
  await walk("The renamed menu on the bot's page, for the admin", o, WIDE, [
    /^BerryBot/,
    make(RENAME),
    until(/The sell menu isn't the one/, "it-stopped"),
    ...(o === "a"
      ? []
      : o === "b"
        ? [/^Write a job instead/, picture("the-workshop")]
        : [/^Fix it/, picture("the-form")]),
  ]);
  await walk("A new version of the preset", o, WIDE, [
    /^Servers/,
    make(NEW_VERSION),
    picture("the-notice"),
    ...(o === "c"
      ? [
          /^Decide/,
          picture("value-by-value"),
          /^Take the preset's: /,
          picture("taken"),
          show("bots-there"),
          picture("at-the-next-start"),
          BACK,
        ]
      : [/^Details of HugoSMP/, show("bots-there"), picture("at-the-next-start"), BACK]),
    /^Restart/,
    picture("restarted"),
    /^Got it/,
    /^BerryBot/,
    until(/^Farming/, "the-bot"),
    show("timeline"),
    picture("timeline"),
    ...AUDIT,
    picture("audit-log"),
  ]);
  if (o === "c") {
    await walk("A value that can't be tried", o, WIDE, [
      /^Servers/,
      /^Details of HugoSMP/,
      type("What the server says after a sale", "Sold for {amount}"),
      /^Save$/,
      picture("before-saving"),
      /^Save it for/,
      /^BerryBot/,
      until(/The server's answer to a sale isn't the one/, "it-stopped-after-a-sale"),
      /^Fix it/,
      picture("what-the-bot-got"),
      /^Use that, with blanks/,
      /^Save$/,
      /^Save it for/,
      /^BerryBot/,
      until(/^Farming/, "goes-on"),
    ]);
    const steps = await walk("The server without a preset", o, WIDE, [
      /^Servers/,
      /^Details of Example Survival/,
      picture("empty"),
      ...FILL_IN,
      /^Save$/,
      picture("who-gets-it"),
      /^Save it for/,
      show("works-there"),
      picture("what-works"),
      ...SELL_THERE,
    ]);
    counted.push(
      `- ${NAMES[o]}, Sell on the server without a preset: ${steps - 1} from the Servers screen, what's typed into a field counted as one, the bot's job included`,
    );
    await walk("A preset appears, over the fleet's own values", o, WIDE, [
      /^Servers/,
      /^Details of Example Survival/,
      ...FILL_IN.filter((step) => step.name === undefined),
      type("What the server says then", "You joined from another place"),
      /^Save$/,
      /^Save it for/,
      BACK,
      BACK,
      /^Servers/,
      picture("set-up-by-the-fleet"),
      make(APPEARS),
      picture("the-notice"),
      /^Decide/,
      picture("value-by-value"),
      /^Keep yours: /,
      picture("kept"),
    ]);
  } else {
    await walk("The server without a preset", o, WIDE, [
      /^Servers/,
      /^Details of Example Survival/,
      picture("nothing-to-do"),
      ...(o === "b" ? [/^Open the Workshop/, picture("the-workshop")] : []),
    ]);
    counted.push(
      `- ${NAMES[o]}, Sell on the server without a preset: not possible${o === "b" ? " but by writing a job" : ""}, until a preset ships`,
    );
  }
  await walk("A preset appears", o, WIDE, [
    /^Servers/,
    make(APPEARS),
    picture("the-notice"),
    flip(/^Example Survival preset$/),
    picture("what-it-does"),
    /^Switch it on/,
    ...SELL_THERE,
  ]);
  await walk("Change job on HugoSMP", o, { width: 1100 }, [
    /^BerryBot/,
    /^Change job/,
    picture("the-jobs"),
  ]);
  for (const [name, width] of [
    ["Light, small", 800],
    ["Light, large", 1100],
  ]) {
    await walk(name, o, { who: "admin", width, theme: "light" }, [
      /^Servers/,
      make(RENAME),
      picture("servers"),
      /^HugoSMP preset/,
      picture("a-preset"),
      BACK,
      /^Details of HugoSMP/,
      picture("details"),
      /^BerryBot/,
      picture("the-bot"),
    ]);
  }
  if (existsSync(MINE)) {
    await walk("The slots", o, { ...WIDE, mine: true }, [
      /^Servers/,
      /^Details of HugoSMP/,
      ...(o === "c" ? [/^Open the sell menu now/, until(/What \S+ saw/, "what-the-bot-sees")] : []),
      picture("details"),
      /^BerryBot/,
      picture("the-bot"),
    ]);
  }
}

const counted = [];
for (const o of OPTIONS) {
  index.push("", `## ${NAMES[o]}`);
  await option(o, counted);
}

await browser.close();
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
