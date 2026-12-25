// Screenshots of the D9 prototype (server presets as they were decided, D9-1 to D9-13) for people who can't
// run it, with the clicks that led to each picture listed in index.md beside them. Every way through is
// walked as one of the three people, and stops where something it needs isn't there or the page reports an
// error: then the script ends with 1 and says which.
//
// Run `pnpm single` first, then from this folder: `node scripts/shots-d9.mjs`. It needs what `shots.mjs`
// needs: the installed Edge, and `pnpm install` once at the repository's root. Words picture only the ways
// whose title has one of them (`node scripts/shots-d9.mjs maker payout`). Where the user's own file is there
// too (`pnpm mine`), the ways through the game's sidebar and menu are pictured in it as well; those are named
// `…-mine-…` and are the user's alone.
// Output: target/shots/d9/ (git ignores target/).
import { existsSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium, FILE, load, MINE } from "./edge.mjs";

const asked = process.argv.slice(2).map((one) => one.toLowerCase());
const OUT = join(dirname(fileURLToPath(import.meta.url)), "../target/shots/d9");
if (asked.length === 0) {
  rmSync(OUT, { recursive: true, force: true });
}
mkdirSync(OUT, { recursive: true });

const browser = await chromium.launch({ channel: "msedge" });
const index = ["# The D9 prototype's screenshots", ""];
const failed = [];
let taken = 0;

/** A picture of what's there now. */
const picture = (name) => ({ name });
/** Until the app says `words` somewhere, and a picture of it. */
const until = (words, name) => ({ until: words, name });
/** Until the app says `words`, without a picture. */
const wait = (words) => ({ wait: words });
/** The part that must not be there any more. */
const gone = (part) => ({ gone: part });
/** Something out of the bar's "Make it happen". */
const make = (what) => ({ make: what });
/** `text` typed into the field called `field`. */
const type = (field, text) => ({ field, text });
/** `option` chosen in the list called `field`. */
const choose = (field, option) => ({ field, option });
/** The part called `part` scrolled into sight, the one with `words` in it. */
const show = (part, words = "") => ({ show: part, words });
/** A click on the part called `part`, the one with `words` in it. */
const press = (part, words = "") => ({ press: part, words });
/** Keys pressed one after the other. */
const keys = (...all) => ({ keys: all });
/** The app's own Back. */
const BACK = /^Back/;

/** One way through the app on a fresh page. The clicks between two pictures are listed with the second. */
async function walk(
  title,
  { who = "user", right, width = 800, theme = "dark", mine = false },
  steps,
) {
  if (asked.length > 0 && !asked.some((word) => title.toLowerCase().includes(word))) {
    return;
  }
  const choices = {
    topic: "d9",
    who,
    w: width,
    t: theme,
    ...(right === undefined ? {} : { right }),
  };
  index.push("", `### ${title}${mine ? ", in the user's own file" : ""}`, "");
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
  const slug = `${title.toLowerCase().replace(/[^a-z0-9]+/g, "-")}${mine ? "-mine" : ""}`;
  let said = [];
  let number = 0;
  let last = "the start";
  const part = (name, words) =>
    win
      .locator(`[data-name="${name}"]:not([data-ghost] *)`)
      .filter({ visible: true, hasText: words })
      .first();
  try {
    await load(page, mine ? MINE : FILE, choices);
    for (const step of steps) {
      last = step instanceof RegExp ? String(step) : JSON.stringify(step);
      if (step instanceof RegExp) {
        const sheets = win.locator('[role="dialog"]:not([data-ghost] *)');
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
        await page.waitForTimeout(400);
      } else if (step.press !== undefined) {
        const one = part(step.press, step.words);
        said.push(
          await one.evaluate(
            (el) => el.getAttribute("aria-label") ?? el.innerText.split("\n")[0],
            undefined,
            { timeout: 4000 },
          ),
        );
        await one.click({ timeout: 4000 });
        await page.waitForTimeout(400);
      } else if (step.make !== undefined) {
        const menu = page.locator('[data-slot="make-it-happen"]');
        await menu.getByRole("button", { name: "Make it happen" }).click({ timeout: 4000 });
        await menu.getByRole("button", { name: step.make, exact: true }).click({ timeout: 4000 });
        said.push(`Make it happen: ${step.make} (in the bar)`);
        await page.waitForTimeout(600);
      } else if (step.keys !== undefined) {
        for (const key of step.keys) {
          await page.keyboard.press(key);
          await page.waitForTimeout(80);
        }
        said.push(`the keys ${step.keys.join(", ")}`);
        await page.waitForTimeout(300);
      } else if (step.field !== undefined) {
        // A list's label may stand around it, and then holds the list's own words too.
        const field = win
          .getByLabel(step.field, { exact: step.option === undefined })
          .filter({ visible: true })
          .last();
        if (step.option === undefined) {
          await field.fill(step.text, { timeout: 4000 });
          said.push(`${step.text} typed into ${step.field}`);
        } else {
          await field.selectOption({ label: step.option }, { timeout: 4000 });
          said.push(`${step.option} chosen in ${step.field}`);
        }
        await page.waitForTimeout(250);
      } else if (step.show !== undefined) {
        await part(step.show, step.words).evaluate(
          (el) => el.scrollIntoView({ block: "center" }),
          undefined,
          { timeout: 4000 },
        );
        await page.waitForTimeout(250);
      } else if (step.gone !== undefined) {
        await part(step.gone, "").waitFor({ state: "hidden", timeout: 20_000 });
      } else {
        const words = step.until ?? step.wait;
        if (words !== undefined) {
          await win.getByText(words).filter({ visible: true }).first().waitFor({ timeout: 40_000 });
        }
        if (step.name === undefined) {
          continue;
        }
        await page.waitForTimeout(450);
        number += 1;
        const name = `${slug}-${String(number).padStart(2, "0")}-${step.name}.png`;
        await win.screenshot({ path: join(OUT, name) });
        taken += 1;
        const way = said.map((one) => `"${one.trim()}"`).join(" → ");
        index.push(
          `${number}. \`${name}\`: ${way === "" ? (words === undefined ? "as it is" : "waited") : way}`,
        );
        said = [];
      }
    }
    if (broke.length > 0) {
      throw new Error(`the page reported: ${broke[0]}`);
    }
  } catch (error) {
    failed.push(
      `${title}${mine ? " (mine)" : ""}, at ${last}: ${String(error.message).split("\n")[0]}`,
    );
    await win.screenshot({ path: join(OUT, `failed-${slug}.png`) }).catch(() => {});
  }
  await page.close();
}

const RENAME = "HugoSMP renames its sell menu";
const FIXED = "Another admin puts the HugoSMP preset right";
const RELEASE = "A new release, with a new HugoSMP preset";
const RELEASE_ASKS = "A new release that also has a corrected or suggested value";
const OWNER = "The owner of a shared preset changes it";
const OWNER_DELETES = "The owner of a shared preset deletes it";
const RENAME_COMMAND = "HugoSMP renames its sell command";
const SUGGEST_COMMAND = "Another admin suggests that command";
const TAKE_BACK_COMMAND = "Another admin takes that suggestion back";
const PRIVATE = "sam puts a private preset on Miner_2";
const PLAYERS_CHAT = "After a payout only a player writes something";
const SUGGEST_REPLY = "Somebody else suggests a payout's answer to you";
const OTHER_ANSWER = "HugoSMP confirms a payout in other words";
const PAYOUT_FIRST = "A payout runs when the next menu is opened";
const ADMIN = { who: "admin", width: 1100 };
const SERVERS = /^Servers/;
const OPEN_HUGO = press("open-preset", "HugoSMP");

/** The preset maker, step by step: the bot, a line of its sidebar, its menu's button, an answer, one typed. */
const MAKER = [
  SERVERS,
  /^New preset/,
  picture("the-form"),
  type("Its name", "My own HugoSMP"),
  press("look-through-bot", "BerryBot"),
  show("values-sidebar"),
  picture("the-bot-is-chosen"),
  /^Pick the balance's line/,
  picture("its-sidebar"),
  press("sidebar-line", "Money"),
  picture("the-line-is-filled-in"),
  show("values-selling"),
  type("Command that opens it", "/sell"),
  picture("before-the-menu-opens"),
  /^Open menu/,
  picture("it-types-the-command"),
  wait(/Which button sells/),
  picture("the-menu"),
  /^Sell all, a button/,
  picture("the-button-is-filled-in"),
];

const WAYS = [
  [
    "The preset maker",
    { width: 1100 },
    [
      ...MAKER,
      /^Pick the server's answer to a sale/,
      picture("what-the-server-said"),
      press("use-with-blanks"),
      picture("the-sentence-with-blanks"),
      show("values-paying"),
      type("Says the balance", "/bal"),
      type("Pays a player", "/pay AfkMain"),
      picture("typed-by-hand-and-refused"),
      type("Pays a player", "/pay"),
      picture("typed-by-hand"),
      show("keep-bar"),
      /^Make it/,
      picture("it-is-made"),
    ],
  ],
  ["The preset maker in the small window", {}, MAKER],
  [
    "The preset maker by keyboard",
    { width: 1100 },
    [
      SERVERS,
      /^New preset/,
      press("look-through-bot", "BerryBot"),
      /^Pick the balance's line/,
      keys("Tab", "Tab"),
      picture("a-line-has-the-focus"),
      keys("ArrowDown"),
      picture("the-next-line"),
      keys("Enter"),
      picture("filled-in"),
      type("Command that opens it", "/sell"),
      /^Open menu/,
      wait(/Which button sells/),
      keys("Tab", "Tab"),
      picture("a-button-has-the-focus"),
      keys("ArrowRight", "Enter"),
      picture("the-button-is-filled-in"),
    ],
  ],
  [
    "A look that is refused",
    { right: "control", width: 1100 },
    [SERVERS, /^New preset/, show("not-through-it"), picture("a-bot-without-manage")],
  ],
  [
    "Looking too often",
    { width: 1100 },
    [
      SERVERS,
      /^New preset/,
      press("look-through-bot", "BerryBot"),
      type("Command that opens it", "/sell"),
      ...Array.from({ length: 6 }, () => [
        /^Open menu/,
        wait(/Which button sells/),
        /^Close$/,
      ]).flat(),
      /^Open menu/,
      until(/possible again at/, "it-says-when"),
    ],
  ],
  [
    "The menu waits for a payout",
    { width: 1100 },
    [
      make(PAYOUT_FIRST),
      SERVERS,
      /^New preset/,
      press("look-through-bot", "BerryBot"),
      type("Command that opens it", "/sell"),
      /^Open menu/,
      until(/Waits until/, "it-waits"),
      until(/Which button sells/, "then-it-opens"),
      /^Close$/,
      BACK,
      BACK,
      /^BerryBot/,
      /^What it sent and read/,
      picture("what-it-sent-and-read"),
    ],
  ],
  [
    "A command that opens nothing",
    { width: 1100 },
    [
      SERVERS,
      /^New preset/,
      press("look-through-bot", "BerryBot"),
      type("Command that opens it", "/spawn"),
      show("values-selling"),
      picture("what-it-says-before"),
      /^Open menu/,
      wait(/No menu opened/),
      show("off-its-spot"),
      picture("what-the-server-said"),
      /^Close$/,
      type("Its title", "Sell Items"),
      picture("typed-by-hand"),
      BACK,
      BACK,
      /^BerryBot/,
      until(/not on its spot/i, "its-job-rests"),
    ],
  ],
  [
    "Servers, for a user",
    { width: 1100 },
    [
      SERVERS,
      picture("servers"),
      OPEN_HUGO,
      picture("the-shipped-preset"),
      show("who-uses-it"),
      picture("who-uses-it"),
      BACK,
      picture("back-in-the-list"),
    ],
  ],
  [
    "Servers in the small window, light",
    { theme: "light" },
    [SERVERS, picture("servers"), OPEN_HUGO, picture("the-shipped-preset")],
  ],
  [
    "With View alone",
    { right: "view", width: 1100 },
    [/^Miner_2/, picture("the-bot"), press("bot-preset"), picture("its-preset")],
  ],
  [
    "Servers, for someone new",
    { who: "new" },
    [/^Next/, /^Next/, /^Next/, picture("where-the-first-bot-plays")],
  ],
  [
    "A job says what it types",
    { width: 1100 },
    [
      /^BerryBot/,
      /^Change job/,
      picture("the-note-on-the-rules"),
      press("job-choice", "Sell"),
      picture("what-it-types"),
      /^Close$/,
      /^Settings of Pay out/,
      show("types-on-account"),
      picture("what-a-payout-types"),
    ],
  ],
  [
    "The menu is renamed, for a user",
    {},
    [
      /^BerryBot/,
      make(RENAME),
      until(/has another name now/, "the-job-waits"),
      /^Copy what to tell them/,
      picture("copied"),
      make(FIXED),
      gone("held-job"),
      picture("it-goes-on"),
      show("timeline"),
      picture("timeline"),
    ],
  ],
  [
    "The menu is renamed, for the admin",
    ADMIN,
    [
      make(RENAME),
      until(/has another name now/, "in-the-overview"),
      /^BerryBot/,
      until(/has another name now/, "the-job-waits"),
      press("put-it-right"),
      picture("where-it-is-corrected"),
      /^Use that/,
      picture("the-value-is-taken"),
      /^Correct it for everyone/,
      picture("corrected"),
      BACK,
      gone("held-job"),
      picture("the-job-goes-on"),
      /^Admin/,
      /^Audit log/,
      picture("the-audit-log"),
    ],
  ],
  [
    "Back to the shipped value",
    ADMIN,
    [
      SERVERS,
      OPEN_HUGO,
      show("corrected"),
      picture("a-corrected-value"),
      /^Back to the shipped value/,
      picture("what-it-means"),
      press("confirm-yes"),
      picture("as-it-ships"),
    ],
  ],
  [
    "A new release",
    ADMIN,
    [
      SERVERS,
      make(RELEASE),
      picture("nothing-asks"),
      make(RELEASE_ASKS),
      picture("something-asks"),
      OPEN_HUGO,
      picture("value-by-value"),
      press("keep-correction"),
      picture("kept"),
    ],
  ],
  [
    "A copy of one's own",
    { width: 1100 },
    [
      SERVERS,
      OPEN_HUGO,
      /^Make my own copy/,
      picture("the-copy"),
      type("Its name", "HugoSMP, my commands"),
      type("Says the balance", "/bal"),
      show("values-paying"),
      picture("another-command"),
      /^Make it/,
      picture("made"),
      /^BerryBot/,
      /^Use another/,
      picture("which-preset"),
      press("choice-card", "HugoSMP, my commands"),
      picture("what-changes"),
      /^Use it on BerryBot/,
      picture("on-the-bot"),
    ],
  ],
  [
    "One's own preset doesn't fit any more",
    { width: 1100 },
    [
      /^BerryBot/,
      /^Use another/,
      press("choice-card", "My HugoSMP"),
      /^Use it on BerryBot/,
      make(RENAME),
      until(/has another name now/, "the-job-waits"),
      press("put-it-right"),
      picture("at-the-value"),
      /^Use that/,
      picture("the-value-is-taken"),
      /^Keep the changes/,
      BACK,
      gone("held-job"),
      picture("the-job-goes-on"),
    ],
  ],
  [
    "No bot to look through",
    { width: 1100 },
    [
      /^Servers/,
      /^New preset/,
      choose("Its server", "Example Creative"),
      type("Its name", "Creative by hand"),
      type("The balance's line", "Coins"),
      until(/No bot reads it until you say how/, "every-value-is-typed"),
      choose("How the balance is read", "A whole number"),
      /^Make it/,
      until(/For Example Creative: the balance/, "it-is-made"),
    ],
  ],
  [
    "Sharing one's own",
    { width: 1100 },
    [
      SERVERS,
      press("open-preset", "My HugoSMP"),
      picture("only-you"),
      /^Share with the fleet/,
      picture("what-sharing-means"),
      /^Share it/,
      picture("shared"),
      /^Change it/,
      type("Opens the auction", "/auction"),
      show("keep-bar"),
      picture("who-gets-the-change"),
      /^Keep the changes/,
      picture("changed"),
    ],
  ],
  [
    "The owner changes a shared preset",
    ADMIN,
    [
      /^AfkBot1/,
      picture("goes-by-kims"),
      make(OWNER),
      picture("what-changed"),
      /^Accept/,
      picture("accepted"),
      make(OWNER),
      /^Keep the old one/,
      picture("kept"),
    ],
  ],
  [
    "The original of a copy changes",
    { width: 1100 },
    [
      make(RELEASE),
      SERVERS,
      picture("servers-says-it"),
      press("open-preset", "My HugoSMP"),
      picture("what-changed"),
      /^Take it over/,
      picture("taken-over"),
    ],
  ],
  [
    "A payout with an unknown answer",
    ADMIN,
    [
      /^BerryBot/,
      make(OTHER_ANSWER),
      wait(/It paid, but/),
      show("unsure-payout"),
      picture("it-stops"),
      /^Leave it stopped/,
      picture("left-stopped"),
      /^Add this answer/,
      picture("where-the-answer-goes"),
      /^Add that, with blanks/,
      /^Correct it for everyone/,
      BACK,
      /^It arrived: go on/,
      picture("goes-on"),
    ],
  ],
  [
    "A payout with an unknown answer, for a user",
    {},
    [
      /^BerryBot/,
      make(OTHER_ANSWER),
      wait(/It paid, but/),
      show("unsure-payout"),
      picture("it-stops"),
      /^It arrived: go on/,
      show("suggested-to"),
      picture("suggested-to-the-admins"),
    ],
  ],
  [
    "Left stopped, nothing is suggested",
    { width: 1100 },
    [
      /^BerryBot/,
      make(OTHER_ANSWER),
      wait(/It paid, but/),
      show("unsure-payout"),
      /^Leave it stopped/,
      picture("left-stopped"),
      gone("suggested-to"),
    ],
  ],
  [
    "Only a player writes after a payout",
    { width: 1100 },
    [
      /^BerryBot/,
      make(PLAYERS_CHAT),
      wait(/no answer from the server was found/),
      show("unsure-payout"),
      picture("it-stops"),
      /^It arrived: go on/,
      show("suggested-to"),
      picture("nothing-is-suggested"),
    ],
  ],
  [
    "A suggested answer, for the admin",
    ADMIN,
    [
      make(SUGGEST_REPLY),
      picture("a-count-at-servers"),
      make(SUGGEST_REPLY),
      SERVERS,
      picture("servers-says-it"),
      OPEN_HUGO,
      show("suggested-reply"),
      picture("the-whole-sentence"),
      /^Add it/,
      show("corrected", "Answer added by alex"),
      picture("it-stands-beside-the-other"),
      /^Back to the shipped value: the server's answer to a payout/,
      picture("back-to-the-shipped-one"),
      press("confirm-yes"),
      picture("only-the-shipped-one"),
      /^Admin/,
      /^Audit log/,
      picture("the-audit-log"),
    ],
  ],
  [
    "The admin's own payout gets an unknown answer",
    ADMIN,
    [
      /^BerryBot/,
      make(OTHER_ANSWER),
      wait(/It paid, but/),
      /^It arrived: go on/,
      show("suggested-to"),
      picture("suggested"),
      press("see-suggested"),
      picture("where-it-stands"),
      /^Add it/,
      picture("added"),
      BACK,
      gone("suggested-to"),
      picture("the-line-is-gone"),
    ],
  ],
  [
    "A suggested answer, for a preset's owner",
    {},
    [
      make(SUGGEST_REPLY),
      picture("a-count-at-servers"),
      SERVERS,
      press("open-preset", "Example Survival"),
      show("suggested-reply"),
      picture("the-whole-sentence"),
      /^Add it/,
      picture("it-is-added"),
    ],
  ],
  [
    "A suggested answer that is turned down",
    ADMIN,
    [
      make(SUGGEST_REPLY),
      SERVERS,
      OPEN_HUGO,
      show("suggested-reply"),
      press("decline-reply"),
      picture("what-that-means"),
      press("confirm-yes"),
      gone("suggested-reply"),
      picture("it-is-gone-and-so-is-the-count"),
      /^Admin/,
      /^Audit log/,
      picture("the-audit-log"),
      /^BerryBot/,
      make(OTHER_ANSWER),
      wait(/It paid, but/),
      /^It arrived: go on/,
      show("suggested-to"),
      picture("it-is-not-suggested-again"),
    ],
  ],
  [
    "A renamed command, for the admin",
    ADMIN,
    [
      make(RENAME_COMMAND),
      until(/doesn't know the command/, "in-the-overview"),
      /^BerryBot/,
      show("held-job"),
      picture("the-job-waits"),
      press("put-it-right"),
      picture("where-another-is-suggested"),
      press("suggest-another"),
      type("In place of /sell", "/sellall now"),
      picture("only-a-bare-name"),
      type("In place of /sell", "/sellall"),
      picture("what-suggesting-means"),
      /^Suggest it/,
      picture("suggested"),
      BACK,
      show("held-job"),
      picture("the-job-names-it"),
      /^Use it on my 3 bots|^Use it on my 4 bots|^Use it on my 2 bots/,
      gone("held-job"),
      picture("they-go-on"),
      /^Miner_2/,
      picture("the-owners-bot-waits"),
      /^KelpBot/,
      picture("a-members-bot"),
      SERVERS,
      OPEN_HUGO,
      show("suggested-note"),
      picture("who-types-it"),
      /^Admin/,
      /^Audit log/,
      picture("the-audit-log"),
    ],
  ],
  [
    "A suggested command that is taken back",
    ADMIN,
    [
      make(RENAME_COMMAND),
      make(SUGGEST_COMMAND),
      /^BerryBot/,
      wait(/An admin suggests/),
      press("use-suggested"),
      SERVERS,
      OPEN_HUGO,
      show("suggested-note"),
      press("take-back-suggestion"),
      picture("what-that-means"),
      press("confirm-yes"),
      gone("suggested-note"),
      picture("who-still-types-it"),
      /^BerryBot/,
      show("left-command"),
      picture("the-bot-says-so"),
      press("leave-command"),
      picture("going-back"),
      press("confirm-yes"),
      gone("left-command"),
      picture("back-to-the-shipped-command"),
      /^Miner_2/,
      picture("nobody-else-is-offered-it"),
      /^Admin/,
      /^Audit log/,
      picture("the-audit-log"),
    ],
  ],
  [
    "A suggested command that is taken back, for a user",
    {},
    [
      /^BerryBot/,
      make(RENAME_COMMAND),
      make(SUGGEST_COMMAND),
      wait(/An admin suggests/),
      press("use-suggested"),
      make(TAKE_BACK_COMMAND),
      show("left-command"),
      picture("the-bot-says-so"),
      /^Miner_2/,
      picture("nobody-else-is-offered-it"),
    ],
  ],
  [
    "A renamed command, for a user",
    { width: 1100 },
    [
      /^BerryBot/,
      make(RENAME_COMMAND),
      until(/An admin can suggest another command/, "the-job-waits"),
      make(SUGGEST_COMMAND),
      until(/An admin suggests/, "an-admin-suggests"),
      /^All bots/,
      picture("in-the-overview"),
      /^BerryBot/,
      press("use-suggested"),
      gone("held-job"),
      picture("accepted"),
      /^Miner_2/,
      picture("the-shared-bot-waits"),
    ],
  ],
  [
    "A renamed command, with Manage on a shared bot",
    { right: "manage" },
    [
      /^Miner_2/,
      make(RENAME_COMMAND),
      make(SUGGEST_COMMAND),
      until(/An admin suggests/, "an-admin-suggests"),
      press("use-suggested"),
      gone("held-job"),
      picture("accepted-for-both"),
    ],
  ],
  [
    "A release with the suggested command",
    ADMIN,
    [
      make(RENAME_COMMAND),
      make(SUGGEST_COMMAND),
      make(RELEASE_ASKS),
      SERVERS,
      picture("servers-says-it"),
      OPEN_HUGO,
      picture("the-admin-picks"),
      press("keep-correction"),
      picture("the-suggestion-stays"),
      make(RELEASE),
      picture("a-release-brings-it"),
    ],
  ],
  [
    "A private preset below Manage",
    { width: 1100 },
    [
      make(PRIVATE),
      /^Miner_2/,
      picture("only-its-name"),
      /^Settings of Pay out/,
      show("types-on-account"),
      picture("where-a-payout-is-set"),
      SERVERS,
      picture("not-in-the-list"),
    ],
  ],
  [
    "A private preset with Manage",
    { right: "manage", width: 1100 },
    [make(PRIVATE), /^Miner_2/, picture("a-way-in"), press("bot-preset"), picture("what-is-in-it")],
  ],
  [
    "Deleting one's own preset",
    { width: 1100 },
    [
      SERVERS,
      press("open-preset", "My HugoSMP"),
      picture("who-sees-what"),
      /^Delete/,
      picture("what-happens"),
      press("confirm-yes"),
      picture("it-is-gone"),
      /^SpareAlt/,
      picture("back-to-the-shipped-one"),
    ],
  ],
  [
    "Deleting a shared one where none ships",
    {},
    [
      /^AfkBot1/,
      /^Change job/,
      press("job-choice", "Sell"),
      /^Sweet berries/,
      /^Next/,
      /^Start/,
      SERVERS,
      press("open-preset", "Example Survival"),
      /^Delete/,
      picture("what-happens"),
      press("confirm-yes"),
      /^AfkBot1/,
      until(/has no preset, so/, "the-job-waits"),
      /^Use one/,
      picture("no-other-one"),
    ],
  ],
  [
    "The owner deletes a shared preset",
    ADMIN,
    [
      /^AfkBot1/,
      make(OWNER_DELETES),
      picture("three-ways-on"),
      press("bot-preset"),
      picture("what-the-bot-has-of-it"),
      BACK,
      press("pick-another"),
      picture("pick-another"),
      /^Close$/,
      press("keep-deleted"),
      picture("kept"),
      press("own-deleted"),
      picture("a-copy-of-ones-own"),
      press("bot-preset"),
      picture("the-copy"),
    ],
  ],
  [
    "Keep the old one",
    { who: "admin" },
    [
      /^AfkBot1/,
      make(OWNER),
      show("preset-changed"),
      picture("asked-once"),
      /^Keep the old one/,
      picture("a-quiet-hint"),
      press("newer-version"),
      picture("what-changed"),
      press("accept-change"),
      picture("accepted-later"),
    ],
  ],
  [
    "What only a release changes",
    ADMIN,
    [
      SERVERS,
      OPEN_HUGO,
      show("only-a-release", "How a number"),
      picture("how-a-number-is-read"),
      show("only-a-release", "These texts"),
      picture("someone-elses-login"),
    ],
  ],
  [
    "What only a release changes, for a user, light",
    { theme: "light" },
    [
      SERVERS,
      OPEN_HUGO,
      show("command-stays"),
      picture("commands"),
      show("only-a-release"),
      picture("numbers"),
    ],
  ],
];
for (const [title, how, steps] of WAYS) {
  await walk(title, how, steps);
}
if (existsSync(MINE)) {
  for (const [title, how, steps] of WAYS.filter(([title]) =>
    title.startsWith("The preset maker"),
  )) {
    await walk(title, { ...how, mine: true }, steps);
  }
}
await browser.close();
writeFileSync(join(OUT, "index.md"), `${index.join("\n")}\n`);
console.log(`${taken} pictures in ${OUT}`);
for (const one of failed) {
  console.error(`FAILED ${one}`);
}
process.exitCode = failed.length === 0 ? 0 : 1;
