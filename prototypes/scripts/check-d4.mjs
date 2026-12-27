// Checks what must never go wrong on the bot's page (D4): a move always ends, landed or back where it was,
// whatever happens meanwhile; what a server or the job refuses says so; and nothing is made up or called
// empty because it stopped being known.
//
// Run `pnpm single` first, then from this folder: `node scripts/check-d4.mjs`; with names, only those.
// It ends with 1 if one of them failed. About two minutes.
import process from "node:process";
import { app, askedOf, chromium, FILE, load } from "./edge.mjs";

const BREAD = 30;
const OFFHAND = 40;
const PICKAXE = 7;
const VOUCHER = 8;
/** An empty slot nothing the bot farms comes to within a few seconds. */
const FREE = 34;
const GRID = '[data-name="inventory-grid"]';

const browser = await chromium.launch({ channel: "msedge" });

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

/** The bar's right is the one on a bot somebody else shared: from its first filled slot to its last empty one. */
async function dragOnShared(page) {
  await app(page).locator('[data-name="bot-row"]', { hasText: "Miner_2" }).first().click();
  await page.waitForTimeout(700);
  await cell(page, 0).evaluate((one) => one.scrollIntoView({ block: "center" }));
  await page.waitForTimeout(300);
  const labels = [];
  for (let at = 0; at < 36; at += 1) {
    labels.push(await labelOf(page, at));
  }
  const from = labels.findIndex((one) => !one.endsWith("empty"));
  const to = labels.findLastIndex((one) => one.endsWith("empty"));
  const [name] = labels[from].split(",");
  await drag(page, from, to);
  await isAtRest(page);
  return (await labelOf(page, to)).startsWith(name);
}
const placeIsShown = async (page) => (await app(page).locator('[data-name="place"]').count()) > 0;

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
      await isIn(page, PICKAXE, "Voucher");
      await isIn(page, VOUCHER, "Bush Whacker");
    },
  },
  "the-same-kind": {
    async does(page) {
      await drag(page, 0, OFFHAND);
      await isAtRest(page);
      await isIn(page, OFFHAND, "Sweet berries, 64");
      // Onto a full stack of the same nothing can go.
      await drag(page, 1, OFFHAND);
      await isAtRest(page);
      await isIn(page, OFFHAND, "Sweet berries, 64");
    },
  },
  "cannot-lie-there": {
    async does(page) {
      await drag(page, BREAD, 36);
      await says(page, "Only a helmet");
      await isAtRest(page);
      await isIn(page, BREAD, "Bread");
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
      await says(page, "Nothing moved");
      await isAtRest(page);
      await isIn(page, BREAD, "Bread");
    },
  },
  "the-job-is-first": {
    async does(page) {
      await make(page, "The job uses the inventory now, for 12 seconds");
      await drag(page, BREAD, FREE);
      await page.waitForTimeout(1000);
      await says(page, "was busy with its job. Nothing moved.");
      await isAtRest(page);
      await isIn(page, BREAD, "Bread");
    },
  },
  "waits-for-the-job": {
    page: "busy:wait",
    async does(page) {
      await make(page, "The job uses the inventory now, for 12 seconds");
      await drag(page, BREAD, FREE);
      await page.waitForTimeout(1000);
      await says(page, "waits until");
      await isAtRest(page, 14_000);
      await isIn(page, FREE, "Bread");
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
      await take(page, 0, FREE);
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
      await says(page, "Moving items needs Control");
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
      await says(page, "Moving items needs Manage");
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
    },
  },
};

const asked = askedOf(Object.keys(CHECKS), process.argv.slice(2));
const failed = [];
for (const name of asked) {
  const { option = "a", right = "control", page: switches, tune, does } = CHECKS[name];
  const page = await browser.newPage({ viewport: { width: 1400, height: 1250 } });
  const broke = [];
  page.on("pageerror", (error) => broke.push(error.message));
  try {
    await load(page, FILE, {
      topic: "d4",
      o: option,
      w: 1100,
      right,
      ...(option === "c" ? { room: "inventory" } : {}),
      ...(switches === undefined ? {} : { page: switches }),
      ...(tune === undefined ? {} : { tune }),
    });
    await page.waitForTimeout(500);
    if (option === "b") {
      await app(page).locator('[data-name="open-inventory"]').click();
      await page.waitForTimeout(500);
    }
    await cell(page, 0).evaluate((one) => one.scrollIntoView({ block: "center" }));
    await page.waitForTimeout(300);
    await does(page);
    expect(broke.length === 0, broke.join(", "));
    console.log(`ok     ${name}`);
  } catch (error) {
    failed.push(name);
    console.log(`FAILED ${name}: ${String(error.message).split("\n")[0]}`);
  } finally {
    await page.close();
  }
}
await browser.close();
console.log(failed.length === 0 ? "Nothing failed." : `${failed.length} failed.`);
process.exitCode = failed.length === 0 ? 0 : 1;
