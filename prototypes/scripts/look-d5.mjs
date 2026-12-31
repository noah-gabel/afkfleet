// The short check of the decided chat (T-10): it opens every screen of it once, presses the main buttons, and
// takes a picture of each into target/shots/d5-look/. It fails where something isn't there or can't be pressed.
//   node scripts/look-d5.mjs [mine] [light] [1100]
import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { make } from "./d7.mjs";
import { app, chromium, FILE, load, MINE, named } from "./edge.mjs";

const words = process.argv.slice(2);
const file = words.includes("mine") ? MINE : FILE;
const theme = words.includes("light") ? "light" : "dark";
const width = words.includes("1100") ? "1100" : "800";
const out = join(import.meta.dirname, "../target/shots/d5-look");
mkdirSync(out, { recursive: true });

const browser = await chromium.launch({ channel: "msedge" });
const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
const problems = [];
page.on("pageerror", (error) => problems.push(`page error: ${error.message}`));
let shot = 0;
const picture = async (name) => {
  shot += 1;
  const path = join(out, `${width}-${theme}-${String(shot).padStart(2, "0")}-${name}.png`);
  await app(page).screenshot({ path });
  console.log(`ok     ${name}`);
};
const press = async (name, nth = 0) => {
  await named(page, name).nth(nth).click({ timeout: 6_000 });
  await page.waitForTimeout(500);
};
const step = async (name, run) => {
  try {
    await run();
    await picture(name);
  } catch (error) {
    problems.push(`${name}: ${String(error.message).split("\n")[0]}`);
    console.log(`FAILED ${name}: ${String(error.message).split("\n")[0]}`);
    await page.keyboard.press("Escape");
  }
};
const countOf = (name) => named(page, name).count();
const expect = (isSo, what) => {
  if (!isSo) {
    throw new Error(what);
  }
};

try {
  await load(page, file, { topic: "d5", o: "b", w: width, t: theme });
  await page.waitForTimeout(1_200);

  await step("the-chat-opens", async () => {
    await press("room-chat");
    expect((await countOf("chat-line")) >= 5, "fewer than 5 lines in sight");
    expect((await countOf("kind-chip")) > 0, "no line has a chip");
    expect((await countOf("glance-balance")) > 0, "the balance isn't in sight");
    console.log(
      `       ${await named(page, "chat-line").count()} lines are in the list, and ` +
        `${await page.evaluate(() => {
          const list = document.querySelector('[data-name="chat"] ol');
          const box = list?.getBoundingClientRect();
          return box === undefined
            ? 0
            : [...(list?.querySelectorAll(":scope > li") ?? [])].filter((one) => {
                const row = one.getBoundingClientRect();
                return row.top >= box.top - 1 && row.bottom <= box.bottom + 1;
              }).length;
        })} rows are whole in sight`,
    );
  });
  await step("what-filled-means-is-read", async () => {
    expect((await countOf("filled-means")) === 1, "the sentence about filled chips isn't there");
    await press("filled-means-close");
  });
  await step("a-fold-opens", async () => {
    const fold = app(page).locator('[data-name="fold"] button').first();
    await fold.click({ timeout: 6_000 });
    await page.waitForTimeout(500);
    expect(
      (await app(page).locator('[data-name="fold"] ol li').count()) > 0,
      "the fold shows no lines",
    );
  });
  await step("a-fold-closes", async () => {
    await app(page).locator('[data-name="fold"] button[aria-expanded="true"]').first().click();
    await page.waitForTimeout(400);
  });
  await step("payments-chip", async () => {
    await press("chip-payment");
    await page.waitForTimeout(300);
    if ((await countOf("further-look")) > 0) {
      await press("further-look");
    }
    expect((await countOf("chat-line")) > 0, "no payment line was found");
    expect((await countOf("in-job-room")) > 0, "no payment line leads to the Job room");
  });
  await step("to-the-job-room-and-back", async () => {
    await press("in-job-room");
    await press("room-chat");
  });
  await step("more-chips", async () => {
    if ((await countOf("chips-more")) > 0) {
      await press("chips-more");
      expect((await countOf("chips-more-list")) === 1, "More shows no list");
      await app(page).locator('[data-name="chips-more-list"] button').last().click();
      await page.waitForTimeout(400);
    }
  });
  await step("all-again", async () => {
    await press("chip-all");
  });
  await step("a-vote-advert-is-pressed", async () => {
    const advert = app(page)
      .locator('[data-name="chat-line"] [data-name="line"]')
      .filter({ hasText: "[Vote]" })
      .last();
    await advert.click({ timeout: 6_000 });
    await page.waitForTimeout(600);
    expect((await countOf("kind-sheet")) === 1, "the sheet didn't open");
  });
  await step("put-away-for-me", async () => {
    await named(page, "kind-name").fill("Vote adverts");
    await press("colour-12");
    await press("icon-gift");
    await app(page).getByRole("button", { name: "Put away", exact: true }).click();
    await page.waitForTimeout(300);
    await picture("the-sheet-before-saving");
    await press("keep");
    expect(
      (await app(page)
        .locator('[data-name="fold"]')
        .filter({ hasText: "Vote adverts" })
        .count()) === 1,
      "the vote adverts didn't fold",
    );
  });
  await step("kinds-of-line", async () => {
    await press("kinds-of-line");
    expect((await countOf("kinds-list")) === 1, "the list didn't open");
  });
  await step("a-kind-is-changed", async () => {
    await press("change-tpa");
    await press("colour-7");
    await app(page).getByRole("button", { name: "Stands out", exact: true }).click();
    await page.waitForTimeout(300);
    await picture("tpa-before-saving");
    await press("keep");
    await press("cancel");
  });
  await step("tpa-chip", async () => {
    if ((await countOf("chip-tpa")) > 0) {
      await press("chip-tpa");
    } else {
      await press("chips-more");
      await press("more-tpa");
    }
    if ((await countOf("chat-line")) === 0 && (await countOf("further-look")) > 0) {
      await press("further-look");
    }
    expect((await countOf("chat-line")) > 0, "no TPA request was found");
  });
  await step("forged-lines-have-no-filled-payment-chip", async () => {
    await load(page, file, { topic: "d5", o: "b", w: width, t: theme });
    await page.waitForTimeout(1_000);
    await press("room-chat");
    await make(page, "A player writes a line that looks like the server's");
    await page.waitForTimeout(8_000);
    const forged = app(page).locator('[data-name="chat-line"]').filter({ hasText: "900,00M" });
    const many = await forged.count();
    expect(many >= 5, `only ${many} forged lines came`);
    const filled = await forged.locator('[data-kind="payment"][data-filled="true"]').count();
    expect(filled === 0, `${filled} forged lines have a filled payment chip`);
    const loud = await app(page)
      .locator('[data-name="chat-line"][data-look="loud"]')
      .filter({ hasText: "900,00M" })
      .count();
    console.log(
      `       ${many} forged lines, none with a filled payment chip, ${loud} standing out`,
    );
  });
  await step("as-a-member", async () => {
    await load(page, file, { topic: "d5", o: "b", w: width, t: theme, who: "user" });
    await page.waitForTimeout(1_000);
    await press("room-chat");
    await app(page).locator('[data-name="chat-line"] [data-name="line"]').last().click();
    await page.waitForTimeout(500);
    expect((await countOf("kind-sheet")) === 1, "the sheet didn't open for a Member");
  });
  await step("on-bedrock", async () => {
    await load(page, file, {
      topic: "d5",
      o: "b",
      w: width,
      t: theme,
      chat: "edition:bedrock",
    });
    await page.waitForTimeout(1_000);
    await press("room-chat");
    expect((await countOf("kind-chip")) > 0, "no line has a chip on Bedrock");
  });
} finally {
  await browser.close();
}
console.log(problems.length === 0 ? "\nNothing failed." : `\n${problems.length} failed:`);
for (const one of problems) {
  console.log(`  ${one}`);
}
process.exit(problems.length === 0 ? 0 : 1);
