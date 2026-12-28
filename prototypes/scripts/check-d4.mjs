// Checks what must never go wrong on the bot's page (D4): a move always ends, landed, back where it was or
// said to be unclear, whatever happens meanwhile; what a server or the job refuses says so; what isn't known
// is never made up, counted, moved or called empty; and who may not see something doesn't.
//
// Run `pnpm single` first, then from this folder: `node scripts/check-d4.mjs`; with names, only those. Another
// build is checked with `--file=…`, such as the one before a change, to see a new check fail on it.
// It ends with 1 if one of them failed. About five minutes.
import { resolve } from "node:path";
import process from "node:process";
import { app, askedOf, chromium, FILE, load } from "./edge.mjs";

const BREAD = 30;
const OFFHAND = 40;
const PICKAXE = 7;
const VOUCHER = 8;
/** An empty slot nothing the bot farms comes to within a few seconds. */
const FREE = 34;
const HELMET = 36;
/** Miner_2's two stacks of coal, 20 and 38: each has room for the other's. */
const COALS = [8, 23];
const GRID = '[data-name="inventory-grid"]';

const browser = await chromium.launch({ channel: "msedge" });

const part = (page, name) => app(page).locator(`[data-name="${name}"]`);
const cell = (page, at) => app(page).locator(`${GRID} [data-cell="${at}"]`);
const labelOf = (page, at) => cell(page, at).locator("button").getAttribute("aria-label");
const lineOf = (page) => app(page).locator('[data-name="move-line"]').innerText();
/** Something out of the bar, without a press there: the pointer may hold something. */
async function make(page, what) {
  const menu = page.locator('[data-slot="make-it-happen"]');
  for (const name of ["Make it happen", what]) {
    await menu.getByRole("button", { name, exact: true }).evaluate((one) => one.click());
  }
}
const middle = async (page, at) => {
  const { x, y, width, height } = await cell(page, at).boundingBox();
  return [x + width / 2, y + height / 2];
};
async function take(page, from, to) {
  await page.mouse.move(...(await middle(page, from)));
  await page.mouse.down();
  await page.mouse.move(...(await middle(page, to)), { steps: 10 });
}
async function drag(page, from, to) {
  await take(page, from, to);
  await page.mouse.up();
}
function expect(isSo, words) {
  if (!isSo) {
    throw new Error(words);
  }
}
/** What's lifted, off its slot, or marked as a goal. */
const amiss = (page) =>
  app(page).evaluate((frame, grid) => {
    const said = [];
    for (const stack of frame.querySelectorAll(`${grid} [data-stack]:not([data-ghost] *)`)) {
      const slot = stack.closest("[data-cell]");
      if (slot === null) {
        continue;
      }
      const [one, its] = [stack, slot].map((part) => part.getBoundingClientRect());
      const off = Math.hypot(
        one.left + one.width / 2 - its.left - its.width / 2,
        one.top + one.height / 2 - its.top - its.height / 2,
      );
      if ("held" in stack.dataset || off > 2) {
        said.push(`${stack.dataset.stack} isn't in its slot ${slot.dataset.cell}`);
      }
    }
    for (const one of frame.querySelectorAll("[data-goal]")) {
      said.push(`slot ${one.dataset.cell} is still marked as the goal`);
    }
    return said;
  }, GRID);
/** Nothing is lifted, and every stack lies in its own slot. What the bot farms meanwhile is still coming. */
async function isAtRest(page, wait = 1800) {
  await page.waitForTimeout(wait);
  const first = await amiss(page);
  await page.waitForTimeout(700);
  const wrong = (await amiss(page)).filter((one) => first.includes(one));
  expect(wrong.length === 0, wrong.join(", "));
}
const isIn = async (page, at, name) => {
  const label = await labelOf(page, at);
  expect(label.startsWith(name), `slot ${at} says "${label}", not ${name}`);
};
const says = async (page, words) => {
  const line = await lineOf(page);
  expect(line.includes(words), `the line says "${line}", not "${words}"`);
};

/** The page of the bot `name`, with its inventory in sight. */
async function open(page, name) {
  await part(page, "bot-row").filter({ hasText: name }).first().click();
  await page.waitForTimeout(700);
}
async function openMiner(page) {
  await open(page, "Miner_2");
  await cell(page, 0).evaluate((one) => one.scrollIntoView({ block: "center" }));
  await page.waitForTimeout(300);
}
/**
 * The bar's right is the one on a bot somebody else shared: from its first filled slot to its last empty one,
 * without the first of all, which its job uses.
 */
async function dragOnShared(page) {
  await openMiner(page);
  const labels = [];
  for (let at = 0; at < 36; at += 1) {
    labels.push(await labelOf(page, at));
  }
  const from = labels.findIndex((one, at) => at > 0 && !one.endsWith("empty"));
  const to = labels.findLastIndex((one) => one.endsWith("empty"));
  const [name] = labels[from].split(",");
  await drag(page, from, to);
  await isAtRest(page);
  return (await labelOf(page, to)).startsWith(name);
}
const placeIsShown = async (page) => (await part(page, "place").count()) > 0;
const wordsOf = async (page, name) =>
  (await part(page, name).first().innerText()).replace(/\s+/g, " ");
/** Whether all of the part `name` is inside the app's window, without scrolling. */
const isInWindow = (page, name) =>
  app(page).evaluate((frame, which) => {
    const [all, one] = [frame, frame.querySelector(`[data-name="${which}"]`)].map((element) =>
      element?.getBoundingClientRect(),
    );
    return one !== undefined && one.top >= all.top - 1 && one.bottom <= all.bottom + 1;
  }, name);
/** The keys lift what's in `from` and put it `steps` further. */
async function moveByKeys(page, from, ...steps) {
  await app(page).locator(`${GRID} [data-slot-at="${from}"]`).focus();
  for (const key of ["Enter", ...steps, "Enter"]) {
    await page.keyboard.press(key);
    await page.waitForTimeout(150);
  }
}
/** Nothing of a move is under way: neither sent nor asked about. */
const isStill = async (page) =>
  expect(
    (await app(page).locator("[data-way], [data-name='worn-question']").count()) === 0,
    "a move is under way",
  );

const CHECKS = {
  lands: {
    async does(page) {
      await drag(page, BREAD, OFFHAND);
      await says(page, "on its way");
      await isAtRest(page);
      await isIn(page, OFFHAND, "Bread, 12");
    },
  },
  // So quick that the first the page hears of it is far from the grid it began in.
  "a-flick": {
    async does(page) {
      const beside = await app(page).locator("main").boundingBox();
      await page.mouse.move(...(await middle(page, BREAD)));
      await page.mouse.down();
      await page.mouse.move(beside.x + beside.width - 30, beside.y + 60);
      expect((await amiss(page)).length > 0, "the item stayed in its slot");
      await page.mouse.move(...(await middle(page, OFFHAND)));
      await page.mouse.up();
      await isAtRest(page);
      await isIn(page, OFFHAND, "Bread, 12");
    },
  },
  "a-flick-let-go-beside": {
    async does(page) {
      const beside = await app(page).locator("main").boundingBox();
      await page.mouse.move(...(await middle(page, BREAD)));
      await page.mouse.down();
      await page.mouse.move(beside.x + beside.width - 30, beside.y + 60);
      await page.mouse.up();
      // Back over the grid without a button: nothing may hang on the pointer.
      await page.mouse.move(...(await middle(page, FREE)), { steps: 5 });
      await isAtRest(page);
      await isIn(page, BREAD, "Bread");
    },
  },
  "from-the-band": {
    option: "c",
    async does(page) {
      const band = app(page).locator('[data-name="hotbar"]');
      const { x, y, width, height } = await band.locator('[data-cell="6"]').boundingBox();
      await page.mouse.move(x + width / 2, y + height / 2);
      await page.mouse.down();
      await page.mouse.move(...(await middle(page, OFFHAND)), { steps: 3 });
      await page.mouse.up();
      await isAtRest(page);
      await isIn(page, OFFHAND, "Potion of Strength");
      const left = await band.locator('[data-slot-at="6"]').getAttribute("aria-label");
      expect(!left.startsWith("Potion"), `the band still says "${left}"`);
    },
  },
  swaps: {
    async does(page) {
      await drag(page, PICKAXE, VOUCHER);
      await isAtRest(page);
      await isIn(page, PICKAXE, "Shop voucher");
      await isIn(page, VOUCHER, "Diamond pickaxe");
    },
  },
  // Two stacks of the same kind change places too: laying one onto the other would need the cursor.
  "a-swap-never-merges": {
    async does(page) {
      await openMiner(page);
      const [one, other] = COALS;
      await isIn(page, one, "Coal, 20");
      await isIn(page, other, "Coal, 38");
      await drag(page, one, other);
      await isAtRest(page);
      await isIn(page, one, "Coal, 38");
      await isIn(page, other, "Coal, 20");
    },
  },
  // What may lie where is the server's to say: the app asks first, sends it, and says what came of it.
  "cannot-lie-there": {
    async does(page) {
      await drag(page, BREAD, HELMET);
      await part(page, "take-it-off").click({ timeout: 3000 });
      await page.waitForTimeout(1100);
      await says(page, "The server put it back.");
      await isAtRest(page);
      await isIn(page, BREAD, "Bread");
      await isIn(page, HELMET, "Iron helmet");
    },
  },
  "an-unknown-slot": {
    async does(page) {
      await make(page, "One slot isn't known any more, for 20 seconds");
      await page.waitForTimeout(700);
      await drag(page, BREAD, FREE);
      await isStill(page);
      await says(page, "isn't known right now");
      await drag(page, PICKAXE, BREAD);
      await isStill(page);
      await says(page, "isn't known right now");
      await moveByKeys(page, BREAD, "ArrowRight");
      await isStill(page);
      await says(page, "isn't known right now");
      await isAtRest(page, 1000);
      await isIn(page, BREAD, "Bread");
      await isIn(page, PICKAXE, "Diamond pickaxe");
      await isIn(page, FREE, "Slot 26, empty");
      // The others can be moved as ever.
      await drag(page, PICKAXE, FREE);
      await isAtRest(page);
      await isIn(page, FREE, "Diamond pickaxe");
    },
  },
  "nothing-known-moves-nothing": {
    async does(page) {
      await says(page, "Drag an item to move it.");
      await make(page, "It changed worlds: nothing is known, for 14 seconds");
      await page.waitForTimeout(700);
      await says(page, "Its items can't be moved while they aren't known.");
      await drag(page, BREAD, FREE);
      await isStill(page);
      await isAtRest(page, 1000);
      await isIn(page, BREAD, "Bread");
      await page.waitForTimeout(13_000);
      await says(page, "Drag an item to move it.");
    },
  },
  "the-jobs-slot": {
    async does(page) {
      const before = await labelOf(page, 0);
      for (const [from, to] of [
        [0, FREE],
        [BREAD, 0],
      ]) {
        await drag(page, from, to);
        await isStill(page);
        await says(page, "BerryBot is using that slot for its job.");
        await isAtRest(page, 1000);
      }
      await isIn(page, BREAD, "Bread");
      expect((await labelOf(page, 0)) === before, `slot 0 says "${await labelOf(page, 0)}"`);
      // In the lobby the job uses nothing.
      await make(page, "The server restarts: into the lobby and back");
      await page.waitForTimeout(700);
      await drag(page, 0, FREE);
      await isAtRest(page);
      await isIn(page, FREE, "Sweet berries");
    },
  },
  "a-worn-slot-asks": {
    async does(page) {
      const question = part(page, "worn-question");
      await drag(page, HELMET, FREE);
      await question.waitFor({ timeout: 3000 });
      const words = await question.innerText();
      expect(/iron helmet/i.test(words) && words.includes("dies sooner"), `it asks "${words}"`);
      await isAtRest(page, 1200);
      await isIn(page, HELMET, "Iron helmet");
      await part(page, "leave-it-on").click();
      await isAtRest(page);
      await isIn(page, HELMET, "Iron helmet");
      await isStill(page);
      // Into the offhand while it's empty: no question. Out of it again: one.
      await drag(page, BREAD, OFFHAND);
      expect((await question.count()) === 0, "it asks about an empty offhand");
      await isAtRest(page);
      await isIn(page, OFFHAND, "Bread, 12");
      await drag(page, OFFHAND, BREAD);
      await question.waitFor({ timeout: 3000 });
      await part(page, "leave-it-on").click();
      await drag(page, HELMET, FREE);
      await part(page, "take-it-off").click();
      await isAtRest(page);
      await isIn(page, FREE, "Iron helmet");
      expect((await labelOf(page, HELMET)).endsWith("empty"), "its head isn't empty");
    },
  },
  // Escape leaves the item on, and the focus is back on its slot.
  "a-worn-slot-by-the-keys": {
    option: "b",
    async does(page) {
      await moveByKeys(page, HELMET, "ArrowDown");
      await part(page, "worn-question").waitFor({ timeout: 3000 });
      await page.keyboard.press("Escape");
      await page.waitForTimeout(400);
      await isStill(page);
      expect((await part(page, "over-inventory").count()) === 1, "Escape closed the inventory too");
      const has = await page.evaluate(() => document.activeElement?.dataset.slotAt);
      expect(has === String(HELMET), `the focus is on ${has}`);
      await isIn(page, HELMET, "Iron helmet");
    },
  },
  "the-unclear-end": {
    async does(page) {
      await make(page, "The next move's answer gets lost");
      await drag(page, BREAD, FREE);
      await page.waitForTimeout(4000);
      await says(
        page,
        "It isn't clear whether the bread moved. The inventory shows what BerryBot has now.",
      );
      await isAtRest(page);
      await isStill(page);
    },
  },
  "while-somebody-plays": {
    async does(page) {
      await make(page, "sam plays as this bot");
      await page.waitForTimeout(700);
      await says(page, "sam is playing as BerryBot. Its items can't be moved meanwhile.");
      await drag(page, BREAD, FREE);
      await isStill(page);
      await isAtRest(page, 1000);
      await isIn(page, BREAD, "Bread");
    },
  },
  // A given name and the lore are a player's or a server's text: never in the app's own sentence.
  "no-given-name": {
    async does(page) {
      for (const [at, words] of [
        [PICKAXE, "Diamond pickaxe, 1"],
        [VOUCHER, "Shop voucher, 3"],
      ]) {
        await isIn(page, at, words);
        const label = await labelOf(page, at);
        expect(!/Whacker|free sale|Hold it/.test(label), `it says "${label}"`);
      }
      await drag(page, PICKAXE, FREE);
      await says(page, "Diamond pickaxe is on its way");
      await isAtRest(page);
      await says(page, "Diamond pickaxe is in slot 26 now");
      await cell(page, FREE).click();
      const details = await wordsOf(page, "item-details");
      expect(details.startsWith("Diamond pickaxe “Bush Whacker”"), `the box says "${details}"`);
    },
  },
  "let-go-beside": {
    async does(page) {
      await page.mouse.move(...(await middle(page, BREAD)));
      await page.mouse.down();
      const main = await app(page).locator("main").boundingBox();
      await page.mouse.move(main.x + main.width - 30, main.y + 60, { steps: 8 });
      await page.mouse.up();
      await isAtRest(page);
      await isIn(page, BREAD, "Bread");
    },
  },
  refused: {
    async does(page) {
      await make(page, "The server refuses the next move");
      await drag(page, BREAD, FREE);
      await page.waitForTimeout(1100);
      await says(page, "The server put it back.");
      await isAtRest(page);
      await isIn(page, BREAD, "Bread");
    },
  },
  "the-job-is-first": {
    page: "busy:refuse",
    async does(page) {
      await make(page, "The job uses the inventory now, for 12 seconds");
      await drag(page, BREAD, FREE);
      await page.waitForTimeout(1000);
      await says(page, "was busy with its job. Nothing moved. Try again in a moment.");
      await isAtRest(page);
      await isIn(page, BREAD, "Bread");
    },
  },
  // It's drawn where it is until it has moved, with a mark there and one at its goal.
  "waits-for-the-job": {
    page: "busy:wait",
    async does(page) {
      await make(page, "The job uses the inventory now, for 12 seconds");
      await drag(page, BREAD, FREE);
      await page.waitForTimeout(1200);
      await says(page, "waits until");
      const off = (await amiss(page)).filter((one) => one.startsWith("Bread"));
      expect(off.length === 0, `while it waits, ${off.join(", ")}`);
      await isIn(page, BREAD, "Bread, 12");
      for (const [at, way] of [
        [BREAD, "from"],
        [FREE, "to"],
      ]) {
        const is = await cell(page, at).getAttribute("data-way");
        expect(is === way, `slot ${at} is marked ${is}`);
      }
      await isAtRest(page, 14_000);
      await isIn(page, FREE, "Bread");
      await isStill(page);
    },
  },
  "waiting-is-the-start": {
    async does(page) {
      await make(page, "The job uses the inventory now, for 12 seconds");
      await drag(page, BREAD, FREE);
      await page.waitForTimeout(1200);
      await says(page, "waits until");
    },
  },
  "pauses-the-job": {
    page: "busy:pause",
    async does(page) {
      await make(page, "It opens a chest for 15 seconds");
      await drag(page, BREAD, FREE);
      await isAtRest(page, 2500);
      await isIn(page, FREE, "Bread");
    },
  },
  "used-up-meanwhile": {
    async does(page) {
      await take(page, 1, FREE);
      await app(page)
        .getByRole("button", { name: "Sell now", exact: false })
        .first()
        .evaluate((one) => one.click());
      await page.waitForTimeout(6000);
      await page.mouse.up();
      await isAtRest(page);
    },
  },
  "the-connection-drops": {
    async does(page) {
      await take(page, BREAD, FREE);
      await make(page, "The connection to the fleet drops");
      await page.waitForTimeout(300);
      await page.mouse.up();
      await isAtRest(page);
      await isIn(page, BREAD, "Bread");
      await make(page, "The connection to the fleet is back");
      await page.waitForTimeout(600);
      await drag(page, BREAD, FREE);
      // On its way when it drops: then nobody knows, and it lies where it was last seen.
      await make(page, "The connection to the fleet drops");
      await page.waitForTimeout(300);
      await says(page, "It isn't clear whether the bread moved.");
      await isAtRest(page);
    },
  },
  "it-dies": {
    async does(page) {
      await drag(page, BREAD, FREE);
      await make(page, "It dies and comes back");
      await isAtRest(page, 5000);
    },
  },
  "escape-leaves-it": {
    option: "b",
    async does(page) {
      await app(page).locator(`${GRID} [data-slot-at="${BREAD}"]`).focus();
      for (const key of ["Enter", "ArrowRight", "ArrowRight", "Escape"]) {
        await page.keyboard.press(key);
        await page.waitForTimeout(200);
      }
      expect(
        (await app(page).locator('[data-name="over-inventory"]').count()) === 1,
        "Escape closed the inventory too",
      );
      await isAtRest(page);
      await isIn(page, BREAD, "Bread");
      const has = await page.evaluate(() => document.activeElement?.dataset.slotAt);
      expect(has === String(BREAD), `the focus is on ${has}`);
      await page.keyboard.press("Escape");
      await page.waitForTimeout(500);
      expect(
        (await app(page).locator('[data-name="over-inventory"]').count()) === 0,
        "Escape doesn't close the inventory",
      );
    },
  },
  "without-dragging": {
    async does(page) {
      await cell(page, BREAD).click();
      await app(page).locator('[data-name="move-item"]').click();
      await cell(page, FREE).click();
      await isAtRest(page);
      await isIn(page, FREE, "Bread");
    },
  },
  "less-motion": {
    tune: "reduceMotion:true",
    async does(page) {
      await drag(page, BREAD, FREE);
      await isAtRest(page);
      await isIn(page, FREE, "Bread");
    },
  },
  "view-cannot": {
    right: "view",
    async does(page) {
      expect(!(await dragOnShared(page)), "View moved an item");
      await says(page, "To move its items you need Control. sam can give it to you.");
      const head = await wordsOf(page, "bot-header");
      expect(
        head.includes("You can see Miner_2, but not control it. sam can change that."),
        `the head says "${head}"`,
      );
      expect(!(await placeIsShown(page)), "View sees where it stands");
    },
  },
  "control-can": {
    right: "control",
    async does(page) {
      expect(await dragOnShared(page), "Control didn't move an item");
      expect(!(await placeIsShown(page)), "Control sees where it stands");
    },
  },
  "needs-manage": {
    right: "control",
    page: "moving:manage",
    async does(page) {
      expect(!(await dragOnShared(page)), "Control moved an item");
      await says(page, "To move its items you need Manage. sam can give it to you.");
      const head = await wordsOf(page, "bot-header");
      expect(
        head.includes("To play as Miner_2 you need Manage. sam can give it to you."),
        `the head says "${head}"`,
      );
    },
  },
  "manage-can": {
    right: "manage",
    page: "moving:manage",
    async does(page) {
      expect(await dragOnShared(page), "Manage didn't move an item");
      expect(await placeIsShown(page), "Manage doesn't see where it stands");
    },
  },
  "never-empty": {
    async does(page) {
      await make(page, "It changed worlds: nothing is known, for 14 seconds");
      for (const wait of [500, 11_000]) {
        await page.waitForTimeout(wait);
        await isIn(page, BREAD, "Bread");
        const label = await labelOf(page, BREAD);
        expect(label.includes("Not known right now"), `it says "${label}"`);
        const inventory = await wordsOf(page, "inventory-grid");
        expect(!inventory.includes("slots used"), "it counts slots it doesn't know");
      }
      const health = await app(page).locator('[data-name="vitals"]').first().innerText();
      expect(health.includes("not known") && !/\b0 of/.test(health), `health says ${health}`);
    },
  },
  "never-online": {
    async does(page) {
      await app(page).locator('[data-name="bot-row"]', { hasText: "SproutBot" }).first().click();
      await page.waitForTimeout(700);
      const words = await app(page).locator('[data-name="bot-page"]').innerText();
      expect(words.includes("Nothing yet. Its health and what it carries"), "it doesn't say why");
      expect(!/\d+ of 20|\d,\d+M/.test(words.split("Job")[0]), "it shows something made up");
      expect(words.includes("Not started yet"), "it says since when it's stopped");
    },
  },
  // A bot that sells opens a menu every few seconds: the page doesn't blink, and says it after ten.
  "a-menu-changes-nothing": {
    async does(page) {
      const seen = async () => [
        await wordsOf(page, "worn"),
        await lineOf(page),
        await labelOf(page, HELMET),
      ];
      const before = await seen();
      expect(/\d+ of 36 slots used/.test(before[0]), `it says "${before[0]}"`);
      await make(page, "It opens a chest for 15 seconds");
      await page.waitForTimeout(1500);
      const during = (await seen()).map((one) => one.replace(/\d+ of 36/, ""));
      const was = before.map((one) => one.replace(/\d+ of 36/, ""));
      expect(String(during) === String(was), `it changed to "${during}"`);
      await page.waitForTimeout(10_500);
      await says(page, "Its armor and offhand aren't known while it has a menu open.");
      const worn = await wordsOf(page, "worn");
      expect(/\d+ of 36 slots used/.test(worn), "the count is gone, and all 36 are known");
    },
  },
  "one-unknown-slot-no-count": {
    async does(page) {
      await make(page, "One slot isn't known any more, for 20 seconds");
      await page.waitForTimeout(700);
      const worn = await wordsOf(page, "worn");
      expect(!worn.includes("slots used"), `it says "${worn}"`);
    },
  },
  "the-strip-counts-nothing-unknown": {
    option: "b",
    async does(page) {
      expect(/\d+ slots? (is|are) free/.test(await wordsOf(page, "job-strip")), "no count at all");
      await make(page, "One slot isn't known any more, for 20 seconds");
      await page.waitForTimeout(700);
      const strip = await wordsOf(page, "job-strip");
      expect(!/slots? (is|are) free/.test(strip), `it says "${strip}"`);
    },
  },
  "no-connection": {
    options: ["a", "b", "c"],
    closed: true,
    async does(page, option) {
      await make(page, "The connection to the fleet drops");
      await page.waitForTimeout(600);
      const last = await app(page).evaluate((frame) =>
        ["vitals", "hotbar-row", "values", "place"].filter((name) => {
          const one = frame.querySelector(`[data-name="${name}"]`);
          return one === null || one.closest("[data-last]") === null;
        }),
      );
      expect(last.length === 0, `not shown as the last known: ${last.join(", ")}`);
      const state = await part(page, "bot-header")
        .locator('[data-name="state"]')
        .getAttribute("class");
      expect(!state.includes("tone-success"), "the state is as green as ever");
      const words = await wordsOf(page, "bot-page");
      const many = words.match(/last known/gi)?.length ?? 0;
      expect(many === 1, `it says "last known" ${many} times`);
      for (const name of ["power-button", "play-as", "quick-action"]) {
        const one = part(page, name).first();
        if ((await one.count()) > 0) {
          expect(await one.isDisabled(), `${name} can be pressed`);
        }
      }
      if (option === "a") {
        await says(page, "Its items can't be moved without a connection to the fleet.");
      }
      await page.waitForTimeout(3000);
      const then = await wordsOf(page, "bot-page");
      expect(words === then, "something goes on counting");
    },
  },
  "the-place-is-forgotten": {
    options: ["a", "b", "c"],
    closed: true,
    async does(page) {
      expect((await wordsOf(page, "place")).includes("131,5"), "the place isn't there");
      await make(page, "It changed worlds: nothing is known, for 14 seconds");
      await page.waitForTimeout(600);
      const place = await wordsOf(page, "place");
      expect(!place.includes("131,5"), `it says "${place}"`);
      expect(place.includes("isn't known"), `it says "${place}"`);
      const spot = part(page, "spot-line");
      expect(
        (await spot.count()) === 0 || !(await spot.first().innerText()).startsWith("On its spot"),
        "the job's card says that it's on its spot",
      );
    },
  },
  "a-stopped-bot": {
    options: ["a", "b", "c"],
    closed: true,
    async does(page) {
      await part(page, "power-button").first().click();
      await page.waitForTimeout(5000);
      const words = await wordsOf(page, "bot-page");
      expect(
        words.includes("It isn't online. Its health and what it carries show once it's back."),
        "it doesn't say why nothing is there",
      );
      for (const name of ["vitals", "item-slot", "values", "place"]) {
        expect((await part(page, name).count()) === 0, `there's still a part ${name}`);
      }
      expect(!/has \d+,\d+M/.test(words), "its balance is still there");
    },
  },
  "a-stopped-bot-as-it-was": {
    options: ["a", "b", "c"],
    page: "stopped:last",
    closed: true,
    async does(page) {
      await part(page, "power-button").first().click();
      await page.waitForTimeout(5000);
      expect(/last known/i.test(await wordsOf(page, "bot-page")), "it isn't marked");
      expect((await part(page, "vitals").count()) > 0, "its health is gone");
      expect((await part(page, "item-slot").count()) > 0, "its items are gone");
    },
  },
  "the-machine-is-too-old": {
    async does(page) {
      await make(page, "Its machine is too old for live facts");
      await page.waitForTimeout(600);
      expect(
        (await wordsOf(page, "bot-page")).includes(
          "BerryBot's health, items and values can't be shown here: the machine it runs on is too old for that. An admin has to update it. The bot goes on with its job.",
        ),
        "it says it otherwise",
      );
    },
  },
  "an-unread-balance": {
    async does(page) {
      const pays = part(page, "background-task").filter({ hasText: "Pay out" });
      expect(/has \d/.test(await pays.innerText()), "the payout doesn't say how much it has");
      await make(page, "Its balance can't be read: the server's own text");
      await page.waitForTimeout(600);
      const words = await pays.innerText();
      expect(!/has \d/.test(words), `the payout says "${words}"`);
    },
  },
  // Its values are the last known then, so the payout's line doesn't have one as if it were now.
  "a-balance-of-before": {
    async does(page) {
      await make(page, "It changed worlds: nothing is known, for 14 seconds");
      await page.waitForTimeout(10_800);
      const words = await part(page, "background-task").filter({ hasText: "Pay out" }).innerText();
      expect(!/has \d/.test(words), `the payout says "${words}"`);
    },
  },
  "the-lobby-is-seen": {
    options: ["a", "b", "c"],
    closed: true,
    w: 800,
    async does(page, option) {
      const where = { a: "status", b: "job-strip", c: "glance" }[option];
      await make(page, "The server restarts: into the lobby and back");
      await page.waitForTimeout(700);
      const words = await wordsOf(page, where);
      expect(words.includes("It isn't selling."), `${where} says "${words}"`);
      expect(
        await isInWindow(page, where === "status" ? "not-at-work" : where),
        "it's out of sight",
      );
      const warns = await part(page, where).locator(".tone-warning").count();
      expect(warns > 0, "it's in no other colour");
    },
  },
  "the-view-needs-manage": {
    options: ["a", "b", "c"],
    right: "control",
    closed: true,
    async does(page, option) {
      await open(page, "Miner_2");
      if (option === "c") {
        await part(page, "room-view").click();
      }
      expect((await part(page, "view-switch").count()) === 0, "it can be switched on");
      expect(
        (await wordsOf(page, "bot-page")).includes(
          "To see its live view you need Manage. sam can give it to you.",
        ),
        "it doesn't say who can change that",
      );
    },
  },
  "the-view-for-everyone": {
    options: ["a", "b", "c"],
    right: "view",
    page: "viewers:everyone",
    closed: true,
    async does(page, option) {
      await open(page, "Miner_2");
      if (option === "c") {
        await part(page, "room-view").click();
      }
      expect((await part(page, "view-switch").count()) === 1, "there's no switch");
    },
  },
  "behind-a-button-everywhere": {
    options: ["a", "b", "c"],
    page: "place:asked",
    closed: true,
    async does(page, option) {
      if (option === "b") {
        await part(page, "job-line").click();
      }
      if (option === "c") {
        await part(page, "room-job").click();
      }
      await page.waitForTimeout(500);
      const seen = async () => await wordsOf(page, "bot-page");
      expect(!(await seen()).includes("131,5"), "its coordinates are in sight");
      expect(
        (await wordsOf(page, "spot-line")).trim() === "On its spot",
        "the spot's line is another",
      );
      if (option === "b") {
        await part(page, "close-over").click();
        await page.waitForTimeout(400);
      }
      await part(page, "show-place").click();
      if (option === "b") {
        await part(page, "job-line").click();
        await page.waitForTimeout(400);
      }
      for (const name of ["place", "spot-line"]) {
        expect((await wordsOf(page, name)).includes("131,5"), `${name} doesn't show it`);
      }
    },
  },
  "a-long-value": {
    options: ["a", "b", "c"],
    page: "values:balance.stars.clan",
    closed: true,
    w: 800,
    async does(page) {
      const wide = () =>
        app(page).evaluate((frame) =>
          ["status", "glance", "stage-sidebar"]
            .map((name) => frame.querySelector(`[data-name="${name}"]`))
            .filter((one) => one !== null)
            .map((one) => {
              const { left, right } = one.getBoundingClientRect();
              const out = [...one.querySelectorAll("dd, dd *")].filter(
                (its) => its.getBoundingClientRect().right > right + 1,
              );
              return {
                wide: Math.round(right - left),
                out: out.length,
                over: one.scrollWidth - one.clientWidth,
              };
            }),
        );
      await make(page, "The balance's line is very long");
      await page.waitForTimeout(600);
      const text = (await part(page, "value-balance").locator("dd").innerText()).trim();
      expect(text.length <= 24, `it shows ${text.length} characters: "${text}"`);
      for (const one of await wide()) {
        expect(one.out === 0 && one.over <= 1, `something sticks out: ${JSON.stringify(one)}`);
      }
      await part(page, "value-balance").locator('[data-name="value-reason"]').click();
      const note = await part(page, "note").innerText();
      expect(note.length > 60, `the rest isn't behind the "?": "${note}"`);
    },
  },
  // With a notice over the page the stage gets lower, and nothing of it leaves the window.
  "the-stage-stays-in-sight": {
    option: "b",
    closed: true,
    w: 800,
    async does(page) {
      await make(page, "The connection to the fleet drops");
      await page.waitForTimeout(800);
      for (const name of ["hotbar", "open-chat", "open-inventory", "job-strip"]) {
        expect(await isInWindow(page, name), `${name} is out of the window`);
      }
    },
  },
  "the-job-is-not-cut-off": {
    options: ["b", "c"],
    closed: true,
    w: 800,
    async does(page) {
      const line = part(page, "job-line").first();
      const { over, words } = await line.evaluate((one) => ({
        over: Math.max(
          ...[one, ...one.querySelectorAll("*")].map((its) => its.scrollWidth - its.clientWidth),
        ),
        words: one.textContent,
      }));
      expect(words.includes("last sale"), `it says "${words}"`);
      expect(over <= 1, `it's cut off by ${over} px`);
    },
  },
  "the-offhand-beside-the-hotbar": {
    options: ["b", "c"],
    async does(page) {
      const beside = part(page, "hotbar").locator(`[data-slot-at="${OFFHAND}"]`);
      expect((await beside.count()) === 0, "it's there while it holds nothing");
      await drag(page, BREAD, OFFHAND);
      await isAtRest(page);
      const label = await beside.getAttribute("aria-label", { timeout: 3000 });
      expect(label.startsWith("Bread, 12"), `it says "${label}"`);
    },
  },
  // An item with all it can say, a name, enchantments, uses and its two buttons: all of it fits its room.
  "pinned-in-sight": {
    option: "c",
    w: 800,
    async does(page) {
      await cell(page, PICKAXE).click();
      await page.waitForTimeout(400);
      const out = await part(page, "in-inventory")
        .locator("section")
        .first()
        .evaluate((room) => {
          const its = room.getBoundingClientRect().bottom;
          const edge = room.parentElement.getBoundingClientRect().bottom;
          return Math.round(its - edge);
        });
      expect(out <= 1, `the room is ${out} px longer than its place`);
    },
  },
  "a-sale-beside-the-stars": {
    closed: true,
    w: 800,
    async does(page) {
      await app(page)
        .getByRole("button", { name: "Sell now", exact: false })
        .first()
        .evaluate((one) => one.click());
      let seen = 0;
      for (let at = 0; at < 90; at += 1) {
        const over = await app(page).evaluate((frame) => {
          const values = frame.querySelector('[data-name="status"] [data-name="values"]');
          const boxes = (one) => {
            const range = document.createRange();
            range.selectNodeContents(one);
            return range.getBoundingClientRect();
          };
          const came = [...(values?.querySelectorAll("span") ?? [])].find((one) =>
            /^\+\d/.test(one.textContent),
          );
          const stars = values?.querySelector('[data-name="value-stars"] dd');
          if (came === undefined || stars == null) {
            return null;
          }
          const [one, other] = [came, stars].map(boxes);
          return (
            one.right > other.left + 0.5 &&
            one.left < other.right - 0.5 &&
            one.bottom > other.top + 0.5 &&
            one.top < other.bottom - 0.5
          );
        });
        expect(over !== true, "it lies over the stars");
        seen += over === null ? 0 : 1;
        await page.waitForTimeout(80);
      }
      expect(seen > 0, "no sale was seen");
    },
  },
  "the-chat-at-its-end": {
    closed: true,
    w: 800,
    async does(page) {
      const list = part(page, "chat").locator("ol").first();
      const left = () =>
        list.evaluate((one) => Math.round(one.scrollHeight - one.scrollTop - one.clientHeight));
      expect((await left()) <= 2, `${await left()} px of it are below`);
      // Longer words for what's there already: it still ends at its newest line.
      await app(page).evaluate((frame) => {
        frame.style.width = "740px";
      });
      await page.waitForTimeout(400);
      expect((await left()) <= 2, `narrower, ${await left()} px of it are below`);
    },
  },
};

const given = process.argv.slice(2);
const other = given.find((one) => one.startsWith("--file="))?.slice("--file=".length);
const file = other === undefined ? FILE : resolve(other);
const asked = askedOf(
  Object.keys(CHECKS),
  given.filter((one) => !one.startsWith("--file=")),
);
const failed = [];
const runs = asked.flatMap((name) => {
  const { option = "a", options = [option] } = CHECKS[name];
  return options.map((one) => ({ name, option: one, called: `${name} in ${one.toUpperCase()}` }));
});
for (const { name, option, called } of runs) {
  const { right = "control", page: switches, tune, w = 1100, closed = false, does } = CHECKS[name];
  const page = await browser.newPage({ viewport: { width: 1400, height: 1250 } });
  const broke = [];
  page.on("pageerror", (error) => broke.push(error.message));
  try {
    await load(page, file, {
      topic: "d4",
      o: option,
      w,
      right,
      ...(option === "c" && !closed ? { room: "inventory" } : {}),
      ...(switches === undefined ? {} : { page: switches }),
      ...(tune === undefined ? {} : { tune }),
    });
    await page.waitForTimeout(500);
    // `closed`: the page as it opens. The others have the whole inventory in sight.
    if (!closed) {
      if (option === "b") {
        await part(page, "open-inventory").click();
        await page.waitForTimeout(500);
      }
      await cell(page, 0).evaluate((one) => one.scrollIntoView({ block: "center" }));
      await page.waitForTimeout(300);
    }
    await does(page, option);
    expect(broke.length === 0, broke.join(", "));
    console.log(`ok     ${called}`);
  } catch (error) {
    failed.push(called);
    console.log(`FAILED ${called}: ${String(error.message).split("\n")[0]}`);
  } finally {
    await page.close();
  }
}
await browser.close();
console.log(failed.length === 0 ? "Nothing failed." : `${failed.length} failed.`);
process.exitCode = failed.length === 0 ? 0 : 1;
