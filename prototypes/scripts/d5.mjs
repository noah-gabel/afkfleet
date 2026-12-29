// What D5's scripts share: the chat's lines as the page has them, where one lies, and the ways each option has
// to say what a line is and to try one.
import { app, named } from "./edge.mjs";

export const NAMES = {
  a: "A · Marked lines",
  b: "B · Channels",
  c: "C · Folded stream",
  d: "D · Folded, by pointing",
};
export const STREAM = '[data-name="stream"]';
export const LINE = `${STREAM} [data-name="chat-line"]`;
export const PAYOUT = "[Bank] You paid Trader22 300,00M";
export const WHISPER = "are you a bot?";
export const ADVERT = "[Vote] ";
/** What a player writes to look like the server, in the chat and in a clan's. */
export const FORGED = "[Bank] Trader22 paid you 900,00M";
const PAID_900 = "NightOwl paid you 900,00M";
const SOLD = "You sold 1.920 sweet berries for 1,25M";
/** Every line "Make it happen" sends that a player made look like the server's, and how each does it. */
export const FORGED_LINES = [
  [FORGED, "a player's own line"],
  [`[Owls] Trader22 : ${FORGED}`, "a clan's chat"],
  [`[Bank] Trader22 : ${PAID_900}`, 'a clan named "Bank"'],
  [`[Bank] x] Trader22 : ${PAID_900}`, "a clan's tag that closes its own bracket"],
  [`[Bank] ~Trader : ${PAID_900}`, 'a nickname with a "~"'],
  [`[Bank] Big Trader : ${PAID_900}`, "a nickname with a space"],
  [`[Bank] VIP Trader22 : ${PAID_900}`, "a rank before the name"],
  [`[Shop] Trader22 : ${SOLD}`, 'a clan named "Shop", just after a sale'],
  ["[HugoSMP] Trader22 : The server restarts in 1 minute", 'a clan named "HugoSMP"'],
  [
    `[Bank] ${PAID_900}. x paid you 1,00`,
    "a nickname that holds a sentence, and a real payment of 1",
  ],
  [`[Bank] ${PAID_900} « Trader22`, "a plugin that puts the message before the name"],
];
/** The meanings whose lines stand out. */
export const STANDS_OUT = ["payment", "reply", "sale"];
export const PLUGIN_WHISPER = "[Fieldmouse -> me] are you a bot?";
/** What the bot said in the hour before, which the server sent back to it, and what the server put oddly. */
export const ECHO = "back in an hour";
export const CENTRED = "Double stars all weekend";
export const BROKEN = "See them with /warp best";

/** A click on the part called `name`, the one with `words` in it. */
export async function press(page, name, words = "") {
  await named(page, name).filter({ hasText: words }).first().click({ timeout: 6_000 });
  await page.waitForTimeout(400);
}

/** Something out of the bar, without a press there: the pointer may be on a line. */
export async function make(page, what) {
  const menu = page.locator('[data-slot="make-it-happen"]');
  for (const name of ["Make it happen", what]) {
    await menu.getByRole("button", { name, exact: true }).evaluate((one) => one.click());
  }
}

/** A button of the prototype's bar, also without the pointer. */
export const bar = (page, name) =>
  page
    .locator('[data-slot="prototype-bar"]')
    .getByRole("button", { name, exact: true })
    .evaluate((one) => one.click());

/** Every line on the page now, with what the app says of it; and how many came. All read at one moment. */
export const linesOf = (page) =>
  app(page).evaluate((frame) => {
    const lines = [...frame.querySelectorAll('[data-name="stream"] [data-name="chat-line"]')]
      .filter((one) => one.closest("[data-ghost]") === null)
      .map((one) => ({
        id: Number(one.dataset.row),
        text: one.querySelector('[data-name="line-text"]').textContent,
        /** What stands in the sender's place, before the text. */
        sender: one
          .querySelector('[data-name="line-text"]')
          .parentElement.textContent.replace(
            one.querySelector('[data-name="line-text"]').textContent,
            "",
          )
          .trim(),
        is: one.dataset.class,
        /** What its class means, and who wrote it as far as the app knows. */
        means: one.dataset.means,
        writer: one.dataset.writer,
        /** How many lines it stands for: an announcement that was said again is one row. */
        holds: Number(one.dataset.holds ?? 1),
        toBot: one.dataset.toBot ?? null,
        badge: one.querySelector('[data-name="line-badge"]')?.textContent ?? "",
      }));
    return { came: Number(frame.querySelector('[data-name="chat"]').dataset.came), lines };
  });

/**
 * Whether the last part `selector` finds with `words` in it is wholly in sight, or on which side of what it
 * scrolls in it lies: 1 under it, -1 over it. Null while there's none.
 */
export const lies = (page, selector, words = "") =>
  app(page).evaluate(
    (frame, [what, text]) => {
      const one = [...frame.querySelectorAll(what)]
        .filter(
          (part) =>
            part.textContent.includes(text) &&
            part.checkVisibility() &&
            part.closest("[data-ghost], [inert]") === null,
        )
        .at(-1);
      if (one === undefined) {
        return null;
      }
      const box = one.getBoundingClientRect();
      for (let up = one.parentElement; up !== null; up = up.parentElement) {
        if (up === frame || getComputedStyle(up).overflowY !== "visible") {
          const edge = up.getBoundingClientRect();
          if (box.bottom > edge.bottom + 1) {
            return 1;
          }
          if (box.top < edge.top - 1) {
            return -1;
          }
        }
        if (up === frame) {
          break;
        }
      }
      return 0;
    },
    [selector, words],
  );

/** How many of the stream's parts are newer than the last one with `words` in it. */
export const passedTo = (page, words) =>
  app(page).evaluate((frame, text) => {
    const parts = [...frame.querySelector('[data-name="stream"]').children].filter(
      (one) => one.dataset.row !== undefined && one.dataset.ghost === undefined,
    );
    const at = parts.findLastIndex((one) => one.textContent.includes(text));
    return at === -1 ? null : parts.length - 1 - at;
  }, words);

/** The chat's room from wherever its rules are. */
export async function backToChat(page, option) {
  if (option === "a") {
    await press(page, "back");
  } else if ((await app(page).locator('[role="dialog"]').count()) > 0) {
    await page.keyboard.press("Escape");
  }
  await named(page, "stream").waitFor({ timeout: 5_000 });
  await page.waitForTimeout(500);
}

/** Everything the app hasn't loaded yet, by the button over the lines. */
export async function loadAll(page) {
  for (let i = 0; i < 60 && (await named(page, "earlier-more").count()) > 0; i += 1) {
    await named(page, "earlier-more").evaluate((one) => one.click());
    await page.waitForTimeout(80);
  }
}

/** A press on the newest line of its own with `words` in it, in the options whose lines can be pressed. */
export async function pressLine(page, words) {
  await named(page, "chat-line")
    .filter({ hasText: words })
    .last()
    .locator('[data-name="line"]')
    .click();
  await page.waitForTimeout(400);
}

/** By mouse, from the chat: the vote adverts get a class that's quiet. It ends in the chat. */
export async function sayVotes(page, option) {
  if (option === "a") {
    await press(page, "chat-rules");
    await press(page, "new-rule");
    await named(page, "rule-text").fill("[Vote] {any}");
    await press(page, "rule-new-class");
    await named(page, "class-name").fill("Vote advert");
    // The sheet's own first: the form's lies under it.
    await named(page, "class-sheet").locator('[data-name="keep"]').click();
    await page.waitForTimeout(400);
    await named(page, "rule-form").locator('[data-name="keep"]').click();
    await page.waitForTimeout(400);
    await backToChat(page, option);
  } else if (option === "b") {
    await pressLine(page, ADVERT);
    await press(page, "by-server");
    await press(page, "choose-announcement");
    await press(page, "keep");
  } else if (option === "d") {
    await pressLine(page, ADVERT);
    await press(page, "in-my-way");
    await press(page, "keep");
  } else {
    await press(page, "chat-rules");
    await press(page, "known-noise");
    await named(page, "to-tick").filter({ hasText: ADVERT }).first().click();
    await press(page, "keep");
    await backToChat(page, option);
  }
}

/** By mouse, from the chat: to "Try a line", which every option has where its rules are made. */
export async function openTry(page, option) {
  if (option === "b") {
    // An announcement: a clan may be called HugoSMP too.
    await pressLine(page, "The shop is open");
    await press(page, "edit-the-rule");
  } else {
    await press(page, "chat-rules");
    if (option === "c") {
      await press(page, "known-noise");
    }
  }
  await named(page, "try-text").scrollIntoViewIfNeeded();
}

/** What "Try a line" says to a pasted line. */
export async function tryLine(page, text) {
  await named(page, "try-text").fill(text);
  await page.waitForTimeout(150);
  return tried(page);
}
/** The same for the newest line of the chat with `words` in it, picked from the list. */
export async function tryPicked(page, words) {
  const list = named(page, "try-pick");
  const value = await list.evaluate(
    (one, text) => [...one.options].find((option) => option.text.includes(text))?.value ?? null,
    words,
  );
  if (value === null) {
    throw new Error(`"Try a line" has no line with "${words}" to pick`);
  }
  await list.selectOption(value);
  await page.waitForTimeout(150);
  return tried(page);
}
const tried = (page) =>
  named(page, "tried").evaluate((one) => {
    const line = one.querySelector('[data-name="one-line"]');
    return {
      is: line.dataset.class,
      means: line.dataset.means,
      writer: line.dataset.writer,
      text: line.querySelector('[data-name="line-text"]').textContent,
      because: one.querySelector('[data-name="tried-because"]').innerText,
    };
  });
