// The short check of D8 (T-10): the task is done once in each option, the main things that can happen to a
// Bedrock bot are pressed once, and a picture of each screen goes into target/shots/d8-look/.
//   node scripts/look-d8.mjs [mine] [light] [1100]
import { mkdirSync } from "node:fs";
import { join } from "node:path";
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
let option = "a";
let shot = 0;
const picture = async (name) => {
  shot += 1;
  await app(page).screenshot({
    path: join(out, `${option}-${width}-${theme}-${String(shot).padStart(2, "0")}-${name}.png`),
  });
  console.log(`ok     ${option.toUpperCase()}: ${name}`);
};
const press = async (name) => {
  await named(page, name).first().click({ timeout: 6_000 });
  await page.waitForTimeout(350);
};
const has = async (name) => (await named(page, name).count()) > 0;
const said = async () => (await app(page).innerText()).replace(/\s+/g, " ");
const expect = (isSo, what) => {
  if (!isSo) {
    throw new Error(what);
  }
};
const step = async (name, run) => {
  try {
    await run();
    await picture(name);
  } catch (error) {
    const why = String(error.message).split("\n")[0];
    problems.push(`${option.toUpperCase()}, ${name}: ${why}`);
    console.log(`FAILED ${option.toUpperCase()}: ${name}: ${why}`);
  }
};
const WARNING =
  "Only enter a code you started yourself here. Never enter a code someone sent you, it would hand them your Minecraft account.";

try {
  for (option of ["a", "c"]) {
    shot = 0;
    await load(page, file, { topic: "d8", o: option, w: width, t: theme });
    await page.waitForTimeout(800);
    await step("all-bots", async () => {
      expect(await has("bots"), "the list of bots isn't there");
    });
    await step("the-two-cards", async () => {
      await press("add-a-bot");
      await app(page)
        .getByRole("button", { name: /^Bedrock/ })
        .click();
    });
    if (option === "a") {
      await step("told-once", async () => {
        await press("next");
        const text = await said();
        expect(
          text.includes("only for servers that allow bots"),
          "the sentence about servers is missing",
        );
        expect(text.includes("No signs"), "the gaps aren't named");
      });
    }
    await step("the-code", async () => {
      await press("next");
      expect((await said()).includes(WARNING), "the user's sentence at the code isn't there whole");
      await press("signer-friend");
      expect(await has("linked"), "nothing was linked");
    });
    await step("the-server", async () => {
      await press("next");
      if (option === "c") {
        expect(
          (await named(page, "server-gravel").getAttribute("aria-disabled")) === "true",
          "a server on the list can be chosen in C",
        );
      }
      await press("server-hugo");
    });
    await step("the-job", async () => {
      await press("next");
      if (option === "c") {
        expect(
          (await named(page, "job-auction-sign").getAttribute("aria-disabled")) === "true",
          "the auction by the sign can be chosen in C",
        );
        expect(await has("job-needs"), "a locked job doesn't say why");
      }
      await press("job-sell");
    });
    if (option === "c") {
      await step("what-works-here", async () => {
        await press("next");
        const text = await said();
        expect(
          text.includes("Tried with a Bedrock bot on 2026-12-29"),
          "it doesn't say it was tried",
        );
        expect(!/\b(safe|guaranteed|always)\b/i.test(text), "it says safe, guaranteed or always");
      });
    }
    await step("the-bot-is-added", async () => {
      await press("next");
      expect(await has("bot-head"), "the bot's page didn't open");
      const text = await said();
      expect(
        text.includes("can't be played as in this version"),
        "playing isn't said to be missing",
      );
      expect(
        text.includes("has no live view in this version"),
        "the view isn't said to be missing",
      );
      expect(!text.includes("Java Edition"), "the page names Java Edition");
      expect(text.includes("stop the bot first"), "“stop the bot first” isn't there");
    });
    await step("it-sells", async () => {
      await press("start");
      expect((await said()).includes("not known yet"), "the menu isn't “not known yet” at first");
      await page.waitForTimeout(4_600);
      expect(
        (await named(page, "menu-keeps").innerText()).includes("yes"),
        "the menu doesn't say yes after the first sale",
      );
    });
    await step("behind-the-mark", async () => {
      await press("edition-mark");
      const text = await said();
      expect(
        option === "a"
          ? text.includes("No anvils")
          : text.includes("Auction") || text.includes("Sell"),
        "the mark opens nothing about this bot",
      );
      await press("cancel");
    });
    await step("its-owner-tries-to-join", async () => {
      const before = await named(page, "bot-head").first().innerText();
      await press("own-toggle");
      await press("happen-owner");
      expect(
        (await named(page, "bot-head").first().innerText()) === before,
        "the bot's page changed",
      );
    });
    await step("a-kick-that-reads-like-the-app", async () => {
      await press("happen-kick-app");
      expect(await has("server-said"), "the server's words aren't shown as the server's");
      await page.waitForTimeout(3_000);
      expect(await has("start"), "it isn't stopped any more");
      expect(
        (await named(page, "bot-head").first().innerText()).includes("Kicked"),
        "it started again by itself",
      );
    });
    await step("a-long-kick-is-cut", async () => {
      await press("start");
      await press("happen-kick-long");
      expect(await has("said-whole"), "the long words aren't cut");
    });
    await step("the-same-account-on-the-same-server", async () => {
      await press("add-a-bot");
      await app(page)
        .getByRole("button", { name: /^Bedrock/ })
        .click();
      await press("next");
      if (option === "a") {
        await press("next");
      }
      await press("signer-own");
      expect(await has("same-player"), "the sentence about the same player isn't there");
      await press("next");
      await press("server-hugo");
      await press("next");
      await press("job-afk");
      await press("next");
      if (option === "c") {
        await press("next");
      }
      await press("start");
      expect(await has("same-player-ask"), "it started without the warning");
      await picture("the-warning");
      await press("leave-it");
      expect(await has("start"), "“Leave it” started it");
    });
    await step("an-account-without-xbox", async () => {
      await press("add-a-bot");
      await app(page)
        .getByRole("button", { name: /^Bedrock/ })
        .click();
      await press("next");
      if (option === "a") {
        await press("next");
      }
      await press("signer-no-xbox");
      expect(await has("no-xbox"), "it doesn't say that the account has no Xbox profile");
      expect(await named(page, "next").isDisabled(), "it can go on without an account");
    });
    await step("a-java-account-sees-no-bedrock-page", async () => {
      await press("back");
      if (option === "a") {
        await press("back");
      }
      await app(page).getByRole("button", { name: /^Java/ }).click();
      await press("next");
      expect(await has("code-warning"), "Java doesn't lead straight to the code");
      expect(!(await has("only-for")), "the sentence about Bedrock stands on a Java account's way");
    });
  }
} finally {
  await browser.close();
}
console.log(problems.length === 0 ? "\nNothing failed." : `\n${problems.length} failed:`);
for (const one of problems) {
  console.log(`  ${one}`);
}
process.exit(problems.length === 0 ? 0 : 1);
