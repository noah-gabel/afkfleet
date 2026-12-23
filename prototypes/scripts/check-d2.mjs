// Checks what D2's decision says has to hold, in the installed Edge: nothing changes its place by itself
// under the pointer, a number that changes by itself doesn't roll and one that rolls never jumps, "Pause
// updates" holds the chat and the timeline, a sheet with a secret leaves nothing behind, the way back goes
// one screen at a time, and the faults that were found once stay fixed.
//
// Run `pnpm single` first, then: `node scripts/check-d2.mjs [name …]`, with no name for all of them, or
// `--file=<path>` for another build. It ends with an error if one doesn't hold.
import { resolve } from "node:path";
import process from "node:process";
import { app, askedOf, chromium, FILE as FRIENDS, linkTo, load, named } from "./edge.mjs";

const checks = {
  still,
  offer,
  "in-place": inPlace,
  rolling,
  pause,
  secret,
  ids,
  "closing-sheet": closingSheet,
  back,
  "fold-layout": foldLayout,
  "reduce-motion": reduceMotion,
  power,
  titles,
  payout,
  "auction-time": auctionTime,
  settings,
  alternatives,
  "a-result-stays": aResultStays,
};

const given = process.argv.slice(2);
const names = given.filter((one) => !one.startsWith("--"));
const [option, ...more] = given.filter((one) => one.startsWith("--"));
if (more.length > 0 || (option !== undefined && !option.startsWith("--file="))) {
  throw new Error(`there's no ${[option, ...more].join(" ")}: there's only --file=<path>`);
}
const asked = askedOf(Object.keys(checks), names);
/** An older build doesn't say which settings it knows. */
const isOther = option !== undefined;
const FILE = isOther ? resolve(option.slice("--file=".length)) : FRIENDS;

const browser = await chromium.launch({ channel: "msedge" });

/** A page of the prototype with `choices` in its address, and the errors on it. */
async function open(choices, { reduced = false } = {}) {
  const page = await browser.newPage({
    viewport: { width: 1420, height: 900 },
    reducedMotion: reduced ? "reduce" : "no-preference",
  });
  page.on("pageerror", (error) => process.stdout.write(`an error on the page: ${error}\n`));
  const all = { topic: "d3", o: "a", who: "admin", w: 1100, ...choices };
  await (isOther ? page.goto(linkTo(FILE, all)) : load(page, FILE, all));
  await page.waitForTimeout(400);
  return page;
}
const button = (page, name) =>
  app(page).getByRole("button", { name }).filter({ visible: true }).first();
/** Presses a motion's Play in the tuning panel without the pointer, which stays where it is. */
const play = (page, name) =>
  page.evaluate((label) => {
    const rows = [...document.querySelectorAll('[data-slot="tuning-panel"] li')];
    const row = rows.find((one) => one.querySelector(".font-semibold")?.textContent === label);
    [...row.querySelectorAll("button")].at(-1).click();
  }, name);

/** Where every control and card of the app is laid out, by what it's called. */
const places = (page, scope) =>
  page.evaluate((within) => {
    const found = {};
    const around = document.querySelector(within);
    const frame = document.querySelector('[data-slot="app-window"]').getBoundingClientRect();
    for (const one of around.querySelectorAll("button, article, li[data-key]")) {
      const { left, top, width, height } = one.getBoundingClientRect();
      if (width > 0 && one.closest("[data-ghost]") === null && one.dataset.name !== "order-offer") {
        const card = one.closest("li[data-key]")?.dataset.key ?? "";
        const name = `${card} ${one.tagName.toLowerCase()} ${one.dataset.key ?? one.dataset.name ?? one.textContent}`;
        found[name] = [left - frame.left, top - frame.top, height];
      }
    }
    return found;
  }, scope);
const moved = (before, after) =>
  Object.entries(before).flatMap(([name, was]) => {
    const now = after[name];
    const far =
      now === undefined ? 0 : Math.max(...was.slice(0, 2).map((one, i) => Math.abs(one - now[i])));
    return far > 0.6 ? [`${name} goes ${far.toFixed(1)} px`] : [];
  });

const OVERVIEW = '[data-name="overview"]';
const COLUMN = '[data-name="column"]';
const orderOf = (page, scope) =>
  page.evaluate(
    (within) =>
      [...document.querySelector(within).querySelectorAll("li[data-key]")]
        .filter((one) => one.closest("[data-ghost]") === null)
        .map((one) => one.dataset.key)
        .filter((one) => !["sell", "auction", "payout"].includes(one)),
    scope,
  );

/** With the pointer on it, a bot that needs its person moves nothing, and neither do ten busy seconds. */
async function still() {
  const found = [];
  for (const w of [800, 1100]) {
    for (const [scope, over] of [
      [OVERVIEW, "overview-summary"],
      [COLUMN, "all-bots"],
    ]) {
      const page = await open({ w, panel: "open" });
      await showPanel(page);
      await named(page, over).first().hover();
      await page.waitForTimeout(200);
      const before = await places(page, scope);
      await play(page, "Move, don't jump");
      const seen = new Set();
      for (let i = 0; i < 8; i += 1) {
        await page.waitForTimeout(100);
        for (const one of moved(before, await places(page, scope))) {
          seen.add(one.replace(/ goes .*/, " moves"));
        }
      }
      found.push(...[...seen].slice(0, 3).map((one) => `${w}, ${scope}: ${one}`));
      await page.close();
      const busy = await open({ w, time: "fast" });
      await named(busy, over).first().hover();
      await busy.waitForTimeout(200);
      const start = await places(busy, scope);
      const shifted = new Set();
      for (let i = 0; i < 40; i += 1) {
        await busy.waitForTimeout(250);
        for (const one of moved(start, await places(busy, scope))) {
          shifted.add(one);
        }
      }
      found.push(
        ...[...shifted].slice(0, 4).map((one) => `${w}, ${scope}, ten busy seconds: ${one}`),
      );
      await busy.close();
    }
  }
  return found;
}

/** The tuning panel, open. */
async function showPanel(page) {
  if ((await page.locator('[data-slot="tuning-panel"]').count()) === 0) {
    await page.getByRole("button", { name: /^Tuning/ }).click();
    await page.waitForTimeout(200);
  }
}

/** The new order is offered where the person is, taken with a press, and comes by itself once they leave. */
async function offer() {
  const found = [];
  for (const [scope, over] of [
    [OVERVIEW, "overview-summary"],
    [COLUMN, "all-bots"],
  ]) {
    const page = await open({});
    await showPanel(page);
    await named(page, over).first().hover();
    const was = (await orderOf(page, scope)).join();
    await play(page, "Move, don't jump");
    await page.waitForTimeout(500);
    const line = app(page).locator(`${scope} [data-name="order-offer"]`);
    if ((await line.count()) !== 1) {
      found.push(`${scope}: nothing offers the new order`);
      await page.close();
      continue;
    }
    if ((await orderOf(page, scope)).join() !== was) {
      found.push(`${scope}: the order changed under the pointer`);
    }
    await line.click();
    await page.waitForTimeout(500);
    if ((await orderOf(page, scope)).join() === was) {
      found.push(`${scope}: the offer changes nothing`);
    }
    await page.close();

    const other = await open({});
    await showPanel(other);
    await named(other, over).first().hover();
    await play(other, "Move, don't jump");
    await other.waitForTimeout(300);
    await other.mouse.move(700, 20);
    await other.waitForTimeout(500);
    if ((await orderOf(other, scope)).join() === was) {
      found.push(`${scope}: the order stays when the pointer has left`);
    }
    await other.close();
  }
  return found;
}

/** A balance that changes by itself: no digits on their way. After "Skip a day" they roll. */
async function inPlace() {
  const watch = (page, ms) =>
    page.evaluate(
      (long) =>
        new Promise((done) => {
          const seen = new Map();
          const begin = performance.now();
          const step = () => {
            for (const one of document.querySelectorAll('[data-name="balance"]')) {
              const key = one.closest("li[data-key]")?.dataset.key ?? "page";
              const all = seen.get(key) ?? [];
              seen.set(key, all);
              if (all.at(-1) !== one.innerText) all.push(one.innerText);
            }
            if (performance.now() - begin < long) requestAnimationFrame(step);
            else done([...seen]);
          };
          step();
        }),
      ms,
    );
  const page = await open({ time: "fast" });
  const byItself = await watch(page, 9_000);
  const found = [];
  const most = Math.max(...byItself.map(([, all]) => all.length));
  if (most < 2) {
    found.push("no balance changed in nine seconds: nothing was checked");
  }
  // A sale every few seconds is a handful of values; one that counts shows dozens.
  if (most > 12) {
    found.push(`a balance that changes by itself shows ${most} values in nine seconds: it counts`);
  }
  const own = watch(page, 900);
  await page.getByRole("button", { name: /^Skip a day/ }).click();
  const after = Math.max(...(await own).map(([, all]) => all.length));
  if (after < 6) {
    found.push(`after "Skip a day" a balance shows ${after} values: it doesn't count`);
  }
  await page.close();
  return found;
}

/** A second change in the same direction while the number still rolls. */
async function rolling() {
  const page = await open({});
  await showPanel(page);
  await button(page, /^BerryBot/).click();
  await page.waitForTimeout(500);
  const steps = await page.evaluate(async () => {
    const play = () => {
      const rows = [...document.querySelectorAll('[data-slot="tuning-panel"] li')];
      const row = rows.find((one) => one.querySelector(".font-semibold")?.textContent === "Roll");
      [...row.querySelectorAll("button")].at(-1).click();
    };
    const read = () =>
      Number(
        document
          .querySelector('[data-name="bot-page"] [data-name="balance"] dd')
          .firstElementChild.innerText.replace(/[^\d]/g, ""),
      );
    const all = [];
    const begin = performance.now();
    let pressed = 0;
    await new Promise((done) => {
      const step = () => {
        const now = performance.now() - begin;
        if (pressed === 0 || (pressed === 1 && now > 45)) {
          pressed += 1;
          play();
        }
        all.push([now, read()]);
        if (now < 900) requestAnimationFrame(step);
        else done();
      };
      requestAnimationFrame(step);
    });
    return all;
  });
  await page.close();
  // Never back, and never most of the way in one frame.
  const [first, last] = [steps[0][1], steps.at(-1)[1]];
  const found = [];
  for (const [i, [at, value]] of steps.entries()) {
    const before = steps[i - 1]?.[1] ?? first;
    if (value < before) {
      found.push(`${Math.round(at)} ms: from ${before} back to ${value}`);
    } else if (value - before > (last - first) * 0.2) {
      found.push(`${Math.round(at)} ms: from ${before} to ${value} in one frame`);
    }
  }
  // It reads "270,30M": two changes are 2 469 of its last digit.
  return last - first < 2_400 ? ["the balance didn't change twice", ...found] : found;
}

/** Paused, nothing in the chat and the timeline changes, and what comes is counted; then all of it comes. */
async function pause() {
  const page = await open({ time: "fast" });
  await button(page, /^BerryBot/).click();
  await page.waitForTimeout(400);
  const control = app(page).getByRole("switch", { name: "Pause updates" });
  if ((await control.count()) !== 1) {
    await page.close();
    return [`${await control.count()} controls called "Pause updates"`];
  }
  const read = () =>
    page.evaluate(() =>
      ["chat", "timeline"].map((name) =>
        [
          ...document.querySelectorAll(
            `[data-name="${name}"] :is([data-name="chat-line"], [data-name="event"])`,
          ),
        ]
          .filter((one) => one.closest("[data-ghost]") === null)
          .map((one) => one.innerText)
          .join("\n"),
      ),
    );
  await control.click();
  await page.waitForTimeout(400);
  const before = await read();
  await play2(page);
  await page.waitForTimeout(9_000);
  const found = [];
  const during = await read();
  for (const [i, name] of ["chat", "timeline"].entries()) {
    if (during[i] !== before[i]) {
      const [was, is] = [before[i].split("\n"), during[i].split("\n")];
      const at = was.findIndex((one, line) => one !== is[line]);
      found.push(`the ${name} changed while it's paused: "${was[at]}" to "${is[at]}"`);
    }
  }
  const fresh = named(page, "new-count");
  if ((await fresh.count()) !== 1 || !/^[\d,.]+ new$/.test(await fresh.innerText())) {
    found.push("what came meanwhile isn't counted");
  }
  await app(page).locator('[data-name="chat-input"]').fill("still here");
  await page.keyboard.press("Enter");
  await page.waitForTimeout(300);
  if (!(await read())[0].endsWith("still here")) {
    found.push("what the person says isn't shown while it's paused");
  }
  await control.click();
  await page.waitForTimeout(400);
  const after = await read();
  if (after[0] === during[0] || after[1] === during[1]) {
    found.push("switched off, not everything came in");
  }
  await page.close();
  return found;
}
/** Something for the timeline as well. */
const play2 = (page) => page.getByRole("button", { name: /^Skip to the next payout/ }).click();

/** The Microsoft code: once its sheet is closed, not a trace of it is on the page, in the same moment. */
async function secret() {
  const found = [];
  for (const m of [1, 2, 3]) {
    const page = await open({ m });
    await button(page, /^Sign .*in again|^Sign in/).click();
    await page.waitForTimeout(500);
    const code = await page.evaluate(
      () => document.querySelector('[role="dialog"] .font-mono')?.textContent ?? null,
    );
    if (code === null) {
      found.push(`motion ${m}: no code found`);
    }
    const left = await page.evaluate(async (text) => {
      document.querySelector('[role="dialog"] button[aria-label="Close"]').click();
      await new Promise((done) => queueMicrotask(() => queueMicrotask(() => queueMicrotask(done))));
      const there = () =>
        document.body.innerHTML.includes(text) ||
        document.querySelector('[role="dialog"]') !== null;
      const first = there();
      await new Promise((done) => requestAnimationFrame(done));
      return first || there();
    }, code);
    if (left) {
      found.push(`motion ${m}: still on the page after it's closed`);
    }
    await page.close();
  }
  return found;
}

/** No copy that's seen leaving keeps an ID, and no ID is there twice. */
async function ids() {
  const page = await open({});
  await button(page, /^BerryBot/).click();
  await page.waitForTimeout(400);
  await named(page, "change-job").click();
  await page.waitForTimeout(500);
  const found = await page.evaluate(async () => {
    const all = new Set();
    document.querySelector('[role="dialog"] button[aria-label="Close"]').click();
    for (let i = 0; i < 12; i += 1) {
      await new Promise((done) => requestAnimationFrame(done));
      const kept = document.querySelectorAll("[data-ghost] [id], [data-ghost][id]");
      if (kept.length > 0) {
        all.add(`${kept.length} IDs in a copy that leaves`);
      }
    }
    return [...all].slice(0, 1);
  });
  await page.close();
  return found;
}

/** A sheet that's closing when everything around it goes away is given up, not kept for good. */
async function closingSheet() {
  const page = await open({ m: 1 });
  const cdp = await page.context().newCDPSession(page);
  await cdp.send("HeapProfiler.enable");
  const detached = async () => {
    await cdp.send("HeapProfiler.collectGarbage");
    const { result } = await cdp.send("Runtime.evaluate", {
      expression: "HTMLDivElement.prototype",
    });
    const { objects } = await cdp.send("Runtime.queryObjects", {
      prototypeObjectId: result.objectId,
    });
    const { result: many } = await cdp.send("Runtime.callFunctionOn", {
      objectId: objects.objectId,
      functionDeclaration:
        'function () { return this.filter((one) => !one.isConnected && one.getAttribute("role") === "dialog").length; }',
      returnByValue: true,
    });
    return many.value;
  };
  for (let i = 0; i < 4; i += 1) {
    await button(page, /^BerryBot/).click();
    await page.waitForTimeout(300);
    await named(page, "change-job").click();
    await page.waitForTimeout(400);
    await page.evaluate(() => {
      document.querySelector('[role="dialog"] button[aria-label="Close"]').click();
    });
    await page.waitForTimeout(40);
    await page.getByRole("button", { name: /^Start over/ }).click();
    await page.waitForTimeout(700);
  }
  const left = await detached();
  await page.close();
  // React itself may hold the last one for a while.
  return left > 1 ? [`${left} closed sheets are still kept after four times "Start over"`] : [];
}

/** Back: the button, the keys and the mouse's side button, one screen at a time, never past the first. */
async function back() {
  const found = [];
  const page = await open({});
  const title = () => app(page).locator("h1").first().innerText();
  const press = {
    button: () => named(page, "back").click(),
    "Alt+Left": () => page.keyboard.press("Alt+ArrowLeft"),
    // Playwright has no side button: the events are the ones the browser sends for it.
    side: () =>
      page.evaluate(() => {
        for (const type of ["mousedown", "mouseup"]) {
          document
            .querySelector('[data-slot="app-window"] main')
            .dispatchEvent(new MouseEvent(type, { button: 3, bubbles: true, cancelable: true }));
        }
      }),
  };
  const rowTop = () =>
    named(page, "back-row").evaluate((one) => one.getBoundingClientRect().height);
  const headTop = () =>
    app(page)
      .locator("main h1")
      .first()
      .evaluate((one) => one.getBoundingClientRect().top);
  if ((await named(page, "back").count()) !== 0) {
    found.push("on the first screen it's offered");
  }
  const [height, top] = [await rowTop(), await headTop()];
  if (height !== 40) {
    found.push(`its row is ${height} px high`);
  }
  for (const [way, go] of Object.entries(press)) {
    // The overview, a bot, Accounts, the audit log, the bot again.
    await button(page, /^BerryBot/).click();
    await page.waitForTimeout(200);
    await named(page, "nav-accounts").click();
    await page.waitForTimeout(200);
    if (Math.abs((await headTop()) - top) > 1) {
      found.push(
        `Accounts' heading stands ${(await headTop()) - top} px lower than the overview's`,
      );
    }
    await named(page, "nav-admin").click();
    await named(page, "admin-audit").click();
    await page.waitForTimeout(200);
    await app(page).locator('[data-name="filters"] select').nth(2).selectOption("bot");
    await button(page, /^BerryBot/).click();
    await page.waitForTimeout(200);
    const seen = [await title()];
    const stops = [];
    for (let i = 0; i < 7; i += 1) {
      if ((await named(page, "back").count()) === 0) {
        break;
      }
      await go();
      await page.waitForTimeout(250);
      seen.push(await title());
      stops.push(await page.evaluate(() => document.activeElement?.tagName));
      if (i === 0) {
        const kind = await app(page).locator('[data-name="filters"] select').nth(2).inputValue();
        if (kind !== "bot") {
          found.push(`${way}: the audit log comes back without its filter`);
        }
      }
    }
    const wanted = "BerryBot, Admin, Admin, Accounts, BerryBot, Bots";
    if (seen.join(", ") !== wanted) {
      found.push(`${way}: ${seen.join(", ")} instead of ${wanted}`);
    }
    if (stops.some((one) => one !== "H1")) {
      found.push(`${way}: the focus is on ${stops.join(", ")}`);
    }
    // A script in the Workshop is a screen like any other, and no screen has a link back of its own.
    await named(page, "nav-workshop").click();
    await named(page, "script-row").first().click();
    await page.waitForTimeout(200);
    const links = await named(page, "back-button").count();
    if (links > 0) {
      found.push(`a script has ${links} link back of its own under "Back"`);
    }
    await go();
    await page.waitForTimeout(250);
    if ((await title()) !== "Workshop") {
      found.push(`${way}: from a script it leads to ${await title()}`);
    }
    if ((await named(page, "back").count()) > 0) {
      await go();
      await page.waitForTimeout(250);
    }
    // At the first screen it does nothing more.
    if (way !== "button") {
      await go();
      await page.waitForTimeout(200);
      if ((await title()) !== "Bots" || !page.url().includes("topic=d3")) {
        found.push(`${way}: it goes past the first screen`);
      }
    }
  }
  // A sheet isn't a screen.
  await button(page, /^BerryBot/).click();
  await named(page, "change-job").click();
  await page.waitForTimeout(400);
  await press["Alt+Left"]();
  await press.side();
  await page.waitForTimeout(200);
  if ((await page.locator('[role="dialog"]:not([data-ghost] *)').count()) !== 1) {
    found.push("under an open sheet it goes back");
  }
  await page.keyboard.press("Escape");
  await page.waitForTimeout(400);
  if ((await title()) !== "BerryBot") {
    found.push("closing a sheet goes back");
  }
  if ((await app(page).locator('main [data-name="back-button"]').count()) !== 0) {
    found.push("a screen has a back link of its own");
  }
  await page.close();
  return found;
}

/** The fold lays the page out once, and its cards never stand in the other number of columns meanwhile. */
async function foldLayout() {
  const found = [];
  for (const width of [930, 980, 1040]) {
    const page = await open({ w: "fill" });
    await page.setViewportSize({ width: width + 24, height: 900 });
    await page.waitForTimeout(400);
    await button(page, /^BerryBot/).click();
    await page.waitForTimeout(500);
    for (const way of ["there", "back"]) {
      const seen = await page.evaluate(async () => {
        const parts = document.querySelector('[data-name="bot-parts"]');
        const read = () =>
          `${parts.offsetWidth} px, ${getComputedStyle(parts).gridTemplateColumns.split(" ").length} columns`;
        const all = new Set();
        document.querySelector('[data-name="column-fold"]').click();
        const begin = performance.now();
        while (performance.now() - begin < 500) {
          await new Promise((done) => requestAnimationFrame(done));
          all.add(read());
        }
        return [...all];
      });
      if (seen.length > 1) {
        found.push(
          `${width} px, ${way}: ${seen.length} layouts, from ${seen[0]} to ${seen.at(-1)}`,
        );
      }
    }
    await page.close();
  }
  return found;
}

/** The PC's own setting is followed when it changes while the app is open. */
async function reduceMotion() {
  const page = await open({});
  const reads = () =>
    page.evaluate(
      () =>
        document.querySelector('[data-slot="app-window"]').getAttribute("data-reduced") ??
        document.querySelector('[data-slot="app-window"]').outerHTML.slice(0, 1200),
    );
  const before = await reads();
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.waitForTimeout(200);
  const after = await reads();
  await button(page, /^BerryBot/).click();
  await page.waitForTimeout(300);
  const moves = await page.evaluate(async () => {
    document.querySelector('[data-name="column-fold"]').click();
    await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
    return document.querySelector('[data-name="column"]').style.getPropertyValue("--fold");
  });
  await page.close();
  return [
    ...(before === after ? ["the window doesn't take it over"] : []),
    ...(moves === "0" || moves === "1" ? [] : [`the column still folds: ${moves}`]),
  ];
}

/** While a bot stops or starts its button is quiet, and only says what's happening. */
async function power() {
  const page = await open({});
  await button(page, /^BerryBot/).click();
  await page.waitForTimeout(400);
  const read = () =>
    app(page)
      .locator('[data-name="bot-header"] [data-name="power-button"]')
      .evaluate((one) => ({
        text: one.innerText.trim(),
        icons: [...one.querySelectorAll("svg")].filter(
          (svg) => svg.closest("[data-ghost]") === null,
        ).length,
        ground: getComputedStyle(one).backgroundColor,
        name: one.getAttribute("aria-label"),
      }));
  const found = [];
  const bright = await page.evaluate(() => {
    const probe = document.createElement("i");
    probe.className = "bg-primary";
    document.querySelector('[data-slot="app-window"]').append(probe);
    const ground = getComputedStyle(probe).backgroundColor;
    probe.remove();
    return ground;
  });
  for (const word of ["Stopping…", "Starting…"]) {
    await named(page, "bot-header").locator('[data-name="power-button"]').click();
    await page.waitForTimeout(450);
    const now = await read();
    if (now.text !== word) {
      found.push(`it says "${now.text}" instead of "${word}"`);
    }
    if (now.icons !== 0 || now.ground === bright) {
      found.push(`"${now.text}" with ${now.icons} pictures on ${now.ground}`);
    }
    if (!now.name.startsWith(word)) {
      found.push(`a screen reader hears "${now.name}"`);
    }
    await app(page)
      .getByRole("button", { name: word === "Stopping…" ? /^Start BerryBot/ : /^Stop BerryBot/ })
      .waitFor({ timeout: 20_000 });
  }
  await page.close();
  return found;
}

/** Every sheet a bot's page opens says in its title which bot it's about. */
async function titles() {
  const found = [];
  const walks = [
    ["d1", "e", [/^Change job/]],
    ["d3", "a", [/^Change job/]],
    ["d3", "a", [/^Change job/, /^Auction/]],
    ["d3", "a", [/^Change job/, /^Auction/, /^Pick (more )?items/]],
    ["d3", "a", [/^Change job/, /^Mine/]],
    ["d3", "a", [/^Settings$/]],
    ["d3", "a", [/^Settings$/, /^Change$/]],
    ["d3", "a", [/^What it sent/]],
    ["d3", "a", [/^Set up like/]],
    ["d3", "b", [/^Change template|^Change$/]],
    ["d3", "b", [/^Change template|^Change$/, /^Auction/]],
    ["d3", "c", [/^Add/]],
  ];
  for (const [topic, o, steps] of walks) {
    const page = await open({ topic, o, who: "user" });
    await button(page, /^BerryBot/).click();
    await page.waitForTimeout(300);
    for (const step of steps) {
      const sheets = app(page).getByRole("dialog");
      const many = await sheets.count();
      await (many > 0 ? sheets.nth(many - 1) : named(page, "bot-page"))
        .getByRole("button", { name: step })
        .filter({ visible: true })
        .first()
        .click({ timeout: 5_000 });
      await page.waitForTimeout(400);
    }
    const title = await app(page).getByRole("dialog").last().locator("h2").first().innerText();
    if (!title.includes("BerryBot")) {
      found.push(`${topic} ${o}, ${steps.join(" ")}: "${title}"`);
    }
    await page.close();
  }
  return found;
}

/** Gives the open bot the job `job`, step by step, with the first item wherever one is asked for. */
async function giveJob(page, job) {
  await named(page, "change-job").click();
  await page.waitForTimeout(400);
  const sheet = () => app(page).getByRole("dialog").last();
  await sheet().getByRole("button", { name: job }).first().click();
  for (let i = 0; i < 8; i += 1) {
    await page.waitForTimeout(400);
    if ((await app(page).locator('[role="dialog"]:not([data-ghost] *)').count()) === 0) {
      return;
    }
    const pick = sheet().getByRole("button", { name: /^Pick items/ });
    if ((await pick.count()) > 0) {
      await pick.click();
      await page.waitForTimeout(400);
    }
    const item = sheet().locator('[data-name="item-choice"]').first();
    if ((await item.count()) > 0 && (await item.getAttribute("aria-pressed")) === "false") {
      await item.click();
    }
    await sheet()
      .getByRole("button", { name: /^(Done|Next|Start|Save)$/ })
      .last()
      .click({ timeout: 5_000 });
  }
  throw new Error(`${job} wasn't set up after eight steps`);
}

/** A payout by hand without a receiver is asked for where the press was, and the keyboard finds its way. */
async function payout() {
  const page = await open({ who: "user" });
  const found = [];
  await button(page, /^AfkBot1/).click();
  await page.waitForTimeout(300);
  await giveJob(page, /^Sell/);
  await page.waitForTimeout(300);
  const now = named(page, "quick-actions").getByRole("button", { name: /^Pay out now/ });
  await now.focus();
  await page.keyboard.press("Enter");
  await page.waitForTimeout(300);
  if ((await app(page).getByRole("dialog").count()) > 0) {
    await page.close();
    return ["it's asked in a sheet"];
  }
  const box = named(page, "payout-to");
  await page.keyboard.press("Escape");
  await page.waitForTimeout(300);
  const on = await page.evaluate(() => document.activeElement?.getAttribute("aria-label") ?? "");
  if ((await box.count()) !== 0 || !on.startsWith("Pay out now")) {
    found.push(`Escape leaves the focus on "${on}"`);
  }
  await page.keyboard.press("Enter");
  await page.waitForTimeout(300);
  await page.keyboard.type("AfkMain");
  // With the mouse, straight from the field.
  await box.getByRole("button", { name: /^(Say who|Send everything)/ }).click({ force: true });
  await page.waitForTimeout(200);
  if ((await box.count()) !== 0) {
    await page.close();
    return ["typed and pressed, it needs a second press"];
  }
  const says = (await named(page, "quick-actions").innerText()).replace(/\n/g, " ");
  if (!/Paying out|Waiting/.test(says)) {
    found.push(`after the press it says "${says}"`);
  }
  const after = await page.evaluate(() => document.activeElement?.getAttribute("aria-label") ?? "");
  if (!after.startsWith("Pay out now")) {
    found.push(`after the press the focus is on "${after}"`);
  }
  await page.close();
  return found;
}

/** With Control, when an auction lists is its owner's, like the prices; with Manage it can be changed. */
async function auctionTime() {
  const found = [];
  const page = await open({ right: "manage" });
  await button(page, /^Miner_2/).click();
  await page.waitForTimeout(300);
  await giveJob(page, /^Auction/);
  for (const right of ["Manage", "Control"]) {
    // The bar's choice leaves the bot as it is.
    await page
      .locator('[data-slot="prototype-bar"]')
      .getByRole("button", { name: right, exact: true })
      .click();
    await page.waitForTimeout(300);
    await named(page, "job-card")
      .getByRole("button", { name: /^Settings/ })
      .click();
    await page.waitForTimeout(400);
    const sheet = app(page).getByRole("dialog").last();
    const locked = await sheet.locator('[data-name="set-by-owner"]').allInnerTexts();
    const isLocked = locked.some((one) => /When it lists\s+Set by its owner/.test(one));
    const free = await sheet
      .locator('fieldset[aria-label="When it lists"], [data-name="interval-field"]')
      .count();
    if (right === "Control" ? !isLocked || free > 0 : isLocked || free === 0) {
      found.push(`${right}: ${isLocked ? "locked" : "not locked"}, ${free} controls to change it`);
    }
    await page.keyboard.press("Escape");
    await page.waitForTimeout(400);
  }
  await page.close();
  return found;
}

/** A setting that doesn't exist is told from one that does, so a script can stop at it. */
async function settings() {
  const page = await browser.newPage();
  const found = [];
  for (const [choices, isKnown] of [
    [{ tune: "blur:0,type:1.12,spacing:1.2" }, true],
    [{ topic: "d1", o: "e", look: 3, m: 1, lab: "open" }, true],
    [{ tune: "sheet:0;overlay:0" }, false],
    [{ tune: "type:1.12;density:1.2" }, false],
    [{ tune: "blur:50" }, false],
    [{ topic: "d3", o: "e" }, false],
    [{ room: "compact" }, false],
    [{ alt: "tight,result" }, true],
    [{ alt: "tight,loud" }, false],
  ]) {
    const taken = await load(page, FILE, choices).then(
      () => true,
      () => false,
    );
    if (taken !== isKnown) {
      found.push(`${new URLSearchParams(choices)} is ${taken ? "taken" : "refused"}`);
    }
  }
  await page.close();
  return found;
}

/** What the panel's entries are about, as it is on the screen that's open. */
const facts = (page) =>
  page.evaluate(() => {
    const win = document.querySelector('[data-slot="app-window"]');
    const seen = (name) =>
      [...win.querySelectorAll(`[data-name="${name}"]`)].filter(
        (one) => one.closest("[data-ghost]") === null && one.getClientRects().length > 0,
      );
    const isWhole = (one) =>
      one.getBoundingClientRect().bottom <= win.getBoundingClientRect().bottom + 0.5;
    const isClear = (one) => one === "transparent" || /[,/] 0\)$/.test(one);
    const accent = document.createElement("i");
    accent.className = "bg-primary";
    win.append(accent);
    const filled = getComputedStyle(accent).backgroundColor;
    accent.remove();
    return {
      size: win.clientWidth,
      page: win.querySelector("h1").textContent,
      tight: seen("bot-card").filter(isWhole).length,
      type: getComputedStyle(seen("bot-doing")[0] ?? win).fontSize,
      inventory: seen("inventory").filter(isWhole).length,
      fix: [...win.querySelectorAll("main button")]
        .filter((one) => getComputedStyle(one).backgroundColor === filled)
        .map((one) => one.textContent)
        .join(", "),
      labels: [...seen("badge"), ...seen("state")].filter((one) => {
        const { backgroundColor, borderColor, borderTopWidth } = getComputedStyle(one);
        return !isClear(backgroundColor) || (borderTopWidth !== "0px" && !isClear(borderColor));
      }).length,
    };
  });
const entry = (page, id) => page.locator(`[data-alternative="${id}"]`);

/**
 * Every entry of "Problems and alternatives": its button leads to a screen where the problem shows, its
 * alternative puts that right and leaves the rest of the screen's facts alone, and it goes back. The link,
 * the copied settings and Reset know which are on.
 */
async function alternatives() {
  const found = [];
  const page = await open({ who: "user", panel: "open" });
  await showPanel(page);
  const expected = {
    tight: { page: "Bots", size: 800, was: (one) => one === 2, is: (one) => one >= 3 },
    inventory: { page: "BerryBot", size: 800, was: (one) => one === 0, is: (one) => one === 1 },
    fix: {
      page: "Bots",
      size: 1100,
      was: (one) => one === "Start",
      is: (one) => one === "Sign in again, See the agents",
    },
    labels: { page: "SpareAlt", size: 1100, was: (one) => one >= 2, is: (one) => one === 0 },
  };
  for (const [id, { page: at, size, was, is }] of Object.entries(expected)) {
    const press = async (name) => {
      await entry(page, id).getByRole("button", { name }).click();
      await page.waitForTimeout(500);
      return facts(page);
    };
    const mine = await press("Go there");
    if (mine.page !== at || mine.size !== size) {
      found.push(`${id}: its button leads to ${mine.page} at ${mine.size}`);
    }
    if (!was(mine[id])) {
      found.push(`${id}: there's no such problem, it's ${mine[id]}`);
    }
    const other = await press("Show the alternative");
    if (!is(other[id])) {
      found.push(`${id}: the alternative leaves it at ${other[id]}`);
    }
    for (const fact of Object.keys(mine)) {
      if (fact !== id && other[fact] !== mine[fact]) {
        found.push(`${id} also changes ${fact}: ${mine[fact]}, then ${other[fact]}`);
      }
    }
    if (!page.url().includes(`&alt=${id}`)) {
      found.push(`${id} isn't in the link`);
    }
    const back = await press("Back to mine");
    if (JSON.stringify(back) !== JSON.stringify(mine) || page.url().includes("alt=")) {
      found.push(`${id} doesn't go back`);
    }
  }
  const panel = page.locator('[data-slot="tuning-panel"]');
  const text = () => panel.locator("output").first().innerText();
  const plain = await text();
  for (const id of ["result", "fix"]) {
    await entry(page, id).getByRole("button", { name: "Show the alternative" }).click();
  }
  const both = await text();
  if (!plain.endsWith('"alternatives":[]}') || !both.endsWith('"alternatives":["fix","result"]}')) {
    found.push(`the settings say ${plain.slice(-24)}, then ${both.slice(-34)}`);
  }
  await panel.getByRole("button", { name: "Reset" }).click();
  if ((await text()) !== plain || page.url().includes("alt=")) {
    found.push("Reset leaves one on");
  }
  await panel.getByLabel("Paste settings").fill(both);
  await panel.getByRole("button", { name: "Apply" }).click();
  if ((await text()) !== both || !page.url().includes("&alt=fix,result")) {
    found.push("pasting the settings doesn't bring them back");
  }
  await page.close();
  return found;
}

/** What a payout brought is said for 4 seconds, with the alternative for 8 or until another screen opens. */
async function aResultStays() {
  const found = [];
  for (const [choices, name, seconds] of [
    [{ who: "user" }, "D3", 4],
    [{ who: "user", alt: "result" }, "D3", 8],
    [{ topic: "d1", o: "e", who: "user" }, "D1", 4],
    [{ topic: "d1", o: "e", who: "user", alt: "result" }, "D1", 8],
  ]) {
    const page = await open(choices);
    const card = app(page).locator('li[data-key="BerryBot"]');
    const pay = card.getByRole("button", { name: /^Pay out now/ });
    const paid = async () => /^Paid/.test((await pay.innerText()).trim());
    const until = async (state) => {
      for (const end = Date.now() + 15_000; Date.now() < end; await page.waitForTimeout(50)) {
        if ((await paid()) === state) {
          return Date.now();
        }
      }
      throw new Error(`${name}: "${await pay.innerText()}" for 15 s`);
    };
    await pay.click();
    const from = await until(true);
    const stayed = ((await until(false)) - from) / 1_000;
    if (Math.abs(stayed - seconds) > 0.8) {
      found.push(`${name}: it stays ${stayed.toFixed(1)} s instead of ${seconds}`);
    }
    if (seconds === 8) {
      await pay.click();
      await until(true);
      await button(page, /^AfkBot1$/).click();
      await page.waitForTimeout(400);
      await named(page, "back").click();
      await page.waitForTimeout(400);
      if (await paid()) {
        found.push(`${name}: it's still there after another screen`);
      }
    }
    await page.close();
  }
  return found;
}

let failed = 0;
for (const name of asked) {
  let found;
  try {
    found = await checks[name]();
  } catch (error) {
    found = [String(error.message).split("\n")[0]];
  }
  failed += found.length === 0 ? 0 : 1;
  process.stdout.write(
    found.length === 0
      ? `ok     ${name}\n`
      : `FAILS  ${name}\n${found.map((one) => `         ${one}\n`).join("")}`,
  );
}
await browser.close();
process.stdout.write(failed === 0 ? "\nAll of it holds.\n" : `\n${failed} don't hold.\n`);
process.exit(failed === 0 ? 0 : 1);
