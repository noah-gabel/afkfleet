// Checks what must never go wrong in the live view and in playing as a bot (D7), in every option, on Java and
// on Bedrock: nothing is drawn before the view's room is opened or after it's left, and nothing at all below
// Manage; where there should be a picture there really is one; every state in which there's none says why and
// what helps; while somebody plays nothing of the bot can be changed; each way a game ends gives its own
// result, and a bot left away from its spot never goes on with its job by itself; and nothing that arrives
// moves what's under the pointer or has the focus.
//
// Run `pnpm single` first, then from this folder: `node scripts/check-d7.mjs`; with names, only those, and with
// `a`, `b`, `c`, `java` or `bedrock` only there. Another build is checked with `--file=…`, such as one without
// a guard, to see the check fail on it. It ends with 1 if one of them failed. About fifteen minutes for all of
// it, so rather in pieces.
import { resolve } from "node:path";
import process from "node:process";
import { SAID } from "./check-d7-said.mjs";
import {
  bar,
  coloursOf,
  count,
  drawnOf,
  expect,
  game,
  isNear,
  isThere,
  joined,
  make,
  NEAR,
  overOf,
  press,
  rowOf,
  seenIn,
  until,
  untilDrawn,
  WAYS,
  watchDrawing,
  wordsOf,
} from "./d7.mjs";
import { app, chromium, FILE, load, named } from "./edge.mjs";

/** What the bar calls the Owner's right. */
const MANAGE = "Manage (the Owner)";

/** Every way a game ends, what makes it end so, and what has to be said then. */
const ENDS = {
  "on its spot": {
    does: async (page) => {
      await game(page, "Walk 40 blocks away");
      await game(page, "Walk back onto its spot");
      await press(page, "give-back");
    },
    after: "spot",
    how: /^$/,
    // Whether it had rested by then is a matter of a moment.
    where: /^BerryBot is on its spot(\. Its job goes on in a few seconds|, and its job goes on)\.$/,
  },
  "away from its spot": {
    does: async (page) => {
      await game(page, "Walk 40 blocks away");
      await press(page, "give-back");
    },
    after: "off",
    how: /^$/,
    where: /^BerryBot is 40 blocks from its spot\. Its job waits until somebody brings it back\.$/,
    again: true,
    here: true,
  },
  "in another world": {
    does: async (page) => {
      await game(page, "Go to the lobby");
      await press(page, "give-back");
    },
    after: "world",
    how: /^$/,
    where:
      /^BerryBot is in the lobby\. Its job waits until somebody brings it back to the farm world\.$/,
    again: true,
  },
  "without its tool": {
    does: async (page) => {
      await game(page, "Take the berries out of its first slot");
      await press(page, "give-back");
    },
    after: "tool",
    how: /^$/,
    where: /^BerryBot needs sweet berries in its first slot\. Its job waits until they're there\.$/,
    again: true,
  },
  "by closing the game": {
    does: async (page) => {
      await game(page, "Walk 40 blocks away");
      await game(page, "Leave the game");
    },
    after: "off",
    how: /^$/,
    where: /^BerryBot is 40 blocks from its spot/,
    again: true,
    here: true,
  },
  "ended by sam": {
    does: (page) => make(page, "sam ends your game (while you play)"),
    after: "spot",
    // sam never had it: that isn't “took it back”.
    how: /^sam ended your game as BerryBot\.$/,
    where: /^BerryBot is on its spot/,
  },
  stopped: {
    // On the screen of its own there's no Stop: it's on the bot's card then.
    does: async (page, way) => {
      if (way === "screen") {
        await press(page, "all-bots");
        const card = named(page, "bot-card").filter({ hasText: "BerryBot" });
        await card.locator('[data-name="power-button"]').click();
        await page.waitForTimeout(400);
        await card.locator('[data-name="confirm-yes"]').click();
        await page.waitForTimeout(400);
        await rowOf(page).click();
        await page.waitForTimeout(400);
      } else {
        await press(page, "power-button");
        await press(page, "confirm-yes");
      }
    },
    after: "stopped",
    how: /^You stopped BerryBot, and that ended your game\.$/,
    where: /^BerryBot has left the server, and does nothing until somebody starts it\.$/,
  },
  stalled: {
    does: (page) => game(page, "The connection stalls"),
    says: "play-stalled",
    after: "spot",
    how: /^Your game's connection didn't come back, so BerryBot was given back\.$/,
    where: /^BerryBot is on its spot/,
  },
  "kicked: it restarts": {
    does: (page) => make(page, "HugoSMP kicks BerryBot: it restarts"),
    after: "gone",
    how: /^HugoSMP restarted\. BerryBot joins again by itself\.$/,
    where: /^Its job goes on once it's back\.$/,
  },
  "kicked: its account joined elsewhere": {
    does: (page) => make(page, "HugoSMP kicks BerryBot: somebody joined with its account"),
    after: "stopped",
    how: /^Somebody joined with BerryBot's account\. It waits until you start it again\.$/,
    where: /^$/,
  },
  "kicked: it's banned": {
    does: (page) => make(page, "HugoSMP kicks BerryBot: it's banned"),
    after: "stopped",
    how: /^HugoSMP refused BerryBot\. It said:/,
    where: /^$/,
  },
  "at the death screen": {
    does: async (page) => {
      await game(page, "Die");
      await until(page, () => isThere(page, "play-dead"), "it says that the bot is dead");
      await game(page, "Leave the game");
    },
    after: null,
    how: /^$/,
    where: /^BerryBot died, and came back to life where the server puts everybody\./,
  },
};

/** Where parts of the page stand: none of these may move when something arrives. */
const placesOf = (page) =>
  app(page).evaluate((frame) => {
    const places = {};
    for (const name of [
      "bot-header",
      "power-button",
      "glance",
      "job-line",
      "rooms",
      "room-chat",
      "under-view",
      "view-grip",
      "view-about",
      "fill-window",
      "bot-row",
      "bot-card",
    ]) {
      [...frame.querySelectorAll(`[data-name="${name}"]`)]
        .filter((one) => one.checkVisibility() && one.closest("[data-ghost]") === null)
        .forEach((one, nth) => {
          const { left, top, width, height } = one.getBoundingClientRect();
          places[`${name} ${nth}`] = { left, top, width, height };
        });
    }
    return places;
  });

/** Everything in the page that can be pressed or written in, with what it's called. */
const pressables = (page) =>
  app(page).evaluate((frame) => {
    const all = [
      ...frame.querySelectorAll(
        "main button, main input, main select, main textarea, main [role=switch]",
      ),
    ].filter(
      (one) =>
        one.checkVisibility() &&
        one.closest("[data-ghost], [inert]") === null &&
        !one.matches(":disabled"),
    );
    return all.map((one, nth) => {
      one.dataset.nth = String(nth);
      return {
        nth,
        name: one.closest("[data-name]")?.dataset.name ?? "",
        label: (one.getAttribute("aria-label") ?? one.textContent ?? "").trim().slice(0, 50),
        isOff: one.getAttribute("aria-disabled") === "true",
      };
    });
  });

/** What stays the person's: the game itself, how the page looks, and what's only looked at. */
const THEIRS = new Set([
  "give-back",
  "take-back",
  "power-button",
  // What it says to whoever may not is looked at in “restart”.
  "restart-button",
  "not-mine",
  "its-eyes",
  "its-own",
  "back",
  "fill-window",
  "view-about",
  "view-back",
  "to-this-pc",
  "zoom-in",
  "zoom-out",
  "room-job",
  "room-inventory",
  "room-chat",
  "room-view",
  "job-line",
  "show-place",
  "copy-place",
  "exchanges-link",
]);

const CHECKS = {
  room: {
    says: "nothing is drawn before the view's room is opened, and nothing after it's left",
    choices: { room: "job" },
    async does(page, option) {
      await page.waitForTimeout(2_500);
      const before = await drawnOf(page);
      expect(
        before.deep === 0 && before.calls === 0 && before.pictures === 0,
        `before the room is opened there's ${JSON.stringify(before)}`,
      );
      for (const round of ["the first time", "the second time"]) {
        await press(page, "room-view");
        await untilDrawn(page, option);
        const during = await drawnOf(page);
        expect(during.kept === 1, `${round} ${during.kept} pictures in 3D are open`);
        await press(page, "room-inventory");
        await page.waitForTimeout(400);
        const after = await drawnOf(page);
        expect(after.there === 0, `${after.there} pictures are still in the page`);
        expect(after.kept === 0, `${after.kept} pictures in 3D still hold the PC's drawing`);
        await page.waitForTimeout(1_500);
        const later = await drawnOf(page);
        expect(
          later.calls === after.calls && later.frames === after.frames,
          `it draws on after the room was left: ${JSON.stringify([after, later])}`,
        );
      }
    },
  },
  right: {
    says: "below Manage there's no picture, and the page says who can give the right",
    async does(page) {
      for (const right of ["Control", "View"]) {
        await bar(page, right);
        await page.waitForTimeout(1_500);
        const from = await drawnOf(page);
        await page.waitForTimeout(1_500);
        const now = await drawnOf(page);
        expect(now.there === 0 && now.kept === 0, `with ${right} there's a picture`);
        expect(now.calls === from.calls, `with ${right} it draws on`);
        const said = (await wordsOf(page, "view-needs")) ?? "";
        expect(
          /takes the right “Manage”/.test(said) && /alex can give it to you/.test(said),
          `with ${right} it says “${said}”`,
        );
        for (const name of ["play-as", "fill-window", "view-grip", "take-back"]) {
          expect(!(await isThere(page, name)), `with ${right} there's “${name}”`);
        }
      }
    },
  },
  picture: {
    says: "the picture is really there, at both sizes and filling the window",
    async does(page, option, _, pen) {
      const holds = async (name, where) => {
        const found = await coloursOf(page, pen, name);
        expect(
          found.colours >= 20 && found.most < 0.75,
          `${name} ${where} has ${found.colours} colours, one of them ${Math.round(found.most * 100)} %`,
        );
        return found;
      };
      const names = option === "c" ? ["view-map", "view-picture"] : ["view-picture"];
      for (const size of ["800", "1100"]) {
        await page.evaluate((w) => {
          const at = new URLSearchParams(location.hash.slice(1));
          at.set("w", w);
          location.hash = at.toString();
        }, size);
        await page.waitForTimeout(700);
        await untilDrawn(page, option);
        for (const name of names) {
          const small = await holds(name, `at ${size}`);
          await press(page, "fill-window");
          await page.waitForTimeout(500);
          expect(await isThere(page, "filled-bar"), "the filled view has no bar");
          const bar = await wordsOf(page, "filled-bar");
          expect(/BerryBot/.test(bar) && /Online/.test(bar), `its bar says “${bar}”`);
          const large = await holds(name, `filling the window at ${size}`);
          expect(
            large.high > small.high * 1.2,
            `filled it's ${large.high} px and not ${small.high}`,
          );
          await page.keyboard.press("Escape");
          await page.waitForTimeout(500);
          expect(!(await isThere(page, "filled-bar")), "Esc doesn't go back to the page");
          await holds(name, `after it filled the window at ${size}`);
        }
      }
      if (option === "c") {
        await make(page, "This PC can't draw the view");
        await page.waitForTimeout(700);
        await holds("view-map", "on a PC that can't draw");
        expect((await count(page, "view-picture")) === 0, "there's a picture in 3D all the same");
      }
    },
  },
  names: {
    says: "nobody's name covers another's, however close they stand",
    async does(page) {
      const apart = async (where, seconds) => {
        const end = Date.now() + seconds * 1_000;
        let most = 0;
        while (Date.now() < end) {
          const { names, over } = await app(page).evaluate((frame) => {
            const all = [...frame.querySelectorAll('[data-name="view-name"]:not([hidden])')].map(
              (one) => ({
                who: one.dataset.who,
                in: one.parentElement,
                box: one.getBoundingClientRect(),
              }),
            );
            const over = all.flatMap((a, nth) =>
              all
                .slice(nth + 1)
                .filter(
                  (b) =>
                    a.in === b.in &&
                    a.box.left < b.box.right &&
                    b.box.left < a.box.right &&
                    a.box.top < b.box.bottom &&
                    b.box.top < a.box.bottom,
                )
                .map((b) => `${a.who} and ${b.who}`),
            );
            return { names: all.length, over };
          });
          expect(over.length === 0, `${where}, ${over.join(", ")} lie over each other`);
          most = Math.max(most, names);
          await page.waitForTimeout(120);
        }
        return most;
      };
      await make(page, "A player comes near");
      await make(page, "A mob walks into the farm");
      await apart("on the page", 8);
      await press(page, "fill-window");
      const most = await apart("filling the window", 12);
      await page.keyboard.press("Escape");
      await make(page, "BerryBot changes worlds");
      const inLobby = await apart("in the lobby", 8);
      expect(Math.max(most, inLobby) > 0, "no name was ever there, so this showed nothing");
    },
  },
  "not-now": {
    says: "each time there's no picture it says why, and what helps",
    async does(page, option) {
      const gone = async (what) => {
        const { there } = await drawnOf(page);
        expect(there === 0, `${what}: ${there} pictures are there all the same`);
      };
      const says = async (what, why, helps) => {
        const said = await until(page, () => wordsOf(page, "view-not-now"), `it says why: ${what}`);
        expect(why.test(said) && helps.test(said), `${what}: “${said}”`);
        await gone(what);
      };
      const back = () => untilDrawn(page, option);
      await make(page, "Its machine is too old for the view");
      await says("too old", /machine is too old/, /An admin has to update it/);
      await make(page, "Its machine was updated for the view");
      await back();
      await make(page, "BerryBot changes worlds");
      await says("another world", /is changing worlds/, /goes on in a moment/);
      await back();
      expect(
        !(await isNear(page)) || (await seenIn(page)) === null,
        "in the lobby Fieldmouse is still there",
      );
      await make(page, "All of the machine's views are in use");
      await says(
        "all in use",
        /^BerryBot's machine can't send another live view right now\./,
        /Try again$/,
      );
      await press(page, "view-again");
      expect(
        /can't send another/.test((await wordsOf(page, "note")) ?? ""),
        "too early it says nothing",
      );
      await make(page, "sam plays as this bot");
      await says("sam plays", /sam plays as BerryBot/, /once sam gives BerryBot back/);
      await make(page, "sam gives it back");
      await page.waitForTimeout(24_000);
      await press(page, "view-again");
      await back();
      await make(page, "Your live view is opened on another PC");
      await says(
        "one's own other PC",
        /^Your live view is open on another PC\./,
        /Use it here instead$/,
      );
      await press(page, "view-again");
      await back();
    },
  },
  waits: {
    says: "what it says while the view comes, falls behind, is drawn slowly or not at all",
    async does(page, option) {
      expect(
        /Getting BerryBot's view/.test((await wordsOf(page, "view-starting")) ?? ""),
        "it doesn't say that the view is on its way",
      );
      await untilDrawn(page, option);
      await until(page, () => isThere(page, "view-live"), "it says that it's live");
      await make(page, "The view falls behind");
      // As late as what's drawn really is, against what's said, a few times a second until it's over.
      const samples = [];
      for (let i = 0; i < 90; i += 1) {
        const now = await app(page).evaluate((frame) => ({
          late: Math.max(
            ...[...frame.querySelectorAll("[data-late]")].map((one) => Number(one.dataset.late)),
          ),
          isSaid: frame.querySelector('[data-name="view-behind"]') !== null,
          isLive: frame.querySelector('[data-name="view-live"]') !== null,
        }));
        samples.push(now);
        await page.waitForTimeout(200);
      }
      const late = samples.filter((one) => one.late > 0.7);
      expect(late.length > 10, `it was late in only ${late.length} looks`);
      expect(
        late.every(({ isSaid, isLive }) => isSaid && !isLive),
        "the picture is late and it doesn't say so",
      );
      expect(
        samples.every(({ isSaid, isLive }) => isSaid !== isLive),
        "it says both, or neither",
      );
      expect(samples.at(-1).isLive, "it's never live again");
      await make(page, "The window was in the background for a minute");
      const again = await until(page, () => wordsOf(page, "view-starting"), "it gets it again");
      expect(/was in the background/.test(again), `after the background: “${again}”`);
      await untilDrawn(page, option);
      await make(page, "This PC draws slowly");
      const slow = await until(page, () => wordsOf(page, "view-slow"), "it says that it's slow");
      expect(/draws slowly/.test(slow) && /16 blocks/.test(slow), `slow: “${slow}”`);
      const plain = (await wordsOf(page, "view-plain")) ?? "";
      expect(
        /plain colours/.test(plain) && /This PC/.test(plain),
        `without textures it says “${plain}”`,
      );
      await make(page, "This PC can't draw the view");
      const cannot = await until(page, () => wordsOf(page, "view-cannot"), "it says it can't");
      expect(/^This PC can't draw the view\./.test(cannot), `can't be drawn: “${cannot}”`);
      expect((await drawnOf(page)).kept === 0, "a picture in 3D is still open");
      const isLive = await named(page, "view-live").first().isVisible();
      expect(
        isLive === (option === "c"),
        `where nothing is drawn, “Live” is ${isLive ? "still" : "not"} there`,
      );
      await press(page, "view-about");
      const leaves = (await wordsOf(page, "view-leaves-out")) ?? "";
      expect(/leaves out/.test(leaves) && /light/.test(leaves), `behind the “?”: “${leaves}”`);
    },
  },
  offline: {
    says: "a bot that isn't online has no view, and it says what helps",
    async does(page, option) {
      await untilDrawn(page, option);
      await press(page, "power-button");
      const said = await until(page, () => wordsOf(page, "view-not-now"), "it says why");
      expect(/isn't online/.test(said) && /Start it/.test(said), `offline: “${said}”`);
      expect((await drawnOf(page)).there === 0, "there's a picture all the same");
    },
  },
  locked: {
    says: "while somebody plays nothing of the bot can be changed, and each thing says why",
    async does(page) {
      const askedOf = () => page.evaluate(() => document.documentElement.dataset.asked ?? "");
      for (const who of ["sam", "you"]) {
        if (who === "sam") {
          await make(page, "sam plays as this bot");
        } else {
          await make(page, "sam gives it back");
          await press(page, "room-view");
          await page.waitForTimeout(750);
          await joined(page);
        }
        const why =
          who === "sam"
            ? /until sam gives it back|not while sam plays|sam plays as|sam is playing as/i
            : /until you give it back|not while you play|you're playing as/i;
        const line = await wordsOf(page, "job-line");
        expect(
          who === "sam"
            ? /waits until sam gives it back/.test(line)
            : /waits until you give it back/.test(line),
          `the job's line says “${line}”`,
        );
        /** What got through, or didn't say why: all of it is told, not only the first. */
        const wrong = [];
        let from = await askedOf();
        let off = 0;
        for (const room of ["job", "inventory", "chat"]) {
          await press(page, `room-${room}`);
          await page.waitForTimeout(500);
          const all = (await pressables(page)).filter(({ name }) => !THEIRS.has(name));
          expect(all.length > 0, `nothing can be pressed in “${room}”: that isn't looked at`);
          for (const { nth, name, label } of all) {
            // Anew each time: what was pressed before may have changed the page.
            const one = (await pressables(page))[nth];
            if (one === undefined || one.name !== name) {
              wrong.push(`“${label || name}” in ${room} is gone`);
              continue;
            }
            const isRead = await app(page)
              .locator(`[data-nth="${nth}"]`)
              .evaluate((it) => {
                it.focus();
                it.click();
                return it.readOnly === true;
              });
            await page.waitForTimeout(80);
            const now = await askedOf();
            if (now !== from) {
              wrong.push(
                `“${label || name}” in ${room} got through: ${now.slice(from.length).trim()}`,
              );
              from = now;
            }
            const sheet = app(page).locator('[role="dialog"]:not([data-ghost] *)').last();
            if ((await sheet.count()) > 0) {
              wrong.push(`“${label || name}” in ${room} opens a sheet`);
              await sheet.getByRole("button", { name: "Close" }).first().click();
              await page.waitForTimeout(700);
            }
            if (!(await isThere(page, "rooms"))) {
              wrong.push(`“${label || name}” in ${room} leads away`);
              await rowOf(page).click();
              await page.waitForTimeout(500);
              await press(page, `room-${room}`);
            }
            // An empty slot is always off; what moving an item says is looked at below.
            if (one.isOff && !isRead && name !== "item-slot") {
              off += 1;
              const said = (await wordsOf(page, "note")) ?? "";
              if (!why.test(said)) {
                wrong.push(`“${label || name}” in ${room} says “${said}”`);
              }
            }
          }
          expect(wrong.length === 0, `${wrong.length}: ${wrong.join("; ")}`);
          if (room === "job") {
            expect((await count(page, "locked-note")) > 0, "no title says that it's off");
          }
          if (room === "inventory") {
            const slots = named(page, "item-slot").filter({ visible: true });
            const filled = slots.first();
            await filled.press("Enter");
            await page.waitForTimeout(150);
            await slots.nth(5).evaluate((one) => one.click());
            await page.waitForTimeout(300);
            expect((await askedOf()) === from, "an item was moved");
            const said = await app(page).evaluate(
              (frame) => frame.querySelector('[data-name="in-inventory"]').innerText,
            );
            const noted = (await wordsOf(page, "note")) ?? "";
            expect(why.test(said) || why.test(noted), "moving an item doesn't say why it's off");
          }
          if (room === "chat") {
            const field = named(page, "chat-input").first();
            await field.focus();
            await page.keyboard.type("hello");
            await page.keyboard.press("Enter");
            await page.waitForTimeout(150);
            expect((await askedOf()) === from, "a chat line was sent");
            expect((await field.inputValue()) === "", "the chat's field takes letters");
            const said = `${await field.getAttribute("placeholder")} ${await wordsOf(page, "note")}`;
            expect(why.test(said), `the chat's field says “${said}”`);
          }
        }
        expect(off >= 6, `only ${off} things were off: they aren't told`);
        // And everything is back afterwards.
        if (who === "sam") {
          await make(page, "sam gives it back");
          await press(page, "room-job");
          expect((await app(page).locator("[data-was-open]").count()) === 0, "some stay off");
          await make(page, "sam plays as this bot");
        }
      }
    },
  },
  ends: {
    says: "each way a game ends says so in its own words, in both ways of playing",
    async does(page, option, edition, _pen, open) {
      const texts = new Map();
      for (const way of Object.keys(WAYS)) {
        for (const [name, end] of Object.entries(ENDS)) {
          await open(page, { playing: way });
          await untilDrawn(page, option);
          await joined(page);
          const is = `${name}, ${WAYS[way].toLowerCase()}`;
          expect(
            (await isThere(page, "play-screen")) === (way === "screen"),
            `${is}: the wrong way of playing`,
          );
          expect(
            /can't be verified/.test((await wordsOf(page, "chat-notice")) ?? ""),
            `${is}: nothing about the game's notice`,
          );
          await end.does(page, way);
          if (end.says !== undefined) {
            await until(page, () => isThere(page, end.says), `${is}: it says ${end.says}`);
          }
          const over = await overOf(page, 12);
          expect(end.after === null || over.after === end.after, `${is}: it's “${over.after}”`);
          expect(end.how.test(over.how), `${is}: how it ended is “${over.how}”`);
          expect(end.where.test(over.where), `${is}: where it is is “${over.where}”`);
          if (end.after !== null) {
            expect(over.again === (end.again ?? false), `${is}: “Play again” is ${over.again}`);
            expect(over.here === (end.here ?? false), `${is}: “Use where…” is ${over.here}`);
          }
          if (name !== "by closing the game") {
            const words = over.all;
            const same = [...texts].find(([key, said]) => said === words && !key.startsWith(name));
            expect(same === undefined, `${is} says the same as ${same?.[0]}`);
            texts.set(is, words);
          }
        }
      }
      console.log(`       ${texts.size} endings on ${edition}`);
    },
  },
  waiting: {
    says: "a bot left away from its spot never goes on with its job by itself, one on its spot does",
    async does(page, option) {
      await untilDrawn(page, option);
      await joined(page);
      await game(page, "Walk 40 blocks away");
      await press(page, "give-back");
      const over = await overOf(page);
      expect(over.after === "off", `it's “${over.after}”`);
      if (option === "c") {
        // The map measures from where the bot is drawn: that's as far as the words say, from the start.
        const off = await until(
          page,
          () => wordsOf(page, "spot-is-off"),
          "the map says where it is",
        );
        expect(/^Its spot is 40 blocks away/.test(off), `the map says “${off}”`);
      }
      for (let i = 0; i < 32; i += 1) {
        await page.waitForTimeout(500);
        const line = await wordsOf(page, "job-line");
        expect(/not on its spot/.test(line), `after ${(i + 1) / 2} s its line says “${line}”`);
      }
      const later = await overOf(page);
      expect(later.after === "off" && later.here, "the notice is gone before it was read");
      await press(page, "use-here");
      expect((await overOf(page)).after === "spot", "where it stands isn't its spot");
      if (option === "c") {
        await page.waitForTimeout(500);
        expect(!(await isThere(page, "spot-is-off")), "the map looks for its spot elsewhere");
      }
      await until(
        page,
        async () => !/goes on in|Paused/.test(await wordsOf(page, "job-line")),
        "it goes on with its job there",
        20,
      );
      await press(page, "read-it");
      expect(!(await isThere(page, "game-over")), "the notice stays after it was read");
    },
  },
  whose: {
    says: "Stop says whose game it ends, and only with Manage it can be taken back",
    async does(page) {
      await make(page, "sam plays as this bot");
      for (const right of [MANAGE, "Control", "View"]) {
        await bar(page, right);
        await page.waitForTimeout(700);
        expect(
          (await isThere(page, "take-back")) === (right === MANAGE),
          `“Take it back” with ${right}: ${await isThere(page, "take-back")}`,
        );
        expect(!(await isThere(page, "give-back")), `“Give it back” is there with ${right}`);
        const stops = await isThere(page, "power-button");
        expect(stops === (right !== "View"), `Stop with ${right}: ${stops}`);
        if (stops) {
          await press(page, "power-button");
          const asked = (await wordsOf(page, "bot-header")) ?? "";
          expect(
            asked.includes(
              "This ends sam's game. BerryBot leaves the server and stops selling until somebody starts it.",
            ),
            `Stop with ${right} asks “${asked}”`,
          );
          await press(page, "confirm-no");
          expect(/sam plays/.test(await wordsOf(page, "bot-header")), "Cancel ended the game");
        }
      }
      await bar(page, "Control");
      await press(page, "power-button");
      await press(page, "confirm-yes");
      await until(
        page,
        async () => !/sam plays/.test(await wordsOf(page, "bot-header")),
        "Stop ends sam's game",
      );
      await bar(page, MANAGE);
    },
  },
  reads: {
    says: "who plays is said on the page, on the card and in the row, for everyone who sees the bot",
    async does(page) {
      await make(page, "sam plays as this bot");
      for (const right of ["View", "Control", MANAGE]) {
        await bar(page, right);
        await page.waitForTimeout(600);
        const head = (await wordsOf(page, "bot-header")) ?? "";
        expect(/sam plays as this bot/.test(head), `the page with ${right}: “${head}”`);
        const line = (await wordsOf(page, "job-line")) ?? "";
        expect(/waits until sam gives it back/.test(line), `its job with ${right}: “${line}”`);
        const row = rowOf(page);
        const label = await row.getAttribute("aria-label");
        expect(/sam plays/.test(label), `its row with ${right}: “${label}”`);
        await press(page, "all-bots");
        const card = await named(page, "bot-card")
          .filter({ hasText: "BerryBot" })
          .evaluate((one) => one.innerText.replace(/\s+/g, " "));
        expect(/sam plays as this bot/.test(card), `its card with ${right}: “${card}”`);
        expect(
          /Take it back/.test(card) === (right === MANAGE),
          `“Take it back” on the card with ${right}: “${card}”`,
        );
        await row.click();
        await page.waitForTimeout(500);
      }
    },
  },
  keys: {
    says: "the picture is one stop of Tab, the arrows move it, and a button puts it back",
    async does(page, option) {
      await untilDrawn(page, option);
      const grip = named(page, "view-grip").first();
      await grip.focus();
      const isMoved = async () =>
        (await named(page, "view-back").first().getAttribute("aria-disabled")) !== "true";
      expect(!(await isMoved()), "it's moved before anybody did");
      await page.keyboard.press("ArrowRight");
      await page.waitForTimeout(400);
      expect(await isMoved(), "an arrow does nothing");
      expect(
        await grip.evaluate((one) => one === document.activeElement),
        "an arrow takes the focus away",
      );
      if (option !== "a") {
        await press(page, "view-back");
        await grip.focus();
        await page.keyboard.press("+");
        await page.waitForTimeout(400);
        expect(await isMoved(), "+ does nothing");
        await page.keyboard.press("-");
      }
      await page.keyboard.press("Home");
      await page.waitForTimeout(400);
      expect(!(await isMoved()), "Home doesn't put it back");
      await page.keyboard.press("Tab");
      expect(
        !(await grip.evaluate((one) => one.contains(document.activeElement))),
        "Tab stays in the picture",
      );
    },
  },
  still: {
    says: "nothing that arrives moves what's under the pointer or has the focus",
    async does(page, option, _edition, _pen, open) {
      /** The page has come to rest after it was opened. */
      const settled = async () => {
        await untilDrawn(page, option);
        await page.waitForTimeout(1_200);
      };
      const stays = async (what, does, wait = 900) => {
        const before = await placesOf(page);
        await page.evaluate(() => {
          window.had = document.activeElement;
        });
        await does();
        for (const moment of [150, wait]) {
          await page.waitForTimeout(moment);
          const after = await placesOf(page);
          for (const [name, was] of Object.entries(before)) {
            const is = after[name];
            // The picture's own hold goes with the picture; its place stays.
            if (is === undefined && /^(view-grip|bot-card|bot-row)/.test(name)) {
              continue;
            }
            expect(is !== undefined, `${what}: “${name}” is gone`);
            const far = Object.keys(was).filter((side) => Math.abs(was[side] - is[side]) > 1);
            expect(
              far.length === 0,
              `${what}: “${name}” changed: ${far.map((side) => `${side} ${Math.round(was[side])} to ${Math.round(is[side])}`).join(", ")}`,
            );
          }
        }
        // The one button changes its words, and stays the same one; what follows a part that's gone has it.
        const now = await page.evaluate(() => {
          const on = document.activeElement;
          const isWell =
            on === window.had ||
            (!window.had.isConnected &&
              on?.closest('[data-key="game"], [data-name="follows"]') != null);
          return isWell ? null : (on?.dataset.name ?? on?.tagName);
        });
        expect(now === null, `${what}: the focus went to “${now}”`);
      };
      await settled();
      await named(page, "room-view").first().focus();
      for (const what of [
        "A player comes near",
        "A mob walks into the farm",
        "The view falls behind",
        "sam plays as this bot",
        "sam gives it back",
        "An invisible player stands beside it",
        "Fieldmouse goes away",
        "Fieldmouse comes back",
        "The graphics are lost",
        "Nobody touched the view for a while",
        "All of the machine's views are in use",
        "Your live view is opened on another PC",
        "Its machine is too old for the view",
        "Its machine was updated for the view",
        "BerryBot changes worlds",
        "HugoSMP kicks BerryBot: it restarts",
      ]) {
        await stays(what, () => make(page, what));
      }
      // The place for one's own game opens at one's own press, and from then on nothing moves.
      await open(page, {});
      await settled();
      await make(page, "Your Minecraft is another version than the bots'");
      await named(page, "play-as").first().focus();
      await page.keyboard.press("Enter");
      await page.waitForTimeout(1_200);
      await stays("a wrong version comes", () => game(page, "Your Minecraft joins"));
      expect(/The bots play on/.test(await app(page).innerText()), "a wrong version isn't told");
      await open(page, {});
      await settled();
      await make(page, "The next game arrives in the middle of a payout");
      await named(page, "play-as").first().focus();
      await page.keyboard.press("Enter");
      await page.waitForTimeout(1_200);
      const isIn = () => until(page, () => isThere(page, "give-back"), "they're in", 25);
      const ways = [
        ["it's there, and waits for the payout", () => game(page, "Your Minecraft joins")],
        ["it joins", isIn],
        ["it walks away", () => game(page, "Walk 40 blocks away")],
        ["it dies", () => game(page, "Die")],
        ["it respawns", () => game(page, "Respawn")],
        ["the connection stalls", () => game(page, "The connection stalls"), 9_000],
      ];
      for (const [what, does, wait] of ways) {
        await stays(what, does, wait);
      }
      expect(
        (await overOf(page)).how.includes("didn't come back"),
        "it wasn't given back by itself",
      );
      // On the page the button is another one once the game has ended by itself: a press that was meant for
      // “Give it back” must not begin a new game.
      await open(page, {});
      await settled();
      await joined(page);
      const give = await named(page, "give-back").first().elementHandle();
      await make(page, "sam ends your game (while you play)");
      await give.evaluate((one) => one.click());
      await page.waitForTimeout(500);
      expect(
        !(await isThere(page, "cancel-waiting")) && (await isThere(page, "game-over")),
        "a press meant for “Give it back” begins a new game",
      );
      // A game on a screen of its own replaces the page: nothing else to press may come under the pointer.
      await open(page, { playing: "screen" });
      await settled();
      const under = async (name) => {
        const box = await named(page, name).first().boundingBox();
        const at = [box.x + box.width / 2, box.y + box.height / 2];
        await page.mouse.move(...at);
        return at;
      };
      const pressableAt = ([x, y]) =>
        page.evaluate(
          ([left, top]) =>
            document
              .elementFromPoint(left, top)
              ?.closest('[data-slot="app-window"] button, [data-slot="app-window"] a')?.dataset
              .name ?? null,
          [x, y],
        );
      await press(page, "play-as");
      for (const name of ["cancel-waiting", "room-chat", "power-button"]) {
        if (await isThere(page, name)) {
          const at = await under(name);
          await game(page, "Your Minecraft joins");
          await isIn();
          await page.waitForTimeout(700);
          const now = await pressableAt(at);
          expect(
            now === null,
            `the game joins with the pointer on “${name}”: now it's on “${now}”`,
          );
          const on = await under("give-back");
          await make(page, "sam ends your game (while you play)");
          await page.waitForTimeout(700);
          const then = await pressableAt(on);
          expect(then === null, `sam ends it while one is about to: it's on “${then}”`);
          await open(page, { playing: "screen" });
          await settled();
          await press(page, "play-as");
        }
      }
    },
  },
  cards: {
    says: "a card doesn't change its height when somebody begins to play",
    async does(page) {
      await press(page, "all-bots");
      await page.waitForTimeout(500);
      const before = await placesOf(page);
      for (const what of ["sam plays as this bot", "sam gives it back"]) {
        await make(page, what);
        await page.waitForTimeout(800);
        const after = await placesOf(page);
        for (const name of Object.keys(before).filter((one) => one.startsWith("bot-card"))) {
          expect(
            Math.abs(after[name].height - before[name].height) <= 1 &&
              Math.abs(after[name].top - before[name].top) <= 1,
            `${what}: ${name} went from ${JSON.stringify(before[name])} to ${JSON.stringify(after[name])}`,
          );
        }
      }
    },
  },
  begins: {
    says: "before the game joins it says what will come, and a wrong game or none says what to do",
    async does(page, option, edition) {
      await untilDrawn(page, option);
      expect(
        (await isThere(page, "play-with-java")) === (edition === "bedrock"),
        "whether Minecraft: Java Edition is needed is said wrongly",
      );
      await press(page, "play-as");
      const said = (await wordsOf(page, "on-its-way")) ?? "";
      expect(
        /can't be verified/.test(said) &&
          /expected/.test(said) &&
          /stays where you leave it/.test(said),
        `before it joins it says “${said}”`,
      );
      expect(
        // In A the button has given its place to the words: they say it.
        /Starting|Waiting for your Minecraft|is on its way/.test(
          (await wordsOf(page, "play-as")) ?? said,
        ),
        "nothing says how far it is",
      );
      await press(page, "cancel-waiting");
      expect(!(await isThere(page, "on-its-way")), "Cancel doesn't end it");
      await make(page, "There's no Minecraft: Java Edition on this PC");
      await press(page, "play-as");
      await page.waitForTimeout(500);
      const none = await app(page).locator('[role="dialog"]').last().innerText();
      expect(
        /found no launcher on this PC/.test(none) && /Mine isn't listed/.test(none),
        "without the game nothing is said",
      );
    },
  },
  start: {
    says: "it starts the same everywhere: on its spot, selling, nobody plays, somebody behind it",
    async does(page, option, edition) {
      const isSo = async (when) => {
        await untilDrawn(page, option);
        expect(
          /Selling|Farming/.test(await wordsOf(page, "job-line")),
          `${when}: it isn't selling`,
        );
        expect(!(await isThere(page, "spot-is-off")), `${when}: it isn't on its spot`);
        expect(
          (await named(page, "room-view").first().getAttribute("aria-selected")) === "true",
          `${when}: another room is open`,
        );
        expect(await isThere(page, "play-as"), `${when}: somebody plays`);
      };
      await isSo("at first");
      if (option === "a") {
        // Behind it: half a turn away.
        // On Bedrock nobody has a name: there it's "Player".
        const near = edition === "bedrock" ? "Player" : NEAR;
        expect(!(await isNear(page, near)), "its eyes see what's behind it");
        await named(page, "view-grip").first().focus();
        for (let i = 0; i < 40 && !(await isNear(page, near)); i += 1) {
          await page.keyboard.press("ArrowRight");
          await page.waitForTimeout(80);
        }
      }
      const who = await seenIn(page);
      expect(
        Object.values(who)
          .flat()
          .some((name) => name === "Fieldmouse" || name === "Player"),
        `nobody is near: ${JSON.stringify(who)}`,
      );
      await joined(page);
      await game(page, "Go to the lobby");
      await press(page, "give-back");
      await bar(page, "Start over");
      await page.waitForTimeout(800);
      await isSo("after “Start over”");
    },
  },
};

const words = process.argv.slice(2);
const other = words.find((one) => one.startsWith("--file="));
const file = other === undefined ? FILE : resolve(other.slice("--file=".length));
const given = words.filter((one) => !one.startsWith("--"));
Object.assign(CHECKS, SAID);
const OPTIONS = ["a", "b", "c"];
// The switch that made BerryBot a Bedrock bot is gone (2027-01-01): a Bedrock bot is D8's, on a made-up server.
const EDITIONS = ["java"];
const all = [...OPTIONS, ...EDITIONS, ...Object.keys(CHECKS)];
const wrong = given.filter((one) => !all.includes(one));
if (wrong.length > 0) {
  throw new Error(`there's no ${wrong.join(", ")}: there are ${all.join(", ")}`);
}
const only = (of) =>
  of.some((one) => given.includes(one)) ? of.filter((one) => given.includes(one)) : of;

const browser = await chromium.launch({ channel: "msedge" });
const pen = await browser.newPage();
const failed = [];
let done = 0;
for (const name of only(Object.keys(CHECKS))) {
  for (const edition of only(EDITIONS)) {
    for (const option of only(OPTIONS)) {
      const { says, does, choices = {}, isBuilt = true } = CHECKS[name];
      const called = `${name}, ${option.toUpperCase()} on ${edition}: ${says}`;
      const page = await browser.newPage({ viewport: { width: 1500, height: 1050 } });
      await watchDrawing(page);
      const broke = [];
      page.on("pageerror", (error) => broke.push(error.message));
      page.on("console", (line) => {
        if (line.type() === "error") {
          broke.push(line.text());
        }
      });
      const open = (at, more) => {
        // In the first version a Bedrock bot has neither the view nor playing: the checks look at both as built.
        const bedrock = isBuilt ? "edition:bedrock,offers:built" : "edition:bedrock";
        const view = [edition === "bedrock" ? bedrock : "", choices.view, more.view];
        return load(at, file, {
          topic: "d7",
          o: option,
          w: 800,
          ...choices,
          ...more,
          view: view.filter((one) => one).join(),
        });
      };
      const from = Date.now();
      const took = () => `(${Math.round((Date.now() - from) / 1_000)} s)`;
      try {
        await open(page, {});
        await does(page, option, edition, pen, open);
        expect(broke.length === 0, broke.join(", "));
        done += 1;
        console.log(`ok     ${called} ${took()}`);
      } catch (error) {
        failed.push(called);
        console.log(`FAILED ${called} ${took()}\n       ${String(error.message).split("\n")[0]}`);
      } finally {
        await page.close();
      }
    }
  }
}
await browser.close();
console.log(
  failed.length === 0 ? `${done} done. Nothing failed.` : `${done} done, ${failed.length} failed.`,
);
process.exitCode = failed.length === 0 ? 0 : 1;
