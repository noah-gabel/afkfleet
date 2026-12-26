// Measures what D6 adds to the motion, at speed 1: the welcome, afkfleet and your Minecraft finding each
// other, and the smaller ones of the guide and of the new first screens. For each part it says when it begins
// and when it stands, from the press or the event that sets it off, as the middle of three runs, read off the
// page at every frame. Then it ends the welcome in the middle, by a press and by keys, and looks whether the
// finished screen is there and stays, and what it is with less motion.
//
// Run `pnpm single` first, then from this folder: `node scripts/measure-d6.mjs`. It writes
// target/shots/d6/measured.md and ends with 1 if the welcome doesn't end as it should.
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import process from "node:process";
import { chromium, FILE, load, named, OUT as OUT_D2 } from "./edge.mjs";

const OUT = join(OUT_D2, "../d6");
mkdirSync(OUT, { recursive: true });
const RUNS = 3;
const browser = await chromium.launch({ channel: "msedge" });
const said = ["# What D6 adds to the motion, at speed 1", ""];
const failed = [];
const say = (line = "") => {
  said.push(line);
  console.log(line);
};

/** The page for someone new in option E, and more in `choices`. */
async function open(choices = {}, reduced = false) {
  const page = await browser.newPage({
    viewport: { width: 1420, height: 900 },
    reducedMotion: reduced ? "reduce" : "no-preference",
  });
  page.on("pageerror", (error) => failed.push(`the page reported: ${error.message}`));
  const all = { topic: "d6", o: "e", who: "new", w: 1100, time: "fast", ...choices };
  await load(page, FILE, all);
  await page.waitForTimeout(700);
  return page;
}
const press = async (page, name, words = "") => {
  await named(page, name).filter({ hasText: words }).first().click();
  await page.waitForTimeout(500);
};
const until = (page, name) => named(page, name).first().waitFor({ timeout: 40_000 });
async function make(page, what) {
  const menu = page.locator('[data-slot="make-it-happen"]');
  await menu.getByRole("button", { name: "Make it happen" }).click();
  await menu.getByRole("button", { name: what, exact: true }).click();
  await page.waitForTimeout(600);
}

/** In the page: writes down, at every frame, when each of `parts` first and last changed how it's seen. */
function follow(parts) {
  window.followed = {};
  window.began = null;
  const root = document.querySelector('[data-slot="app-window"]');
  /** A style that says nothing else than no style at all is the same: nobody sees a difference. */
  const seen = (one, channel) => {
    const value = one.style[channel];
    return channel === "opacity"
      ? (value === "" ? 1 : Number(value)).toFixed(2)
      : value.replaceAll("translate(0px, 0px)", "").replace("scale(1, 1)", "").trim();
  };
  const watch = () => {
    const now = performance.now();
    for (const [name, selector, nth] of parts) {
      const all = root.querySelectorAll(selector);
      const one = all[nth < 0 ? all.length + nth : nth];
      if (one === undefined) {
        continue;
      }
      window.followed[name] ??= {};
      const part = window.followed[name];
      for (const channel of ["opacity", "transform"]) {
        const value = seen(one, channel);
        part[channel] ??= { value, first: null, last: null };
        if (part[channel].value !== value) {
          part[channel] = { value, first: part[channel].first ?? now, last: now };
        }
      }
    }
    window.following = requestAnimationFrame(watch);
  };
  watch();
}

/** The middle of what the runs found, or null where one of them found nothing. */
const middle = (all) =>
  all.some((one) => one === null || one === undefined)
    ? null
    : Math.round([...all].sort((a, b) => a - b)[Math.floor(all.length / 2)]);

/**
 * `lead` goes to the place, `sets` sets it off in the page and answers when that was, and `parts` are
 * followed for `ms`: what's seen of each, a selector, which of them, and in words what it does.
 */
async function measure(title, { choices, lead, sets, parts, ms }) {
  const found = [];
  for (let run = 0; run < RUNS; run += 1) {
    const page = await open(choices);
    await lead(page);
    await page.evaluate(
      `(${follow})(${JSON.stringify(parts.map(([name, , selector, nth = 0]) => [name, selector, nth]))})`,
    );
    const zero = await sets(page);
    await page.waitForTimeout(ms);
    found.push(
      await page.evaluate(
        ([began, names]) =>
          names.map((name) => {
            const { opacity = {}, transform = {} } = window.followed[name] ?? {};
            const from = (one) =>
              one.first == null ? null : [one.first - began, one.last - began];
            return { opacity: from(opacity), transform: from(transform) };
          }),
        [zero, parts.map(([name]) => name)],
      ),
    );
    await page.close();
  }
  say(`## ${title}`);
  say();
  say("| What | Is seen from | to | Moves from | to |");
  say("|---|---|---|---|---|");
  for (const [nth, [name, does]] of parts.entries()) {
    const at = (channel, end) => middle(found.map((run) => run[nth][channel]?.[end]));
    const cell = (value) => (value === null ? "" : `${value} ms`);
    say(
      `| ${name}: ${does} | ${cell(at("opacity", 0))} | ${cell(at("opacity", 1))} | ${cell(at("transform", 0))} | ${cell(at("transform", 1))} |`,
    );
  }
  say();
}
/** Presses the part called `name` in the page, and answers when. */
const pressed = (name) => (page) =>
  page.evaluate((one) => {
    const all = document.querySelectorAll(`[data-slot="app-window"] [data-name="${one}"]`);
    const control = [...all].find((el) => el.getBoundingClientRect().width > 0);
    const now = performance.now();
    (control.matches("label") ? control.querySelector("input") : control).click();
    return now;
  }, name);
/** Answers when `selector` is first on the page. */
const appears = (selector) => (page) =>
  page.evaluate(
    (one) =>
      new Promise((resolve) => {
        // What moved before that belongs to what came before.
        const anew = () => {
          window.followed = {};
          return performance.now();
        };
        const look = () =>
          document.querySelector(`[data-slot="app-window"] ${one}`) === null
            ? requestAnimationFrame(look)
            : resolve(anew());
        look();
      }),
    selector,
  );

const IN_MAIN = '[data-name="main-window"] main > div > ';
await measure("The welcome, from the press on “Open afkfleet”", {
  lead: (page) => make(page, "Go to the setup's last page"),
  sets: pressed("open-app"),
  ms: 2400,
  parts: [
    ["The guide's card", "grows into the window, then dissolves", '[data-name="welcome-window"]'],
    [
      "The greeting",
      "stands in the middle, then goes to its place",
      '[data-motion="welcome-greeting"]',
    ],
    ["The column", "comes from the window's edge", '[data-name="column"]'],
    ["The title", "is set down", `${IN_MAIN}*`],
    ["The greeting's line", "is set down", '[data-name="greeting"] p'],
    ["The start card", "is set down", '[data-name="next-thing"]'],
    ["What's under it", "is set down", `${IN_MAIN}*:last-child`],
  ],
});

const toTest = async (page) => {
  await make(page, "Go to the setup's last page");
  await press(page, "set-up-now");
  await press(page, "choice-card", "Prism");
  await press(page, "next");
  await press(page, "shortcut-drop");
  await press(page, "next");
};
const CONNECTION = [
  ["afkfleet's line", "reaches out", '[data-motion="connection-out"]'],
  ["Your Minecraft's line", "comes to meet it", '[data-motion="connection-in"]'],
  ["afkfleet's mark", "gives towards it", '[data-motion="connection-app"]'],
  ["Your Minecraft's head", "gives towards it", '[data-motion="connection-minecraft"]'],
  ["The tick", "is set down in the middle", '[data-motion="connection-done"]'],
];
await measure("The connection, from the press on “Test it”", {
  lead: toTest,
  sets: pressed("test-it"),
  ms: 1200,
  parts: CONNECTION.slice(0, 1),
});
await measure("The connection, once afkfleet waits", {
  lead: toTest,
  sets: async (page) => {
    await pressed("test-it")(page);
    return appears('[data-meets="waits"]')(page);
  },
  ms: 1200,
  parts: CONNECTION.slice(0, 1),
});
await measure("The connection, once your Minecraft arrives", {
  lead: async (page) => {
    await toTest(page);
    await pressed("test-it")(page);
    await appears('[data-meets="waits"]')(page);
    await page.waitForTimeout(700);
  },
  sets: appears('[data-meets="met"]'),
  ms: 1500,
  parts: CONNECTION,
});
await measure("The pictures' file, once it's found", {
  lead: async (page) => {
    await make(page, "Go to the setup's last page");
    await named(page, "set-up-now").last().click();
    await page.waitForTimeout(500);
    await pressed("look-here")(page);
  },
  sets: appears('[data-motion="file-found"]'),
  ms: 1200,
  parts: [["The file", "is put into its place", '[data-motion="file-found"]']],
});

const FIRST = { first: "new" };
const toCodes = async (page) => {
  await make(page, "Fill in this page");
  await press(page, "connect");
  await until(page, "make-sign-in");
  await make(page, "Fill in this page");
  await press(page, "make-sign-in");
  await until(page, "six-digits");
  await page.waitForTimeout(500);
};
await measure("From the first screen to the next one", {
  choices: FIRST,
  lead: async () => {},
  sets: pressed("way-invitation"),
  ms: 1200,
  parts: [
    ["The mark", "goes to its small place", '[data-motion="brand-mark"]'],
    ["The name", "goes with it", '[data-motion="brand-word"]'],
    ["The page's field", "is set down", "main form"],
  ],
});
await measure("Six right digits, from the sixth", {
  lead: async (page) => {
    await toCodes(page);
    await named(page, "six-digits").locator("input").first().click();
    await page.keyboard.type("24681");
  },
  sets: async (page) => {
    const now = await page.evaluate("performance.now()");
    await page.keyboard.type("0");
    return now;
  },
  ms: 1200,
  parts: [
    ["The first box", "nods", '[data-motion="digit-right"]', 0],
    ["The sixth box", "nods", '[data-motion="digit-right"]', 5],
    ["The next page's codes", "are set down", '[data-name="recovery-codes"]'],
  ],
});
await measure("The recovery codes, from “I've saved them”", {
  lead: async (page) => {
    await toCodes(page);
    await make(page, "Fill in this page");
    await until(page, "saved-them");
    await page.waitForTimeout(600);
  },
  sets: pressed("saved-them"),
  ms: 1200,
  parts: [
    ["The first tick", "is set down", '[data-motion="code-saved"]', 0],
    ["The last tick", "is set down", '[data-motion="code-saved"]', -1],
  ],
});
await measure("A stage that's done, from “Next: this PC”", {
  lead: async (page) => {
    await toCodes(page);
    await make(page, "Fill in this page");
    await until(page, "saved-them");
    await press(page, "saved-them");
    await press(page, "codes-done");
    await make(page, "Fill in this page");
    await until(page, "account-handled");
    await page.waitForTimeout(600);
  },
  sets: pressed("next"),
  ms: 1200,
  parts: [
    ["The line under it", "fills", '[data-stage-id="account"] [data-motion="stage-line"]'],
    ["Its tick", "is set down", '[data-stage-id="account"] [data-motion="stage-done"]'],
  ],
});

/** How the parts stand: where, and whether anything still moves them. */
const standing = (page) =>
  page.evaluate(() => {
    const root = document.querySelector('[data-slot="app-window"]');
    const parts = [
      ...root.querySelectorAll(
        '[data-name="column"], [data-motion="welcome-greeting"], main > div > *',
      ),
    ];
    return {
      passes: root.querySelector('[data-name="main-window"]').dataset.passage === "true",
      inert: root.querySelector("[data-name=main-window] > [inert]") !== null,
      moved: parts.filter((one) => one.style.transform !== "" || one.style.opacity !== "").length,
      places: parts.map((one) => {
        const { x, y, width, height } = one.getBoundingClientRect();
        return [x, y, width, height].map(Math.round).join(" ");
      }),
      focus: document.activeElement?.textContent ?? "",
      sheets: root.querySelectorAll('[role="dialog"]').length,
    };
  });
say("## A press or a key ends it");
say();
for (const [name, after, does] of [
  ["a press in the greeting's time", 400, (page) => page.mouse.click(700, 700)],
  ["a press where “Add a bot” will be", 900, null],
  ["Escape", 300, (page) => page.keyboard.press("Escape")],
  ["Enter", 700, (page) => page.keyboard.press("Enter")],
  ["the Tab key", 1000, (page) => page.keyboard.press("Tab")],
  ["nothing at all", 2600, async () => {}],
]) {
  const page = await open();
  await make(page, "Go to the setup's last page");
  await pressed("open-app")(page);
  await page.waitForTimeout(after);
  const before = await standing(page);
  if (does === null) {
    const place = await page.evaluate(() => {
      const button = document.querySelector('[data-slot="app-window"] [data-name="add-first-bot"]');
      let [x, y, one] = [0, 0, button];
      const frame = document.querySelector('[data-slot="app-window"]').getBoundingClientRect();
      const main = document.querySelector('[data-slot="app-window"] [data-name="main-window"]');
      while (one !== null && one !== main) {
        x += one.offsetLeft;
        y += one.offsetTop;
        one = one.offsetParent;
      }
      return [frame.left + x + button.offsetWidth / 2, frame.top + y + button.offsetHeight / 2];
    });
    await page.mouse.click(...place);
  } else {
    await does(page);
  }
  await page.waitForTimeout(60);
  const ended = await standing(page);
  await page.waitForTimeout(1500);
  const later = await standing(page);
  const wrong = [
    after < 2000 && !before.passes ? "it was over before that" : null,
    ended.passes || ended.inert ? "it went on" : null,
    ended.moved > 0 ? `${ended.moved} parts still moved` : null,
    ended.sheets > 0 ? "the press did something too" : null,
    ended.places.join() !== later.places.join() ? "something changed its place afterwards" : null,
    ended.focus.startsWith("Welcome") ? null : `the focus is on “${ended.focus.slice(0, 30)}”`,
  ].filter((one) => one !== null);
  say(
    `- **${name}**, after ${after} ms: ${wrong.length === 0 ? "the finished screen is there within 60 ms, and stays as it is" : wrong.join("; ")}`,
  );
  failed.push(...wrong.map((one) => `${name}: ${one}`));
  await page.close();
}
say();
const page = await open({}, true);
await make(page, "Go to the setup's last page");
await pressed("open-app")(page);
await page.waitForTimeout(40);
const calm = await standing(page);
say(
  `With less motion: ${calm.passes || calm.inert || calm.moved > 0 ? "it isn't the finished screen at once" : "the finished screen with its greeting is there at once, and can be pressed; it only fades in"}.`,
);
if (calm.passes || calm.inert || calm.moved > 0) {
  failed.push("with less motion something plays");
}
await browser.close();
say();
for (const one of failed.length === 0
  ? ["Nothing failed."]
  : failed.map((one) => `- FAILED ${one}`)) {
  say(one);
}
writeFileSync(join(OUT, "measured.md"), `${said.join("\n")}\n`);
process.exitCode = failed.length === 0 ? 0 : 1;
