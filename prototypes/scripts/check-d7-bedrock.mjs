// The part of D7's checks about what a Bedrock bot hasn't got in the first version (T-9): no live view, and no way
// to play as it, by mouse or by keys, whatever the panel makes happen and whatever right somebody has. The other
// checks look at a Bedrock bot with the tuning panel's "As built", where it has both.
import { allWords } from "./check-d7-said.mjs";
import {
  bar,
  drawnOf,
  expect,
  isThere,
  joined,
  make,
  press,
  untilDrawn,
  WAYS,
  wordsOf,
} from "./d7.mjs";
import { app, named, walkTo } from "./edge.mjs";

const VIEW_SAYS = "A Bedrock bot has no live view in this version.";
const PLAY_SAYS = "A Bedrock bot can't be played as in this version.";

/** What only a picture, a game or what came of one has. */
const OF_THESE = [
  "view-picture",
  "view-map",
  "view-grip",
  "view-about",
  "fill-window",
  "filled-view",
  "its-eyes",
  "view-back",
  "zoom-in",
  "who-is-near",
  "how-drawn",
  "still-watching",
  "view-again",
  "play-as",
  "play-with-java",
  "play-needs-manage",
  "java-too",
  "on-its-way",
  "follows",
  "playing",
  "play-screen",
  "give-back",
  "take-back",
  "game-over",
  "play-again",
  "move-berries",
  "closing",
];
const WORDS =
  /Java Edition|play as this bot|(plays?|played|playing) as|(take|give) it back|take it over|move berries there|your minecraft/i;

/** What "Make it happen" has of the view and of playing. */
const MADE = [
  "Fieldmouse goes away",
  "Fieldmouse comes back",
  "A player comes near",
  "An invisible player stands beside it",
  "A mob walks into the farm",
  "A mob is named “This PC can't draw the view”",
  "Somebody's name has 200 characters",
  "100 armour stands with names stand around it",
  "Those with the odd names go",
  "The view falls behind",
  "The view falls silent",
  "The graphics are lost",
  "The graphics are lost, and stay so",
  "Nobody touched the view for a while",
  "All of the machine's views are in use",
  "Your live view is opened on another PC",
  "Its machine is too old for the view",
  "Its machine was updated for the view",
  "This PC can't draw the view",
  "This PC draws slowly",
  "This PC draws it well again",
  "The window was in the background for a minute",
  "The next game arrives in the middle of a sale",
  "The next game arrives in the middle of a payout",
  "sam is faster (while your game is on its way)",
  "sam plays as this bot",
  "sam gives it back",
  "sam ends your game (while you play)",
  "You close afkfleet (while you play)",
  "You update afkfleet (while you play)",
  "Your Minecraft is another version than the bots'",
  "There's no Minecraft: Java Edition on this PC",
  "Minecraft: Java Edition is on this PC again",
];

/** The entries of "Make it happen", each with whether it can be pressed; the list is closed again. */
async function madeHappen(page) {
  await bar(page, "Make it happen");
  const all = await page
    .locator('[data-slot="make-it-happen"] li button')
    .evaluateAll((list) =>
      list.map((one) => ({ label: one.firstChild.textContent, isOn: !one.disabled })),
    );
  await bar(page, "Make it happen");
  return all;
}

/** Sets `choices` in the running page, as the tuning panel does: nothing starts over. */
async function set(page, choices) {
  await page.evaluate((all) => {
    const now = new URLSearchParams(window.location.hash.slice(1));
    for (const [name, value] of Object.entries(all)) {
      now.set(name, value);
    }
    window.location.hash = now.toString();
  }, choices);
  await page.waitForTimeout(900);
  const unread = await page.locator("html").getAttribute("data-unread");
  expect(unread === "", `the prototype doesn't know ${unread}`);
}

/** Nothing of a picture or a game is anywhere in the app, and no word speaks of one. */
async function hasNeither(page, when) {
  const there = await app(page).evaluate(
    (frame, names) => names.filter((name) => frame.querySelector(`[data-name="${name}"]`) !== null),
    OF_THESE,
  );
  expect(there.length === 0, `${when}: there's “${there.join("”, “")}”`);
  expect((await drawnOf(page)).there === 0, `${when}: there's a picture`);
  // The sentence itself has "played as" in it.
  const words = (await allWords(page)).replace(
    /A Bedrock bot can't be played as in this version ?[.,]/g,
    "",
  );
  const at = words.search(WORDS);
  expect(at < 0, `${when}: it says “${words.slice(Math.max(0, at - 40), at + 50)}”`);
}

/** The page's head says that nobody can play as it, once. */
async function headSays(page, when) {
  const says = await wordsOf(page, "play-not-yet");
  expect(says === PLAY_SAYS, `${when}: where the button stood it says “${says}”`);
  expect((await named(page, "play-not-yet").count()) === 1, `${when}: it's said more than once`);
}

/** The room has one sentence, and nothing to press or to go to by the keys. */
async function roomSays(page, when) {
  const room = named(page, "live-view").first();
  const says = await wordsOf(page, "live-view");
  expect(says === VIEW_SAYS, `${when}: the room says “${says}”`);
  const stops = await room.evaluate(
    (one) => one.querySelectorAll("button, a, input, canvas, [tabindex], [role='button']").length,
  );
  expect(stops === 0, `${when}: there's something to press in the room`);
}

/** A click, a double click, the wheel and a hand that drags, on the middle of the room and where a button stood. */
async function byMouse(page) {
  const frame = await app(page).boundingBox();
  const said = await named(page, "play-not-yet").first().boundingBox();
  const room = await named(page, "live-view").first().boundingBox();
  const middle = ({ x, y, width, height }) => [x + width / 2, y + height / 2];
  const under = [frame.x + frame.width * 0.6, room.y + room.height + 60];
  for (const [x, y] of [middle(said), middle(room), under]) {
    await page.mouse.click(x, y);
    await page.mouse.dblclick(x, y);
    await page.mouse.wheel(0, 200);
    await page.mouse.move(x, y);
    await page.mouse.down();
    await page.mouse.move(x + 60, y + 10, { steps: 4 });
    await page.mouse.up();
    await page.mouse.wheel(0, -200);
  }
  await page.waitForTimeout(700);
}

/** Every stop of the Tab key in the app; and in the room, the keys the picture and its window have. */
async function byKeys(page) {
  await named(page, "room-view").first().focus();
  for (const key of ["Enter", "Space", "ArrowUp", "ArrowDown", "Home", "+", "-", "f", "p"]) {
    await page.keyboard.press(key);
  }
  await page.waitForTimeout(500);
  await hasNeither(page, "after the picture's keys");
  // Some of them go from room to room.
  await press(page, "room-view");
  const stops = await app(page).evaluate((frame) => {
    const all = frame.querySelectorAll("button, a[href], input, select, textarea, [tabindex]");
    all[0].focus();
    return all.length;
  });
  const seen = [];
  for (let i = 0; i < stops + 5; i += 1) {
    const on = await app(page).evaluate((frame) => {
      const one = document.activeElement;
      return one === null || !frame.contains(one)
        ? null
        : {
            name: one.dataset.name ?? "",
            label: (one.getAttribute("aria-label") ?? one.textContent ?? "").trim(),
            isInRoom: one.closest('[data-name="live-view"]') !== null,
          };
    });
    if (on === null) {
      break;
    }
    seen.push(on);
    await page.keyboard.press("Tab");
  }
  // The rooms, Stop, Restart and the app's own places are there: the way through really went through the page.
  for (const name of ["power-button", "room-view"]) {
    expect(
      seen.some((one) => one.name === name),
      `the Tab key never comes to “${name}”, but to ${seen.map((one) => one.name || one.label).join(", ")}`,
    );
  }
  const wrong = seen.filter(
    ({ name, label, isInRoom }) => isInRoom || OF_THESE.includes(name) || /\bplay\b/i.test(label),
  );
  expect(
    wrong.length === 0,
    `the Tab key comes to ${wrong.map(({ name, label }) => `“${name || label}”`).join(", ")}`,
  );
}

export const BEDROCK = {
  "not-yet": {
    says: "in this version a Bedrock bot offers no picture and no way to play, and a Java bot both",
    // The proposal itself, and not what the other checks look at.
    isBuilt: false,
    async does(page, option, edition, _pen, open) {
      if (edition === "java") {
        for (const view of ["", "offers:built"]) {
          await open(page, { view });
          await untilDrawn(page, option);
          for (const name of ["play-as", "view-about", "who-is-near"]) {
            expect(await isThere(page, name), `with “${view}” a Java bot has no “${name}”`);
          }
          expect(!/in this version/.test(await allWords(page)), `with “${view}” it's told of one`);
          const made = (await madeHappen(page)).map(({ label }) => label);
          const gone = MADE.filter((label) => !made.includes(label));
          expect(gone.length === 0, `with “${view}” a Java bot is without “${gone.join("”, “")}”`);
        }
        return;
      }
      for (const way of Object.keys(WAYS)) {
        await open(page, { playing: way });
        // As long as the first picture ever took.
        await page.waitForTimeout(2_500);
        const drawn = await drawnOf(page);
        await roomSays(page, way);
        await headSays(page, way);
        await hasNeither(page, way);
        expect(drawn.calls + drawn.deep + drawn.pictures === 0, `${way}: something was drawn`);
        await byMouse(page);
        await roomSays(page, `${way}, after the mouse`);
        await hasNeither(page, `${way}, after the mouse`);
        await byKeys(page);
        await roomSays(page, `${way}, after the keys`);
        await hasNeither(page, `${way}, after the keys`);
        expect((await drawnOf(page)).pictures === 0, `${way}: something was drawn since`);

        const made = await madeHappen(page);
        expect(made.length > 20, `${way}: “Make it happen” has only ${made.length} entries`);
        const offered = made.filter(({ label }) => MADE.includes(label));
        expect(
          offered.length === 0,
          `${way}: “Make it happen” offers “${offered.map(({ label }) => label).join("”, “")}”`,
        );
        const inGame = await page
          .locator('[data-slot="pretended-game"] button:enabled')
          .allTextContents();
        expect(inGame.length === 0, `${way}: the pretended game can “${inGame.join("”, “")}”`);

        for (const room of ["job", "chat", "inventory"]) {
          await press(page, `room-${room}`);
          await headSays(page, `${way}, ${room}`);
          await hasNeither(page, `${way}, ${room}`);
        }
        await press(page, "room-view");
        // Nobody who has less is sent for a right that wouldn't help.
        await bar(page, "Control");
        await page.waitForTimeout(600);
        await roomSays(page, `${way}, with Control`);
        await headSays(page, `${way}, with Control`);
        await hasNeither(page, `${way}, with Control`);
        await bar(page, "View");
        await page.waitForTimeout(600);
        await roomSays(page, `${way}, with View`);
        await hasNeither(page, `${way}, with View`);
        await bar(page, "Manage (a friend)");
        await page.waitForTimeout(600);
        await roomSays(page, `${way}, a friend's`);
        await headSays(page, `${way}, a friend's`);
        await hasNeither(page, `${way}, a friend's`);
      }

      // What happens to it by itself offers no game as a way out, and tells of none.
      await open(page, { room: "job" });
      await make(page, "Move it off its spot");
      await page.waitForTimeout(700);
      const off = await wordsOf(page, "off-its-spot");
      expect(
        off?.startsWith(
          "BerryBot isn't on its spot, so its job waits. A Bedrock bot can't be played as in this version, so nobody can walk it back.",
        ) === true,
        `off its spot it says “${off}”`,
      );
      await hasNeither(page, "off its spot");
      // Where a job's spot is chosen it says what helps a bot that has left it.
      await walkTo(page, [/^Change job/, /^Click-farm/]);
      const field = (await wordsOf(page, "spot")) ?? "";
      expect(
        field.endsWith(
          "The bot doesn't walk back by itself. A Bedrock bot can't be played as in this version.",
        ),
        `where its spot is chosen it says “${field}”`,
      );
      await hasNeither(page, "where its spot is chosen");
      await page.keyboard.press("Escape");
      await page.waitForTimeout(500);
      await make(page, "HugoSMP kicks BerryBot: somebody joined with its account");
      await page.waitForTimeout(700);
      expect(!/Online/.test(await wordsOf(page, "bot-header")), "it's still online after a kick");
      await headSays(page, "kicked");
      await hasNeither(page, "kicked");
      await press(page, "room-view");
      await roomSays(page, "kicked");

      // On the overview its card says it where the others have the button.
      await open(page, {});
      await press(page, "all-bots");
      const card = named(page, "bot-card").filter({ hasText: "BerryBot" });
      const row = card.locator('[data-name="card-play"]');
      const says = (await row.innerText()).replace(/\s+/g, " ").trim();
      expect(says === PLAY_SAYS, `its card says “${says}”`);
      expect((await row.locator("button").count()) === 0, "its card has something to press there");
      expect((await named(page, "play-as").count()) > 0, "no Java bot can be played as any more");

      // At 800 × 600 the panel can open the view over the whole window: there's nothing to open.
      await open(page, { view: "opens:filled" });
      await page.waitForTimeout(700);
      await roomSays(page, "where it would fill the window");
      await hasNeither(page, "where it would fill the window");

      // The panel makes a Bedrock bot of one that's played as, and of one whose game was just over.
      for (const way of Object.keys(WAYS)) {
        for (const then of ["while they play", "after their game", "while sam plays"]) {
          await open(page, { view: "edition:java", playing: way });
          await untilDrawn(page, option);
          if (then === "while sam plays") {
            await bar(page, "Make it happen");
            await bar(page, "sam plays as this bot");
          } else {
            await joined(page);
          }
          if (then === "after their game") {
            await press(page, "give-back");
          }
          await set(page, { view: "edition:bedrock" });
          await roomSays(page, `${way}, ${then}`);
          await headSays(page, `${way}, ${then}`);
          await hasNeither(page, `${way}, ${then}`);
          const has = await wordsOf(page, "bot-header");
          expect(/Online/.test(has), `${way}, ${then}: the bot is “${has}”`);
        }
      }
    },
  },
};
