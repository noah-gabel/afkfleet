// Pictures of the app's screens, to look at: `node scripts/pictures.mjs <size> <theme> [screen…]`, sizes `800`, `1100`
// and `wide` (a window of 2560 pixels). `--friends` takes the friends' file, and `--sheet` also puts four screens on
// each picture. They show Mojang's textures in the user's own file, so they stay in `target/`. It's also the short
// check: a screen that doesn't open or an error of the page's ends it with a failure.
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { app, chromium, FILE, load, MINE, named } from "./edge.mjs";

const args = process.argv.slice(2);
const flags = new Set(args.filter((one) => one.startsWith("--")));
const [size = "1100", theme = "dark", ...only] = args.filter((one) => !one.startsWith("--"));
const WINDOWS = {
  800: { width: 1000, height: 860, w: "800" },
  1100: { width: 1300, height: 900, w: "1100" },
  wide: { width: 2560, height: 1440, w: "fill" },
};
const { w, ...viewport } = WINDOWS[size];
const file = flags.has("--friends") ? FILE : MINE;
const out = join(dirname(fileURLToPath(import.meta.url)), `../target/shots/${size}-${theme}`);

const press =
  (name, nth = 0) =>
  (page) =>
    named(page, name).nth(nth).click({ timeout: 6_000 });
const bot = (name) => (page) =>
  app(page)
    .locator(`[data-name="bot-row"][aria-label^="${name},"]`)
    .first()
    .click({ timeout: 6_000 });
const button = (name) => (page) =>
  app(page)
    .getByRole("button", { name })
    .filter({ visible: true })
    .last()
    .click({ timeout: 6_000 });
const close = (page) => page.keyboard.press("Escape");
const wait = (ms) => (page) => page.waitForTimeout(ms);
/** Something of the bar's "Make it happen". */
const make = (label) => async (page) => {
  await page.locator('[data-slot="make-it-happen"] > button').click({ timeout: 6_000 });
  await page
    .locator('[data-slot="make-it-happen"]')
    .getByRole("button", { name: label })
    .first()
    .click({ timeout: 6_000 });
};

/** Each person's walk: what it takes to the next screen, and what that one is called. */
const WALKS = {
  member: {
    who: "user",
    steps: [
      ["home", wait(500)],
      ["bot-job", bot("BerryBot")],
      ["bot-inventory", press("room-inventory")],
      ["bot-chat", press("room-chat")],
      ["bot-view", press("room-view"), wait(2_500)],
      ["bot-example", bot("AfkBot1"), press("room-job")],
      ["bot-stopped", bot("SpareAlt")],
      ["bot-bedrock", bot("MossyFox7")],
      ["bot-bedrock-view", press("room-view")],
      ["bot-new", bot("SproutBot")],
      ["bot-shared", bot("Miner_2"), press("room-job")],
    ],
  },
  places: {
    who: "user",
    steps: [
      ["accounts", press("nav-accounts")],
      ["account", press("open-account", 1)],
      ["share", close, press("open-account"), press("share-account")],
      ["servers", close, close, press("nav-servers")],
      ["server", press("open-server-row")],
      ["preset-shipped", close, press("open-shipped-row")],
      ["preset-own", press("nav-servers"), press("open-own-row")],
      ["preset-new", press("nav-servers"), press("new-preset")],
      ["profile", press("user-menu"), button("Profile")],
      ["connection", press("user-menu"), button("Connection")],
      ["add-bot", press("add-bot")],
      ["add-bot-code", press("edition-java")],
    ],
  },
  owner: {
    who: "admin",
    steps: [
      ["owner-home", wait(500)],
      ["people", press("nav-admin")],
      ["person", press("open-person", 2)],
      ["shared", close, press("open-shared")],
      ["invites-earlier", close, press("open-earlier")],
      ["machines", close, press("admin-machines")],
      ["machine-add", press("add-machine-button")],
      ["machine-on", close, press("open-machine")],
      ["machine-off", press("back"), press("open-machine", 1)],
      ["audit", press("nav-admin"), press("admin-audit")],
      ["audit-entry", press("open-entry", 3)],
      ["owner-servers", close, press("nav-servers")],
      ["owner-server", press("open-server-row", 3)],
      ["kicks", press("open-kicks")],
      ["player-lines", close, close, press("open-server-row"), press("players-lines")],
      ["form", press("add-form")],
    ],
  },
  // D10: making a job. The one that's shared, with the parts a friend sees, then the script and trying it.
  maker: {
    who: "admin",
    steps: [
      ["workshop", press("nav-workshop")],
      ["job-new", press("new-job")],
      ["job-friends", close, press("script-row")],
      ["job-part", press("part-row")],
      ["job-does", close, button("What it does")],
      ["job-try", button("Try it")],
      ["job-empty", press("nav-workshop"), press("new-job"), button("With a script")],
    ],
  },
  makerOnPage: {
    who: "admin",
    more: { make: "page" },
    steps: [
      ["page-friends", press("nav-workshop"), press("script-row")],
      ["page-part", press("page-part", 1)],
    ],
  },
  // What goes wrong, and what the app says then.
  trouble: {
    who: "user",
    steps: [
      ["hitch", bot("AfkBot1"), make("Its server lets in only")],
      ["change-server", press("change-server-button")],
      ["lost", close, make("The connection to the fleet drops")],
      ["update", make("All of that is over"), make("There's a newer afkfleet"), wait(300)],
      ["wrong-codes", press("all-bots"), make("Somebody has your password")],
      ["certificate", make("The server shows another certificate"), button("Look at it")],
    ],
  },
  newcomer: { who: "new", steps: [["door", wait(500)]] },
};

const wanted = ([name]) => only.length === 0 || only.includes(name);
const failed = [];

async function walk(browser, id) {
  const { who, steps, more = {} } = WALKS[id];
  if (!steps.some(wanted)) {
    return [];
  }
  const context = await browser.newContext({ viewport, deviceScaleFactor: 1 });
  const page = await context.newPage();
  page.on("pageerror", (error) => failed.push(`${id}: ${error.message}`));
  page.on("console", (said) => {
    if (said.type() === "error") {
      failed.push(`${id}: ${said.text()}`);
    }
  });
  await load(page, file, { who, w, t: theme, tools: "open", ...more });
  const made = [];
  for (const [name, ...does] of steps) {
    try {
      for (const one of does) {
        await one(page);
        await page.waitForTimeout(120);
      }
      await page.waitForTimeout(450);
    } catch (error) {
      failed.push(`${name}: ${error.message.split("\n")[0]}`);
      await close(page);
    }
    if (wanted([name])) {
      const path = join(out, `${name}.png`);
      await app(page).screenshot({ path });
      made.push({ name, path });
    }
  }
  await context.close();
  return made;
}

mkdirSync(out, { recursive: true });
const browser = await chromium.launch({ channel: "msedge" });
const all = (await Promise.all(Object.keys(WALKS).map((id) => walk(browser, id)))).flat();
if (flags.has("--sheet")) {
  const page = await browser.newPage({ viewport: { width: 1640, height: 1240 } });
  for (let at = 0; at < all.length; at += 4) {
    const four = all.slice(at, at + 4);
    const html = `<body style="margin:8px;background:#777;font:14px sans-serif;display:grid;grid-template-columns:1fr 1fr;gap:8px">${four
      .map(
        ({ name, path }) =>
          `<div><b>${name}</b><br><img style="width:100%" src="${pathToFileURL(path).href}"></div>`,
      )
      .join("")}</body>`;
    const sheet = join(out, `sheet-${at / 4 + 1}.html`);
    writeFileSync(sheet, html);
    await page.goto(pathToFileURL(sheet).href);
    await page.screenshot({ path: sheet.replace(".html", ".png"), fullPage: true });
    console.log(`sheet-${at / 4 + 1}: ${four.map(({ name }) => name).join(", ")}`);
  }
}
await browser.close();
console.log(`${all.length} pictures in ${out}`);
if (failed.length > 0) {
  console.log(`FAILED\n${failed.join("\n")}`);
  process.exitCode = 1;
}
