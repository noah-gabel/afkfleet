// The second half of D7's checks: what's said and by whom it's read. Whoever loses the right sees and reads
// nothing of where the bot is; every kick says what the bot does next, and the job's line agrees; a job without
// a spot never speaks of one; a name that a server sends covers nothing and never passes for the app's own
// words; and where the bot stands is never offered as its spot where nobody chose the place.
import {
  bar,
  coloursOf,
  count,
  drawnOf,
  expect,
  game,
  isThere,
  joined,
  make,
  overOf,
  press,
  rowOf,
  until,
  untilDrawn,
  WAYS,
  wordsOf,
} from "./d7.mjs";
import { app, named } from "./edge.mjs";

const OWNER = "Manage (the Owner)";
const FRIEND = "Manage (a friend)";
const SHARED = "whose:shared";

/** All that can be read in the app now. */
export const allWords = (page) =>
  app(page).evaluate((frame) => {
    const said = [];
    const walk = document.createTreeWalker(frame, NodeFilter.SHOW_TEXT);
    for (let node = walk.nextNode(); node !== null; node = walk.nextNode()) {
      const { parentElement } = node;
      if (parentElement?.checkVisibility() && parentElement.closest("[data-ghost]") === null) {
        said.push(node.textContent);
      }
    }
    for (const one of frame.querySelectorAll("[aria-label], [title]")) {
      if (one.checkVisibility() && one.closest("[data-ghost]") === null) {
        said.push(one.getAttribute("aria-label") ?? "", one.getAttribute("title") ?? "");
      }
    }
    return said.join(" ").replace(/\s+/g, " ");
  });

/** Words that say where a bot is, or how far from anywhere. */
const PLACE = /\d+ blocks?\b|\bx\s-?\d|\blobby\b|farm world|another world|(is|stands) near/i;
const placeIn = (words) => {
  const at = words.search(PLACE);
  return at < 0 ? null : words.slice(Math.max(0, at - 60), at + 40);
};

/** What the person's own Minecraft shows in the end, in the pretended game's panel. */
const theirMinecraft = (page) =>
  page
    .locator('[data-slot="your-minecraft-shows"]')
    .first()
    .evaluate((one) => one.textContent.replace(/\s+/g, " ").trim(), undefined, { timeout: 3_000 })
    .catch(() => "");

const line = async (page) => (await wordsOf(page, "job-line")) ?? "";

/** A control's press as it is, whether it looks off or not. */
const tap = async (page, name) => {
  await named(page, name)
    .first()
    .evaluate((one) => one.click(), undefined, { timeout: 5_000 });
  await page.waitForTimeout(350);
};

/** Each way the same person loses the right, by the word of the one who shared it, and the bar's own switch. */
const TAKEN = {
  "lowered to View": {
    view: SHARED,
    does: (page) => make(page, "alex lowers your right to View"),
  },
  "not shared any more": {
    view: SHARED,
    does: (page) => make(page, "alex stops sharing BerryBot with you"),
  },
  // The bar shows the same moment to somebody else: the game stays whose it is.
  "Control, by the bar": { isElse: true, does: (page) => bar(page, "Control") },
  "View, by the bar": { isElse: true, does: (page) => bar(page, "View") },
};

/** What's only looked at, in the rooms, and changes nothing. */
const READS = new Set(["exchanges-link", "show-place", "hide-place", "copy-place"]);

/** The three kinds of kick, and what each leads to. */
const KICKS = {
  passing: {
    make: "HugoSMP kicks BerryBot: it restarts",
    says: /^HugoSMP restarted\. BerryBot joins again by itself\./,
    line: /as soon as it's back|Farming|Sells|Goes on in/,
    theirs: /HugoSMP/,
    comesBack: true,
  },
  "somebody joined with its account": {
    make: "HugoSMP kicks BerryBot: somebody joined with its account",
    says: /^Somebody joined with BerryBot's account\. It waits until you start it again\./,
    line: /when somebody starts it again/,
    theirs: /another location/,
    comesBack: false,
  },
  "it's banned": {
    make: "HugoSMP kicks BerryBot: it's banned",
    says: /^HugoSMP refused BerryBot\. It said: “Automated play isn't allowed here\.”/,
    line: /when somebody starts it again/,
    theirs: /isn't allowed here/,
    comesBack: false,
  },
};

/** The names over the pictures, the app's own words and buttons there, and what lies over what. */
const namesNow = (page) =>
  app(page).evaluate((frame) => {
    const isSeen = (one) => one.checkVisibility() && one.closest("[data-ghost]") === null;
    const boxOf = (one) => {
      const { left, top, right, bottom, width } = one.getBoundingClientRect();
      return { left, top, right, bottom, width };
    };
    const names = [...frame.querySelectorAll('[data-name="view-name"]:not([hidden])')]
      .filter(isSeen)
      .map((one) => ({
        text: one.textContent,
        ground: getComputedStyle(one).backgroundColor,
        box: boxOf(one),
        picture: boxOf(one.parentElement),
      }));
    const apps = [
      ...frame.querySelectorAll(
        ["view-lines", "view-back", "view-about", "fill-window", "zoom-in", "zoom-out", "its-eyes"]
          .concat(["its-own", "play-on-picture", "still-watching"])
          .map(
            (name) =>
              `[data-name="live-view"] [data-name="${name}"], [data-name="filled-view"] [data-name="${name}"]`,
          )
          .join(", "),
      ),
    ]
      .filter((one) => isSeen(one) && one.getBoundingClientRect().width > 0)
      .map((one) => ({ name: one.dataset.name, box: boxOf(one) }));
    const over = names.flatMap(({ text, box }) =>
      apps
        .filter(
          ({ box: b }) =>
            box.left < b.right - 1 &&
            b.left < box.right - 1 &&
            box.top < b.bottom - 1 &&
            b.top < box.bottom - 1,
        )
        .map(({ name }) => `“${text}” lies over ${name}`),
    );
    const live = frame.querySelector('[data-name="view-live"], [data-name="view-cannot"] p');
    return {
      names,
      over,
      ground: live === null ? null : getComputedStyle(live).backgroundColor,
    };
  });

/** What's wrong with the line that says who's near: words over words, beyond the window, or a name cut again. */
const wordsWrong = (page) =>
  app(page).evaluate((frame) => {
    const line = [...frame.querySelectorAll('[data-name="who-is-near"]')].filter((one) =>
      one.checkVisibility(),
    )[0];
    const { right: end } = line.getBoundingClientRect();
    const near = line.querySelectorAll('[data-name="near-one"]').length;
    const parts = [...line.querySelectorAll("span")]
      .filter((one) => one.dataset.name !== "near-one")
      .map((one) => ({
        text: one.textContent.trim(),
        left: one.getBoundingClientRect().left,
        right: one.getBoundingClientRect().right,
        isCut: one.scrollWidth > one.clientWidth + 1 && one.classList.contains("truncate"),
      }));
    const wrong = parts.flatMap(({ text, left, right, isCut }, nth) => [
      ...(nth > 0 && left < parts[nth - 1].right - 0.5
        ? [`“${text}” lies over “${parts[nth - 1].text}”`]
        : []),
      ...(right > end + 0.5 ? [`“${text}” goes on beyond the window`] : []),
      ...(isCut && near > 1 ? [`“${text}” is cut, and ${near} are named`] : []),
    ]);
    return { near, wrong };
  });

/** How much of the picture is to be seen in the app's window without scrolling, from 0 to 1. */
const inSight = (page, name) =>
  app(page).evaluate((frame, what) => {
    for (const one of frame.querySelectorAll("*")) {
      one.scrollTop = 0;
    }
    const box = [...frame.querySelectorAll(`[data-name="${what}"]`)]
      .filter((one) => one.checkVisibility())[0]
      .getBoundingClientRect();
    const window = frame.getBoundingClientRect();
    const seen = Math.min(box.bottom, window.bottom) - Math.max(box.top, window.top);
    return Math.max(0, seen) / box.height;
  }, name);

const BOX = { a: "view-picture-box", b: "view-picture-box", c: "view-map-box" };

/** Where the page's parts stand, for what may not move. */
const topsOf = (page, names) =>
  app(page).evaluate(
    (frame, all) =>
      Object.fromEntries(
        all.map((name) => {
          const one = frame.querySelector(`[data-name="${name}"]`);
          return [name, one === null ? null : Math.round(one.getBoundingClientRect().top)];
        }),
      ),
    names,
  );

export const SAID = {
  near: {
    says: "who's near is said in words, in every option, and changes without moving anything",
    async does(page, option, edition) {
      await untilDrawn(page, option);
      const says = async (pattern, when) => {
        await until(
          page,
          async () => pattern.test((await wordsOf(page, "who-is-near")) ?? ""),
          `${when} it says ${pattern}`,
          12,
        ).catch(async () => {
          throw new Error(`${when} it says “${await wordsOf(page, "who-is-near")}”`);
        });
      };
      const isJava = edition === "java";
      await says(
        isJava ? /^Fieldmouse ?, [56] blocks behind it$/ : /^A player, [56] blocks behind it$/i,
        "at first",
      );
      const parts = ["who-is-near", "how-drawn", BOX[option], "rooms", "glance"];
      const before = await topsOf(page, parts);
      await make(page, "A player comes near");
      await page.waitForTimeout(6_000);
      await says(
        isJava
          ? /NightOwl ?, \d+ blocks? (behind it|to its (left|right))/
          : /(A player, \d+ blocks? .+){2}/i,
        "with another one",
      );
      await make(page, "A mob walks into the farm");
      await page.waitForTimeout(1_000);
      await says(/zombie, \d+ blocks|and \d+ more$/i, "with a mob");
      expect(
        JSON.stringify(await topsOf(page, parts)) === JSON.stringify(before),
        "somebody who comes moves the page",
      );
      await make(page, "An invisible player stands beside it");
      await page.waitForTimeout(700);
      expect(!/Quillfox|invisible/.test(await wordsOf(page, "who-is-near")), "it tells who hides");
      await bar(page, "Control");
      await page.waitForTimeout(600);
      expect(!(await isThere(page, "who-is-near")), "with Control it says who's near");
      expect(
        !/Fieldmouse|NightOwl/.test(await wordsOf(page, "in-view")),
        "with Control the view's room names who's near",
      );
      await bar(page, OWNER);
      await bar(page, "Start over");
      await untilDrawn(page, option);
      await make(page, "Fieldmouse goes away");
      await says(/^BerryBot sees nobody within 32 blocks\.$/, "with nobody there");
    },
  },
  whole: {
    says: "who's near is written whole, side by side, in both windows and whatever they're called",
    async does(page, option, edition, _pen, open) {
      for (const w of [800, 1100]) {
        await open(page, { w });
        await untilDrawn(page, option);
        const holds = async (when, seconds) => {
          const end = Date.now() + seconds * 1_000;
          let most = 0;
          while (Date.now() < end) {
            const { near, wrong } = await wordsWrong(page);
            expect(wrong.length === 0, `${w}, ${when}: ${wrong.join("; ")}`);
            most = Math.max(most, near);
            await page.waitForTimeout(100);
          }
          return most;
        };
        await make(page, "A player comes near");
        await page.waitForTimeout(4_000);
        const two = await holds("with two players", 3);
        expect(two === 2, `${w}: with two players ${two} are named`);
        await make(page, "A mob walks into the farm");
        await make(page, "A mob is named “This PC can't draw the view”");
        await make(page, "Somebody's name has 200 characters");
        await holds("with the odd names", 3);
        await make(page, "100 armour stands with names stand around it");
        const some = await holds("with a hundred more", 3);
        expect(some >= 1, `${w}: with a hundred more nobody is named`);
        expect(
          edition === "bedrock" || /and \d+ more$/.test(await wordsOf(page, "who-is-near")),
          `${w}: it doesn't say how many more there are`,
        );
        await press(page, "fill-window");
        await page.waitForTimeout(600);
        await holds("filling the window", 2);
      }
    },
  },
  eyes: {
    says: "what the bot sees is one press away in B and C, and one press leads back",
    async does(page, option) {
      await untilDrawn(page, option);
      if (option === "a") {
        expect(!(await isThere(page, "its-eyes")), "A has a way to what it is already");
        return;
      }
      await press(page, "its-eyes");
      await until(
        page,
        async () =>
          Number(await named(page, "view-picture").first().getAttribute("data-frames")) > 1,
        "its eyes' picture is drawn",
      );
      expect((await drawnOf(page)).kept === 1, "more than one picture in 3D is open");
      const grip = named(page, "view-grip").first();
      expect(/sees/.test(await grip.getAttribute("aria-label")), "it can't be looked around in");
      await grip.focus();
      await page.keyboard.press("ArrowRight");
      await page.waitForTimeout(400);
      expect(
        (await named(page, "view-back").first().getAttribute("aria-disabled")) !== "true",
        "an arrow doesn't look around",
      );
      await press(page, "its-own");
      await untilDrawn(page, option);
      expect(await isThere(page, "its-eyes"), "there's no way to its eyes any more");
      expect((await drawnOf(page)).kept === 1, "back again, more than one picture is open");
    },
  },
  loses: {
    says: "whoever loses the right has no picture at once, and reads nothing of where the bot is",
    async does(page, option, _edition, _pen, open) {
      const wrong = [];
      for (const [how, { view, isElse, does }] of Object.entries(TAKEN)) {
        for (const when of ["watching", "with the window filled", "playing"]) {
          for (const way of when === "playing" ? Object.keys(WAYS) : ["page"]) {
            const is = `${how} while ${when}${when === "playing" ? `, ${way}` : ""}`;
            try {
              await open(page, { playing: way, view });
            } catch (error) {
              wrong.push(`${is}: ${error.message}`);
              continue;
            }
            await untilDrawn(page, option);
            if (when === "with the window filled") {
              await press(page, "fill-window");
            } else if (when === "playing") {
              await joined(page);
              await game(page, "Walk 40 blocks away");
            }
            try {
              await does(page);
            } catch (error) {
              wrong.push(`${is}: ${error.message}`);
              continue;
            }
            await page.waitForTimeout(900);
            const drawn = await drawnOf(page);
            if (drawn.there !== 0 || drawn.kept !== 0) {
              wrong.push(`${is}: ${drawn.there} pictures are still there`);
            }
            if (await isThere(page, "filled-bar")) {
              wrong.push(`${is}: the window is still filled`);
            }
            const words = await allWords(page);
            const place = placeIn(words);
            if (place !== null) {
              wrong.push(`${is}: it says “…${place}…”`);
            }
            if (when === "playing" && isElse) {
              if (!/ plays as this bot/.test(words)) {
                wrong.push(`${is}: it doesn't say who plays`);
              }
            } else if (when === "playing") {
              const said = "Your right to play as BerryBot was taken away.";
              if (!words.includes(said)) {
                wrong.push(`${is}: it doesn't say so`);
              }
              const theirs = await theirMinecraft(page);
              if (!theirs.includes(said)) {
                wrong.push(`${is}: their own Minecraft shows “${theirs}”`);
              }
            }
            const offers = app(page).getByRole("button", { name: "Play as BerryBot" });
            if (
              (await offers.count()) > 0 ||
              ((await isThere(page, "bot-page")) && (await isThere(page, "play-as")))
            ) {
              wrong.push(`${is}: “Play as this bot” is still there`);
            }
          }
        }
      }
      expect(wrong.length === 0, wrong.join("; "));
    },
  },
  kicks: {
    says: "each kind of kick says what the bot does next, and the job's line says the same",
    async does(page, option, _edition, _pen, open) {
      for (const way of Object.keys(WAYS)) {
        for (const [name, kick] of Object.entries(KICKS)) {
          const is = `${name}, ${way}`;
          await open(page, { playing: way });
          await untilDrawn(page, option);
          await joined(page);
          await make(page, kick.make);
          const over = await overOf(page);
          expect(kick.says.test(over.all), `${is}: it says “${over.all}”`);
          const theirs = await theirMinecraft(page);
          expect(kick.theirs.test(theirs), `${is}: their own Minecraft shows “${theirs}”`);
          if (kick.comesBack) {
            await until(
              page,
              async () => /has joined it again by itself/.test((await overOf(page)).how),
              `${is}: it says that the bot is back`,
              25,
            );
          } else {
            await page.waitForTimeout(8_000);
            const later = await overOf(page);
            expect(kick.says.test(later.all), `${is}: after a while it says “${later.all}”`);
          }
          if (way === "screen") {
            await press(page, "read-it");
            await page.waitForTimeout(500);
          }
          const job = await line(page);
          expect(kick.line.test(job), `${is}: the job's line says “${job}”`);
          const head = (await wordsOf(page, "bot-header")) ?? "";
          expect(/Online/.test(head) === kick.comesBack, `${is}: the page's head says “${head}”`);
          if (!kick.comesBack) {
            await press(page, "power-button");
            await until(
              page,
              async () => /Online/.test((await wordsOf(page, "bot-header")) ?? ""),
              `${is}: Start brings it back`,
              15,
            );
            expect(!/starts it again/.test(await line(page)), `${is}: its line stays as it was`);
          }
        }
      }
    },
  },
  spotless: {
    says: "a job without a spot never says “spot”, whatever happens",
    choices: { view: "spot:none" },
    async does(page, option, _edition, _pen, open) {
      const wrong = [];
      const looks = async (when) => {
        const words = await allWords(page);
        const at = words.search(/\bspot\b/i);
        if (at >= 0) {
          wrong.push(`${when}: “…${words.slice(Math.max(0, at - 50), at + 30)}…”`);
        }
      };
      for (const way of Object.keys(WAYS)) {
        await open(page, { playing: way });
        await untilDrawn(page, option);
        await looks(`${way}, at first`);
        await press(page, "view-about");
        await looks(`${way}, behind the “?”`);
        await press(page, "view-about");
        await press(page, "room-job");
        await looks(`${way}, in the job's room`);
        await press(page, "room-view");
        await joined(page);
        await looks(`${way}, while they play`);
        await game(page, "Walk 40 blocks away");
        await press(page, "give-back");
        const over = await overOf(page);
        expect(over.after === "none", `${way}: it's “${over.after}”`);
        expect(/It goes on where you left it\./.test(over.where), `${way}: “${over.where}”`);
        await looks(`${way}, given back 40 blocks away`);
        if (way === "screen") {
          await press(page, "read-it");
          await page.waitForTimeout(400);
        }
        expect(!/Paused|waits/.test(await line(page)), `${way}: its line is “${await line(page)}”`);
        await press(page, "room-job");
        await looks(`${way}, in the job's room afterwards`);
        await make(page, "sam plays as this bot");
        await press(page, "power-button");
        await looks(`${way}, Stop while sam plays`);
        await tap(page, "restart-button");
        await looks(`${way}, Restart while sam plays`);
        await make(page, "sam gives it back");
        await page.waitForTimeout(400);
        await looks(`${way}, once sam gave it back`);
      }
      expect(wrong.length === 0, wrong.join("; "));
    },
  },
  down: {
    says: "straight down is away from its spot as well, and said as that",
    async does(page, option, _edition, _pen, open) {
      for (const way of Object.keys(WAYS)) {
        await open(page, { playing: way });
        await untilDrawn(page, option);
        await joined(page);
        await game(page, "Fall into a hole");
        await press(page, "give-back");
        const over = await overOf(page);
        expect(over.after === "off", `${way}: it's “${over.after}”`);
        expect(
          /^BerryBot is 20 blocks below its spot\. Its job waits/.test(over.where),
          `${way}: it says “${over.where}”`,
        );
        if (way === "screen") {
          await press(page, "read-it");
          await page.waitForTimeout(500);
        }
        for (let i = 0; i < 16; i += 1) {
          expect(/not on its spot/.test(await line(page)), `${way}: “${await line(page)}”`);
          await page.waitForTimeout(500);
        }
        if (option === "c") {
          const off = (await wordsOf(page, "spot-is-off")) ?? "";
          expect(/20 blocks above/.test(off), `the map says “${off}”`);
        }
      }
    },
  },
  odd: {
    says: "a name that a server sends covers nothing of the app's, and isn't wider than the picture",
    async does(page, option, edition) {
      await untilDrawn(page, option);
      const holds = async (when, seconds) => {
        const end = Date.now() + seconds * 1_000;
        let most = 0;
        while (Date.now() < end) {
          const { names, over, ground } = await namesNow(page);
          expect(over.length === 0, `${when}: ${[...new Set(over)].join("; ")}`);
          for (const { text, box, picture, ground: its } of names) {
            expect([...text].length <= 33, `${when}: a name of ${[...text].length} characters`);
            expect(
              box.left >= picture.left - 1 && box.right <= picture.right + 1,
              `${when}: “${text}” is wider than the picture`,
            );
            expect(its !== ground, `${when}: “${text}” looks like the app's own words`);
          }
          const boxes = new Set(names.map(({ picture }) => JSON.stringify(picture))).size;
          expect(names.length <= 13 * Math.max(1, boxes), `${when}: ${names.length} names`);
          most = Math.max(most, names.length);
          await page.waitForTimeout(150);
        }
        return most;
      };
      const longest = "Longname".repeat(4);
      await make(page, "A mob is named “This PC can't draw the view”");
      await make(page, "Somebody's name has 200 characters");
      await page.waitForTimeout(600);
      const seen = await holds("with the two odd names", 3);
      if (option !== "a") {
        expect(seen >= 3, `only ${seen} names are there: that showed nothing`);
      }
      const near = (await wordsOf(page, "who-is-near")) ?? "";
      if (edition === "java") {
        expect(near.includes(`${longest}…`), `the long name isn't cut: “${near}”`);
        expect(!near.includes(`${longest}L`), `the long name isn't cut: “${near}”`);
        const looks = await app(page).evaluate((frame) =>
          [...frame.querySelectorAll('[data-name="who-is-near"] .server-name')].map((one) => ({
            ground: getComputedStyle(one).backgroundColor,
            around: getComputedStyle(one.closest('[data-name="who-is-near"]')).backgroundColor,
          })),
        );
        expect(
          looks.length > 0 && looks.every(({ ground, around }) => ground !== around),
          "in words, a name looks like the sentence around it",
        );
      }
      await make(page, "100 armour stands with names stand around it");
      await page.waitForTimeout(900);
      await holds("with a hundred more", 3);
      const many = (await wordsOf(page, "who-is-near")) ?? "";
      expect(
        edition === "java" ? /and \d{2,3} more$/.test(many) : !/armour stand/i.test(many),
        `with a hundred more it says “${many}”`,
      );
      if (option === "a") {
        await named(page, "view-grip").first().focus();
        for (let i = 0; i < 8; i += 1) {
          await page.keyboard.press("ArrowRight");
        }
        await page.waitForTimeout(600);
        const behind = await holds("looking back", 2);
        expect(behind >= 3, `looking back only ${behind} names are there`);
      } else {
        await press(page, "its-eyes");
        await page.waitForTimeout(1_500);
        await holds("through its eyes", 2);
      }
      await press(page, "fill-window");
      await page.waitForTimeout(800);
      await holds("filling the window", 3);
    },
  },
  lost: {
    says: "ten quick changes leave one picture, and a lost or silent one never says “Live”",
    async does(page, option) {
      await untilDrawn(page, option);
      const other = named(page, "bot-row").and(page.locator('[aria-label^="Miner_2"]')).first();
      for (let i = 0; i < 10; i += 1) {
        await (i % 2 === 0 ? other : rowOf(page)).click();
        await page.waitForTimeout(120);
      }
      await untilDrawn(page, option);
      await page.waitForTimeout(800);
      const after = await drawnOf(page);
      expect(after.kept === 1, `after ten changes ${after.kept} pictures in 3D are open`);
      expect(
        after.there === (option === "c" ? 2 : 1),
        `after ten changes ${after.there} pictures are there`,
      );
      // Whenever “Live” is said, something is drawn there.
      const truth = () =>
        app(page).evaluate((frame) => {
          const isSeen = (name) =>
            [...frame.querySelectorAll(`[data-name="${name}"]`)].some((one) =>
              one.checkVisibility(),
            );
          const canvas = [...frame.querySelectorAll('canvas[data-name="view-picture"]')].at(-1);
          const isGone =
            canvas === undefined ||
            (canvas.getContext("webgl2") ?? canvas.getContext("webgl"))?.isContextLost() !== false;
          return {
            isLive: isSeen("view-live"),
            isGone,
            cannot: isSeen("view-cannot"),
            silent: isSeen("view-silent"),
          };
        });
      const watch = async (when, seconds) => {
        const all = [];
        const end = Date.now() + seconds * 1_000;
        while (Date.now() < end) {
          all.push(await truth());
          await page.waitForTimeout(60);
        }
        // In C the map needs no 3D and is what's live there.
        const wrong = option === "c" ? [] : all.filter(({ isLive, isGone }) => isLive && isGone);
        expect(wrong.length === 0, `${when}: “Live” ${wrong.length} times with nothing drawn`);
        return all.at(-1);
      };
      await make(page, "The graphics are lost");
      const once = await watch("lost once", 3);
      expect(!once.cannot && !once.isGone, "lost once, it isn't drawn again");
      await page.waitForTimeout(3_000);
      await make(page, "The graphics are lost, and stay so");
      const forGood = await watch("lost for good", 3);
      expect(
        forGood.cannot || (option === "c" && forGood.isLive),
        "lost for good, nothing is said",
      );
      const said = (await wordsOf(page, "view-cannot")) ?? "";
      expect(/^This PC can't draw the view\./.test(said), `lost for good it says “${said}”`);
      expect((await isThere(page, "who-is-near")) === true, "who's near isn't said any more");
      await press(page, "room-chat");
      await press(page, "room-view");
      await untilDrawn(page, option);
      await make(page, "The view falls silent");
      await until(page, () => isThere(page, "view-silent"), "it says that nothing comes", 14);
      const silent = (await wordsOf(page, "view-silent")) ?? "";
      expect(/^Nothing came for \d+ seconds$/.test(silent), `silent: “${silent}”`);
      expect(!(await truth()).isLive, "it says “Live” as well");
      await until(page, async () => (await truth()).isLive, "it's live again", 18);
      expect(!(await isThere(page, "view-silent")), "it still says that nothing came");
    },
  },
  meanwhile: {
    says: "while sam plays nothing can be changed with any right, also what's natively off says why",
    async does(page) {
      const asked = () => page.evaluate(() => document.documentElement.dataset.asked ?? "");
      const wrong = [];
      for (const right of [OWNER, FRIEND, "Control", "View"]) {
        await bar(page, right);
        await page.waitForTimeout(500);
        await make(page, "sam plays as this bot");
        for (const room of ["job", "inventory", "chat"]) {
          await press(page, `room-${room}`);
          await page.waitForTimeout(400);
          const found = await app(page).evaluate((frame, id) => {
            const box = frame.querySelector(`[data-name="in-${id}"]`);
            return [
              ...box.querySelectorAll(
                "button, input, select, textarea, [role=switch], [role=slider]",
              ),
            ]
              .filter(
                (one) => one.checkVisibility() && one.closest("[data-ghost], [inert]") === null,
              )
              .map((one, nth) => {
                one.dataset.nth = String(nth);
                return {
                  nth,
                  name: one.dataset.name ?? one.closest("[data-name]")?.dataset.name ?? "",
                  label: (one.getAttribute("aria-label") ?? one.textContent ?? "")
                    .trim()
                    .slice(0, 40),
                  isDisabled: one.matches(":disabled"),
                  why: one.closest("[title]")?.getAttribute("title") ?? "",
                };
              });
          }, room);
          const from = await asked();
          for (const { nth, name, label, isDisabled, why } of found) {
            if (READS.has(name)) {
              continue;
            }
            if (isDisabled) {
              // It can't be pressed, so its reason has to be there without a press.
              if (!/sam/.test(why) && name !== "item-slot") {
                wrong.push(`${right}, ${room}: “${label || name}” is off and doesn't say why`);
              }
              continue;
            }
            await app(page)
              .locator(`[data-name="in-${room}"] [data-nth="${nth}"]`)
              .evaluate((one) => one.click(), undefined, { timeout: 2_000 })
              .catch(() => {});
            await page.waitForTimeout(50);
            if ((await app(page).locator('[role="dialog"]:not([data-ghost] *)').count()) > 0) {
              wrong.push(`${right}, ${room}: “${label || name}” opens a sheet`);
              await page.keyboard.press("Escape");
              await page.waitForTimeout(700);
            }
          }
          const now = await asked();
          if (now !== from) {
            wrong.push(`${right}, ${room}: this got through: ${now.slice(from.length).trim()}`);
          }
        }
        // Where it stands is only looked at: a press shows it, and changes nothing.
        const from = await asked();
        const shows = await isThere(page, "show-place");
        if (shows !== /Manage/.test(right)) {
          wrong.push(`${right}: “Show where it stands” is ${shows ? "" : "not "}there`);
        }
        if (shows) {
          await press(page, "show-place");
          if (!(await isThere(page, "place"))) {
            wrong.push(`${right}: “Show where it stands” shows nothing`);
          }
          if ((await asked()) !== from) {
            wrong.push(`${right}: “Show where it stands” changes something`);
          }
          await press(page, "hide-place");
        } else if (placeIn(await allWords(page)) !== null) {
          wrong.push(`${right}: it says “…${placeIn(await allWords(page))}…”`);
        }
        await make(page, "sam gives it back");
      }
      expect(wrong.length === 0, `${wrong.length}: ${wrong.join("; ")}`);
    },
  },
  here: {
    says: "“Use where it stands now” is never offered after a death or in another world",
    async does(page, option, _edition, _pen, open) {
      const NOWHERE = {
        "left at the death screen": async () => {
          await game(page, "Die");
          await game(page, "Leave the game");
        },
        "after a respawn": async () => {
          await game(page, "Die");
          await game(page, "Respawn");
          await press(page, "give-back");
        },
        "in the lobby": async () => {
          await game(page, "Go to the lobby");
          await press(page, "give-back");
        },
        "away, and without its tool": async () => {
          await game(page, "Walk 40 blocks away");
          await game(page, "Take the berries out of its first slot");
          await press(page, "give-back");
        },
      };
      const offered = async () => {
        const inNotice = await count(page, "use-here");
        await press(page, "room-job");
        await page.waitForTimeout(300);
        const onCard = await count(page, "use-here");
        await press(page, "room-view");
        return inNotice + onCard;
      };
      for (const [name, does] of Object.entries(NOWHERE)) {
        await open(page, {});
        await untilDrawn(page, option);
        await joined(page);
        await does();
        await overOf(page);
        for (const right of [OWNER, FRIEND, "Control", "View"]) {
          await bar(page, right);
          await page.waitForTimeout(400);
          const many = await offered();
          expect(many === 0, `${name}, with ${right}: it's offered ${many} times`);
        }
      }
      // And where it is offered: with no promise, to Control too, and it can be undone.
      await open(page, {});
      await untilDrawn(page, option);
      await joined(page);
      await game(page, "Walk 40 blocks away");
      await press(page, "give-back");
      await overOf(page);
      const means = (await wordsOf(page, "use-here-means")) ?? "";
      expect(
        means ===
          "This becomes BerryBot's spot. Its job goes on here, if there's something to do here.",
        `it promises “${means}”`,
      );
      await bar(page, "Control");
      await press(page, "room-job");
      await page.waitForTimeout(400);
      expect((await count(page, "use-here")) > 0, "with Control it isn't offered");
      const place = placeIn(await allWords(page));
      expect(place === null, `with Control it says “…${place}…”`);
      await bar(page, OWNER);
      await press(page, "room-view");
      // “Undo” comes under the pointer: the second half of a double click must not press it.
      await named(page, "use-here").first().dblclick();
      await page.waitForTimeout(800);
      const now = await overOf(page);
      expect(now.after === "spot", `it's “${now.after}” once it's its spot`);
      expect(!/sell/i.test(now.all), `it promises a sale: “${now.all}”`);
      await press(page, "undo-spot");
      await page.waitForTimeout(500);
      const back = await overOf(page);
      expect(
        back.after === "off" && /40 blocks/.test(back.where),
        `after Undo it says “${back.where}”`,
      );
      expect(/not on its spot/.test(await line(page)), `after Undo: “${await line(page)}”`);
    },
  },
  restart: {
    says: "Restart ends somebody's game only with Manage, unless the panel says otherwise",
    async does(page, option, _edition, _pen, open) {
      const plays = async () => /sam plays/.test((await wordsOf(page, "bot-header")) ?? "");
      await untilDrawn(page, option);
      await make(page, "sam plays as this bot");
      await bar(page, "Control");
      await page.waitForTimeout(500);
      expect(await isThere(page, "restart-button"), "with Control there's no Restart");
      await tap(page, "restart-button");
      const said = (await wordsOf(page, "note")) ?? "";
      expect(/restart it meanwhile you need Manage/.test(said), `with Control it says “${said}”`);
      expect(!(await isThere(page, "ends-game")), "with Control it asks whether to do it");
      await page.waitForTimeout(1_500);
      expect(await plays(), "with Control it ended sam's game");
      await bar(page, "View");
      await page.waitForTimeout(500);
      expect(!(await isThere(page, "restart-button")), "with View there's a Restart");
      await bar(page, FRIEND);
      await page.waitForTimeout(500);
      await tap(page, "restart-button");
      const asks = (await wordsOf(page, "ends-game")) ?? "";
      expect(
        /^This ends sam's game\. BerryBot leaves the server and joins/.test(asks),
        `“${asks}”`,
      );
      await press(page, "confirm-no");
      expect(await plays(), "Cancel ended the game");
      await tap(page, "restart-button");
      await press(page, "confirm-yes");
      await until(page, async () => !(await plays()), "with Manage it ends sam's game");
      await until(
        page,
        async () => /Online/.test((await wordsOf(page, "bot-header")) ?? ""),
        "it joins again",
        15,
      );
      await open(page, { right: "control", view: "restart:control,stop:manage" });
      await page.waitForTimeout(1_000);
      await make(page, "sam plays as this bot");
      await tap(page, "restart-button");
      expect(
        await isThere(page, "ends-game"),
        "the panel gives Control Restart, and it does nothing",
      );
      await press(page, "confirm-no");
      await tap(page, "power-button");
      const stop = (await wordsOf(page, "note")) ?? "";
      expect(/stop it meanwhile you need Manage/.test(stop), `Stop says “${stop}”`);
      expect(await plays(), "Stop ended the game all the same");
      await open(page, {});
      await untilDrawn(page, option);
      await joined(page);
      await press(page, "power-button");
      const mine = (await wordsOf(page, "ends-game")) ?? "";
      expect(
        mine.startsWith(
          "This ends your game. BerryBot leaves the server and stops selling until somebody starts it.",
        ),
        `Stop in one's own game says “${mine}”`,
      );
    },
  },
  asks: {
    says: "with the panel's switches it asks first, in a place of its own, and moves no button",
    async does(page, option, edition, _pen, open) {
      if (edition === "bedrock") {
        await open(page, { view: "bedrock:asks" });
        await untilDrawn(page, option);
        const before = await topsOf(page, ["power-button", "restart-button"]);
        await press(page, "play-as");
        const said = (await wordsOf(page, "java-too")) ?? "";
        expect(/with Minecraft: Java Edition, which you need/.test(said), `it asks “${said}”`);
        expect(
          JSON.stringify(await topsOf(page, ["power-button", "restart-button"])) ===
            JSON.stringify(before),
          "the question moves Stop and Restart",
        );
        expect(!(await isThere(page, "on-its-way")), "it doesn't wait for the answer");
        await press(page, "confirm-no");
        expect(!(await isThere(page, "java-too")), "Cancel leaves it there");
        await press(page, "play-as");
        await press(page, "confirm-yes");
        await until(page, () => isThere(page, "on-its-way"), "after Play the game is on its way");
      }
      await open(page, { view: "here:asks" });
      await untilDrawn(page, option);
      await joined(page);
      await game(page, "Walk 40 blocks away");
      await press(page, "give-back");
      await overOf(page);
      await press(page, "use-here");
      expect(await isThere(page, "use-here-confirm"), "“Use where it stands now” doesn't ask");
      expect((await overOf(page)).after === "off", "it's its spot before the answer");
      await press(page, "confirm-yes");
      expect((await overOf(page)).after === "spot", "after the answer it isn't its spot");
    },
  },
  watched: {
    says: "a view nobody touches asks, goes on with Yes, and ends without an answer",
    async does(page, option) {
      await untilDrawn(page, option);
      await make(page, "Nobody touched the view for a while");
      await until(page, () => isThere(page, "still-watching"), "it asks");
      const asks = (await wordsOf(page, "still-watching")) ?? "";
      expect(/^Are you still watching\? Yes$/.test(asks), `it asks “${asks}”`);
      // Beside the question, which lies over the middle of a low picture.
      const picture = await named(page, "view-grip").first().boundingBox();
      await page.mouse.move(picture.x + picture.width / 2, picture.y + 60);
      await page.mouse.move(picture.x + picture.width / 2 + 30, picture.y + 64, { steps: 4 });
      await page.waitForTimeout(600);
      expect(await isThere(page, "still-watching"), "it's gone before it was answered");
      await press(page, "still-watching-yes");
      await page.waitForTimeout(400);
      expect(!(await isThere(page, "still-watching")), "it asks on after Yes");
      expect(await isThere(page, "view-live"), "after Yes the view isn't there");
      await make(page, "Nobody touched the view for a while");
      const ends = await until(page, () => wordsOf(page, "view-not-now"), "it ends by itself", 40);
      expect(
        /^The view was stopped to leave room for others\. Start it again$/.test(ends),
        `it ends with “${ends}”`,
      );
      expect((await drawnOf(page)).kept === 0, "it draws on");
      await press(page, "view-again");
      await untilDrawn(page, option);
    },
  },
  begun: {
    says: "nothing the job is in the middle of is cut short, and who joined can be taken back",
    async does(page, option, edition, _pen, open) {
      for (const way of Object.keys(WAYS)) {
        for (const what of ["sale", "payout"]) {
          await open(page, { playing: way });
          await untilDrawn(page, option);
          await make(page, `The next game arrives in the middle of a ${what}`);
          await press(page, "play-as");
          const said = (await wordsOf(page, "on-its-way")) ?? "";
          for (const words of [
            "Whichever account your launcher is signed in with, you'll play as BerryBot.",
            "If you die in the game, it's BerryBot that dies. What happens to its items is the server's rule.",
            "Your launcher, Prism, starts the game",
          ]) {
            expect(said.includes(words), `${way}: before it joins it says “${said}”`);
          }
          expect(
            /only chests/.test(said) === (edition === "bedrock"),
            `${way}: whether only chests open is said wrongly: “${said}”`,
          );
          await game(page, "Your Minecraft joins");
          const waits = `Waiting for the ${what} to finish…`;
          expect(
            ((await wordsOf(page, "on-its-way")) ?? "").startsWith(waits),
            `${way}: it doesn't say “${waits}”`,
          );
          await until(page, () => isThere(page, "give-back"), `${way}: it joins after it`, 25);
        }
        expect(
          /Your Minecraft joined as Robin_2\./.test((await wordsOf(page, "joined-as")) ?? ""),
          `${way}: it doesn't say who joined`,
        );
        await press(page, "not-mine");
        const over = await overOf(page);
        expect(/Robin_2 isn't your Minecraft/.test(over.how), `${way}: “${over.how}”`);
        expect(over.again && /launcher is signed in/.test(over.all), `${way}: “${over.all}”`);
      }
    },
  },
  berries: {
    says: "without its berries the app puts them back itself, and the job goes on",
    async does(page, option) {
      await untilDrawn(page, option);
      await joined(page);
      await game(page, "Take the berries out of its first slot");
      await press(page, "give-back");
      const over = await overOf(page);
      expect(over.after === "tool" && over.again, `it's “${over.after}”: “${over.all}”`);
      expect(/Move berries there Play again/.test(over.all), `it offers “${over.all}”`);
      await press(page, "move-berries");
      await until(
        page,
        async () => (await overOf(page)).after === "spot",
        "they're back in its first slot",
      );
      await until(page, async () => /Farming|Goes on|goes on/.test(await line(page)), "it goes on");
    },
  },
  payout: {
    says: "a payout that fell due during a game waits, and is told",
    async does(page, option) {
      await untilDrawn(page, option);
      await joined(page);
      await make(page, "A payout falls due");
      await game(page, "Go to the lobby");
      await press(page, "give-back");
      const over = await overOf(page);
      const waits = (await wordsOf(page, "payout-waits")) ?? "";
      expect(/^A payout is waiting\./.test(waits), `it says “${over.all}”`);
      await page.waitForTimeout(3_000);
      expect(!/Paying/.test(await line(page)), "it's paid from another world");
    },
  },
  others: {
    says: "below Manage only that somebody played is read of the chat, and not where the bot was",
    async does(page, _option, _edition, _pen, open) {
      const PRIVATE = /whispers to you|yes, come over|Your home/;
      const chat = async () => {
        await press(page, "room-chat");
        await page.waitForTimeout(500);
        return (await wordsOf(page, "in-chat")) ?? "";
      };
      const setUp = async (more, right) => {
        await open(page, more);
        await make(page, "sam plays as this bot");
        await page.waitForTimeout(8_500);
        await bar(page, right);
        await page.waitForTimeout(400);
      };
      for (const right of ["Control", "View"]) {
        await setUp({}, right);
        const during = await chat();
        expect(!PRIVATE.test(during), `with ${right} the chat says “${during.slice(-160)}”`);
        expect(/sam plays since \d\d:\d\d/.test(during), `with ${right}: “${during.slice(-160)}”`);
        await press(page, "room-job");
        await page.waitForTimeout(400);
        const job = (await wordsOf(page, "in-job")) ?? "";
        expect(!/On its spot/.test(job), `with ${right} its card says where it is`);
        await make(page, "sam gives it back");
        const later = await chat();
        expect(!PRIVATE.test(later), `with ${right}, afterwards: “${later.slice(-160)}”`);
        expect(
          /sam played from \d\d:\d\d to \d\d:\d\d/.test(later),
          `with ${right}, afterwards: “${later.slice(-160)}”`,
        );
      }
      await setUp({}, FRIEND);
      expect(PRIVATE.test(await chat()), "with Manage the lines aren't there either");
      await setUp({ view: "chat:all" }, "View");
      expect(PRIVATE.test(await chat()), "the panel's “Everything” shows no more");
    },
  },
  sight: {
    says: "at 800×600 the way back is in sight while they play, and half of the picture afterwards",
    async does(page, option, _edition, _pen, open) {
      const steps = (...all) => all.map((one) => () => game(page, one));
      const WAYS_BACK = {
        "on its spot": [],
        "40 blocks away": steps("Walk 40 blocks away"),
        "in a hole": steps("Fall into a hole"),
        "in the lobby": steps("Go to the lobby"),
        "with a payout that waits": [
          () => make(page, "A payout falls due"),
          ...steps("Go to the lobby"),
        ],
        "without its berries": steps("Take the berries out of its first slot"),
        dead: steps("Die"),
        "not theirs": [],
      };
      const parts = [];
      for (const [name, does] of Object.entries(WAYS_BACK)) {
        await open(page, {});
        await untilDrawn(page, option);
        await joined(page);
        for (const step of does) {
          await step();
        }
        const back = await inSight(page, "give-back");
        expect(back === 1, `${name}: “Give it back” is ${Math.round(back * 100)} % in sight`);
        await press(page, name === "not theirs" ? "not-mine" : "give-back");
        await overOf(page);
        await page.waitForTimeout(500);
        const part = await inSight(page, BOX[option]);
        expect(part >= 0.5, `${name}: only ${Math.round(part * 100)} % of it are in sight`);
        parts.push(`${Math.round(part * 100)} % ${name}`);
      }
      console.log(`       in sight: ${parts.join(", ")}`);
    },
  },
  machine: {
    says: "nobody has to know what a machine is, and a Member reads no machine's name",
    async does(page, option) {
      await untilDrawn(page, option);
      await make(page, "All of the machine's views are in use");
      const full = await until(page, () => wordsOf(page, "view-not-now"), "it says why");
      expect(
        full.startsWith("BerryBot's machine can't send another live view right now.") &&
          /the computer in the fleet that keeps BerryBot online/.test(full),
        `it says “${full}”`,
      );
      for (const right of [FRIEND, "Control", "View"]) {
        await bar(page, right);
        for (const room of ["job", "view"]) {
          await press(page, `room-${room}`);
          await page.waitForTimeout(300);
          const words = await allWords(page);
          expect(!/agent-\d/.test(words), `with ${right} it names a machine in “${room}”`);
        }
        await press(page, "all-bots");
        await page.waitForTimeout(400);
        const words = await allWords(page);
        const at = words.search(/agent-\d/);
        expect(at < 0, `with ${right} the overview says “…${words.slice(at - 60, at + 30)}…”`);
        await rowOf(page).click();
        await page.waitForTimeout(400);
      }
    },
  },
  gone: {
    says: "the fleet out of reach, the app closed and somebody faster each say what came of it",
    async does(page, option, _edition, _pen, open) {
      for (const way of Object.keys(WAYS)) {
        const starts = async () => {
          await open(page, { playing: way });
          await untilDrawn(page, option);
        };
        await starts();
        await joined(page);
        await make(page, "The connection to the fleet drops");
        const lost = await until(page, () => wordsOf(page, "play-lost"), `${way}: it says so`);
        expect(/server can't be reached/.test(lost) && /gives BerryBot back/.test(lost), lost);
        const theirs = await theirMinecraft(page);
        expect(/can't be reached/.test(theirs), `${way}: their Minecraft shows “${theirs}”`);
        if (way === "page") {
          // It isn't theirs to give back any more.
          const line = await wordsOf(page, "job-line");
          expect(/waited while you played$/.test(line), `the job's line says “${line}”`);
        }
        await make(page, "The connection to the fleet is back");
        const back = await overOf(page);
        expect(back.kind === "fleet" && back.after === "spot", `${way}: “${back.all}”`);

        for (const [press1, answer] of [
          ["You close afkfleet (while you play)", "closed"],
          ["You update afkfleet (while you play)", "updated"],
        ]) {
          await starts();
          await joined(page);
          await make(page, press1);
          const asks = (await wordsOf(page, "closing")) ?? "";
          expect(/^This ends your game as BerryBot\./.test(asks), `${way}: it asks “${asks}”`);
          await page.keyboard.press("Escape");
          await page.waitForTimeout(400);
          expect(!(await isThere(page, "closing")), `${way}: Esc doesn't answer it`);
          expect(await isThere(page, "give-back"), `${way}: Esc ended the game`);
          await make(page, press1);
          await press(page, "close-anyway");
          expect((await overOf(page)).kind === answer, `${way}: it isn't told as ${answer}`);
        }

        await starts();
        await press(page, "play-as");
        await make(page, "sam is faster (while your game is on its way)");
        const late = await overOf(page);
        expect(
          late.how === "sam began to play as BerryBot a moment before you.",
          `${way}: “${late.how}”`,
        );
        expect(!(await isThere(page, "on-its-way")), `${way}: it still waits`);
      }
    },
  },
  only: {
    says: "in both editions the “?” says one true thing about names, and shows that there's more",
    async does(page, option, edition, pen) {
      await untilDrawn(page, option);
      await press(page, "view-about");
      const said = (await wordsOf(page, "view-leaves-out")) ?? "";
      const names = [/with their name over it/, /doesn't tell a view (their names|who's who)/];
      const has = names.map((one) => one.test(said));
      expect(!(has[0] && has[1]), `it says both: “${said}”`);
      expect(option === "c" || has[edition === "java" ? 0 : 1], `it says “${said}”`);
      const sees = await app(page).evaluate((frame) => {
        const text = frame.querySelector('[data-name="view-about-text"]');
        const more = frame.querySelector('[data-name="more-below"]');
        return {
          isLong: text.scrollHeight > text.clientHeight + 4,
          hasSign: more?.checkVisibility() === true,
        };
      });
      expect(sees.isLong === sees.hasSign, `there's more below: ${JSON.stringify(sees)}`);
      if (option === "c") {
        for (const sign of ["The bot", "A player", "A mob", "An animal", "Its spot", "roof"]) {
          expect(said.includes(sign), `the map's signs don't say “${sign}”: “${said}”`);
        }
        await press(page, "close-about");
        const map = await coloursOf(page, pen, "view-map");
        expect(map.colours >= 20, "the map isn't there");
      }
    },
  },
};
