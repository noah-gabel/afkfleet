// The short check of the decided live view and of playing (T-10, D7-1): the room opens with the bot's eyes
// large and the map small, a press on the small one swaps them and is kept, a PC that can't draw in 3D has the
// map alone, and the task is done once. A picture of each step goes into target/shots/d7-look/.
//   node scripts/look-d7.mjs [mine] [light] [1100]
import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { game, joined, make, press } from "./d7.mjs";
import { app, chromium, FILE, load, MINE, named } from "./edge.mjs";

const words = process.argv.slice(2);
const file = words.includes("mine") ? MINE : FILE;
const theme = words.includes("light") ? "light" : "dark";
const width = words.includes("1100") ? "1100" : "800";
const out = join(import.meta.dirname, "../target/shots/d7-look");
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
const widthOf = async (name) => (await named(page, name).first().boundingBox())?.width ?? 0;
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
    problems.push(`${name}: ${why}`);
    console.log(`FAILED ${name}: ${why}`);
  }
};
const open = async (more = {}) => {
  await load(page, file, { topic: "d7", w: width, t: theme, ...more });
  await page.waitForTimeout(1800);
};

try {
  await open();
  await step("opens-eyes-large", async () => {
    expect(await has("view-eyes-box"), "what the bot sees isn't there");
    expect(await has("view-map-box"), "the map isn't there");
    expect(
      (await widthOf("view-eyes-box")) > (await widthOf("view-map-box")),
      "the bot's eyes aren't the large picture",
    );
    expect((await said()).includes("Fieldmouse"), "who's near isn't said in words");
  });
  await step("map-large", async () => {
    await press(page, "view-swap");
    await page.waitForTimeout(500);
    expect(
      (await widthOf("view-map-box")) > (await widthOf("view-eyes-box")),
      "a press on the small picture didn't make the map large",
    );
  });
  await step("kept-in-another-room", async () => {
    await press(page, "room-job");
    await press(page, "room-view");
    await page.waitForTimeout(1200);
    expect(
      (await widthOf("view-map-box")) > (await widthOf("view-eyes-box")),
      "the choice wasn't kept over a visit to another room",
    );
  });
  await step("eyes-large-again", async () => {
    await press(page, "view-swap");
    await page.waitForTimeout(500);
    expect(
      (await widthOf("view-eyes-box")) > (await widthOf("view-map-box")),
      "a second press didn't bring the bot's eyes back",
    );
  });
  await step("what-they-leave-out", async () => {
    await press(page, "view-about");
    const text = await said();
    expect(text.includes("open to the sky or to BerryBot"), "the map's rule isn't said");
    await press(page, "close-about");
  });
  await step("fills-the-window", async () => {
    await press(page, "fill-window");
    await page.waitForTimeout(500);
    await picture("filled");
    await press(page, "fill-window");
  });
  await step("they-play", async () => {
    await joined(page);
    expect(await has("give-back"), "“Give it back” isn't there");
  });
  await step("given-back-away-from-its-spot", async () => {
    await game(page, "Walk 40 blocks away");
    await press(page, "give-back");
    await page.waitForTimeout(800);
    const text = await said();
    expect(text.includes("40 blocks from its spot"), "the hand-back doesn't say where it is");
    expect(await has("use-here"), "“Use where it stands now” isn't offered");
  });
  await open();
  await step("sam-plays", async () => {
    await make(page, "sam plays as this bot");
    await page.waitForTimeout(600);
    expect((await said()).includes("sam"), "who plays isn't said");
  });
  await open({ view: "pc:not" });
  await step("a-pc-that-cant-draw-in-3d", async () => {
    expect(!(await has("view-eyes-box")), "the bot's eyes are still asked for");
    expect(await has("view-only-map"), "nothing says why there's only the map");
    expect(!(await has("view-swap")), "there's still something to swap");
  });
  await open({ view: "pc:slowly" });
  await step("a-slow-pc", async () => {
    expect(
      (await widthOf("view-eyes-box")) > (await widthOf("view-map-box")),
      "a slow PC doesn't keep the bot's eyes large",
    );
  });
  await open({ view: "edition:bedrock" });
  await step("a-bedrock-bot", async () => {
    expect(
      (await said()).includes("A Bedrock bot has no live view in this version."),
      "a Bedrock bot's room doesn't say that it has no view",
    );
  });
  await open({ right: "control" });
  await step("with-control", async () => {
    expect(!(await has("view-eyes-box")), "there's a picture below Manage");
    expect(!(await has("view-map-box")), "there's a map below Manage");
  });
} finally {
  await browser.close();
}
console.log(problems.length === 0 ? "Nothing failed." : `${problems.length} failed:`);
for (const one of problems) {
  console.log(`  ${one}`);
}
process.exit(problems.length === 0 ? 0 : 1);
