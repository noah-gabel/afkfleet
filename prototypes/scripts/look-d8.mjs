// The short check of D8 (T-10), inside the decided screens: the fleet has Java and Bedrock bots side by side,
// the task is done once (a friend's Bedrock account, on HugoSMP, selling), and what can happen to a Bedrock bot
// is pressed once. A picture of each step goes into target/shots/d8-look/.
//   node scripts/look-d8.mjs [mine] [light] [1100]
import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { make, press } from "./d7.mjs";
import { app, chromium, FILE, load, MINE, named } from "./edge.mjs";

const words = process.argv.slice(2);
const file = words.includes("mine") ? MINE : FILE;
const theme = words.includes("light") ? "light" : "dark";
const width = words.includes("1100") ? "1100" : "800";
const out = join(import.meta.dirname, "../target/shots/d8-look");
mkdirSync(out, { recursive: true });

const browser = await chromium.launch({ channel: "msedge" });
const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
const problems = [];
page.on("pageerror", (error) => problems.push(`page error: ${error.message}`));
let shot = 0;
const picture = async (name) => {
  shot += 1;
  await app(page).screenshot({
    path: join(out, `${width}-${theme}-${String(shot).padStart(2, "0")}-${name}.png`),
  });
  console.log(`ok     ${name}`);
};
const has = async (name) => (await named(page, name).count()) > 0;
const said = async () => (await app(page).innerText()).replace(/\s+/g, " ");
const expect = (isSo, what) => {
  if (!isSo) {
    throw new Error(what);
  }
};
const until = async (name, seconds = 15) => {
  await named(page, name)
    .first()
    .waitFor({ timeout: seconds * 1_000 });
  await page.waitForTimeout(400);
};
const step = async (name, run) => {
  try {
    await run();
    await picture(name);
  } catch (error) {
    const why = String(error.message).split("\n")[0];
    problems.push(`${name}: ${why}`);
    console.log(`FAILED ${name}: ${why}`);
  }
};
const open = async (more = {}) => {
  await load(page, file, { topic: "d8", w: width, t: theme, ...more });
  await page.waitForTimeout(1200);
};
/** The row of `name` in the column. */
const row = (name) =>
  named(page, "bot-row")
    .and(page.locator(`[aria-label^="${name},"]`))
    .first();
const WARNING =
  "Only enter a code you started yourself here. Never enter a code someone sent you, it would hand them your Minecraft account.";

try {
  await open();
  await step("java-and-bedrock-side-by-side", async () => {
    expect((await row("BerryBot").count()) === 1, "BerryBot isn't in the column");
    expect((await row("MossyFox7").count()) === 1, "the Bedrock bot isn't in the column");
  });
  await step("the-two-cards", async () => {
    await press(page, "add-bot");
    expect(await has("edition-java"), "there's no Java card");
    expect(await has("edition-bedrock"), "there's no Bedrock card");
  });
  await step("the-code", async () => {
    await press(page, "edition-bedrock");
    await page.waitForTimeout(600);
    const text = await said();
    expect(text.includes(WARNING), "the user's sentence at the code isn't there whole");
    expect(
      text.includes("A Bedrock account is only for servers that allow bots."),
      "the sentence about servers isn't at the code",
    );
  });
  await step("signed-in-where-does-it-play", async () => {
    await until("plays-on-lantern", 20);
    const text = await named(page, "add-bot-sheet").first().innerText();
    expect(text.includes("BerryFan"), "the friend's account isn't named");
    expect(text.includes("last joined 12 days ago"), "the fleet's own record isn't said");
    expect(!text.includes("HugoSMP"), "a Bedrock account is offered a real server");
  });
  await step("servers-the-fleet-knows", async () => {
    await press(page, "plays-elsewhere");
    expect(
      (await page.locator('[data-name="known-server"]:disabled').count()) === 3,
      "three of the known servers should be dimmed",
    );
    expect((await said()).includes("not tried"), "a server nobody tried doesn't say so");
  });
  await step("the-jobs", async () => {
    await press(page, "plays-on-lantern");
    await until("job-choice");
    const auction = named(page, "job-choice")
      .filter({ hasText: /^Auction/ })
      .first();
    expect(!(await auction.isDisabled()), "Auction is dimmed");
    expect(
      (await auction.innerText()).includes("nobody has tried it with a Bedrock bot"),
      "Auction doesn't say that it isn't known",
    );
    const sign = named(page, "job-choice")
      .filter({ hasText: /^Shop sign/ })
      .first();
    expect(await sign.isDisabled(), "the job that writes a sign can be chosen");
    expect((await sign.innerText()).includes("can't write on signs"), "it doesn't say why");
    expect(
      (await page.locator('[data-name="job-choice"][data-fit="unknown"]').count()) === 2,
      "Auction and Click-farm should both say that it isn't known",
    );
  });
  await step("selling", async () => {
    await named(page, "job-choice").filter({ hasText: /^Sell/ }).first().click();
    await page.waitForTimeout(500);
    // Its steps, each with what the job brings already.
    for (let tries = 0; tries < 6 && !(await has("start-it")); tries += 1) {
      const berries = named(page, "item-choice")
        .filter({ hasText: /^Sweet berries/ })
        .first();
      const next = app(page).getByRole("button", { name: "Next", exact: true }).last();
      if ((await next.count()) === 0 && (await berries.count()) > 0) {
        await berries.click();
        await page.waitForTimeout(300);
      }
      await next.click({ timeout: 6_000 });
      await page.waitForTimeout(500);
    }
    expect(await has("start-it"), "the last step didn't come");
  });
  await step("what-works-here", async () => {
    const text = await named(page, "what-works").first().innerText();
    expect(text.includes("Joining Lantern Vale"), "the list doesn't say whether it can join");
    expect(!text.includes("HugoSMP"), "the list names a real server");
    expect(!/\b20\d\d-\d\d-\d\d\b/.test(text), "the list has a date in it");
    expect(text.includes("Not known yet"), "the menu's line isn't “not known yet”");
    expect(text.includes("stop the bot first"), "what the owner must do isn't said");
    expect(!/\b(safe|guaranteed|always)\b/i.test(text), "the list promises something");
  });
  await step("started", async () => {
    await press(page, "start-it");
    await page.waitForTimeout(2500);
    expect((await row("BerryFan").count()) === 1, "the new bot isn't in the column");
  });
  await step("its-page", async () => {
    await row("BerryFan").click();
    await page.waitForTimeout(900);
    const text = await said();
    expect(text.includes("can't be played as in this version"), "playing isn't said to be missing");
    expect(await has("edition-bedrock-mark"), "“Bedrock” isn't beside its name");
    expect(await has("menu-keeps"), "the sell job doesn't say whether the menu keeps its items");
    const main = await page.locator('[data-slot="app-window"] main').first().innerText();
    expect(!main.includes("HugoSMP"), "a Bedrock bot's page names a real server");
  });
  await step("behind-the-word-bedrock", async () => {
    await press(page, "edition-bedrock-mark");
    const text = await named(page, "what-works-sheet").first().innerText();
    expect(text.includes("A Bedrock account is only for servers that allow bots."), "the sentence");
    await app(page).getByRole("button", { name: "Done", exact: true }).click();
    await page.waitForTimeout(500);
  });
  await step("no-live-view", async () => {
    await press(page, "room-view");
    await page.waitForTimeout(600);
    expect(
      (await said()).includes("A Bedrock bot has no live view in this version."),
      "the room doesn't say that there's no view",
    );
    await press(page, "room-job");
  });
  await step("a-kick-in-words-afkfleet-doesnt-know", async () => {
    await make(page, "Its server kicks it, in 300 characters");
    await page.waitForTimeout(600);
    const text = await named(page, "bedrock-notice").first().innerText();
    expect(
      text.includes("afkfleet didn't, and can't check it"),
      "the words aren't marked as the server's",
    );
    expect(text.includes("doesn't try again by itself"), "it doesn't say that it stays stopped");
    expect(await has("show-all-words"), "300 characters aren't cut");
  });
  await step("a-kick-that-reads-like-afkfleet", async () => {
    await press(page, "start-again");
    await page.waitForTimeout(2500);
    await make(page, "Its server kicks it, in words that read like afkfleet's own");
    await page.waitForTimeout(600);
    expect(await has("server-said"), "the server's words aren't in their own box");
  });
  await step("already-logged-in", async () => {
    await press(page, "start-again");
    await page.waitForTimeout(2500);
    await make(page, "The server says that its account is online already");
    await page.waitForTimeout(600);
    expect((await said()).includes("pushes nobody out"), "it doesn't say that it waits");
  });
  await step("the-translator-restarts", async () => {
    await press(page, "start-again");
    await page.waitForTimeout(2500);
    await make(page, "The machine's Bedrock part restarts");
    await page.waitForTimeout(600);
    expect(
      (await said()).includes("is coming back by itself"),
      "it doesn't say that it comes back",
    );
  });
  await step("the-same-account-on-the-same-server", async () => {
    await row("MossyFox").click();
    await page.waitForTimeout(900);
    await press(page, "power-button");
    expect(await has("same-account-ask"), "starting the other edition didn't ask first");
    const ask = await named(page, "same-account-ask").first().innerText();
    expect(
      ask.includes("Lantern Vale") && !ask.includes("HugoSMP"),
      "the question names a real server",
    );
    await picture("the-question-before-it-starts");
    await press(page, "leave-it");
    expect(!(await has("same-account-ask")), "“Leave it” didn't close the question");
  });
  await open({ who: "user", early: "on" });
  await step("a-member-in-the-early-version", async () => {
    await press(page, "add-bot");
    await page.waitForTimeout(700);
    expect(!(await has("edition-bedrock")), "a Member has a Bedrock card in the early version");
    expect((await said()).includes(WARNING), "a Member doesn't come to the code at once");
  });
  await open();
  await step("an-account-without-an-xbox-profile", async () => {
    await make(page, "The next Bedrock sign-in has no Xbox profile");
    await press(page, "add-bot");
    await press(page, "edition-bedrock");
    await until("link-ended", 20);
    expect((await said()).includes("has no Xbox profile"), "the end isn't said");
  });
  await open();
  await step("the-second-edition-of-one-account", async () => {
    await make(page, "The next Bedrock sign-in is the Microsoft account that's SpareAlt too");
    await press(page, "add-bot");
    await press(page, "edition-bedrock");
    await until("same-player", 20);
    const text = await named(page, "add-bot-sheet").first().innerText();
    expect(text.includes("SpareAlt42"), "the second edition's name isn't shown");
    expect(text.includes("only one of them can be online there"), "the one sentence isn't said");
  });
  await open();
  await step("a-java-account", async () => {
    await press(page, "add-bot");
    await press(page, "edition-java");
    await until("plays-on-hugo", 20);
    const text = await named(page, "add-bot-sheet").first().innerText();
    expect(!text.includes("Bedrock"), "a Java account's way says “Bedrock”");
  });
} finally {
  await browser.close();
}
console.log(problems.length === 0 ? "Nothing failed." : `${problems.length} failed:`);
for (const one of problems) {
  console.log(`  ${one}`);
}
process.exit(problems.length === 0 ? 0 : 1);
