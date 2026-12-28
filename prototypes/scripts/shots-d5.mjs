// Screenshots of the D5 prototype (the chat and its classes) for people who can't run it, with the clicks that
// led to each picture listed in index.md beside them: each option as it opens and through the task everybody
// tries, what each has to say what a line is, "Try a line" with what a player could write, a player who writes
// like the server, a server that changes its prefix, a very busy one, a Bedrock bot, what a Member sees and
// suggests, and the switches of the tuning panel.
//
// Run `pnpm single` first, then from this folder: `node scripts/shots-d5.mjs`. Words picture only the ways
// whose title has one of them (`node scripts/shots-d5.mjs "in b" bedrock`), and leave the other pictures. Where
// the user's own file is there too (`pnpm mine`), the task is walked in it as well; those pictures are named
// `…-mine-…` and are the user's alone. All of it takes about six minutes.
// Output: target/shots/d5/ (git ignores target/).
import { existsSync } from "node:fs";
import { ADVERT, FORGED, PAYOUT, STREAM, sayVotes, tryLine, tryPicked, WHISPER } from "./d5.mjs";
import { MINE, named } from "./edge.mjs";
import { bar, does, make, picture, press, show, startWalks } from "./walks.mjs";

const LIGHT = { theme: "light" };
/** The small window in the dark, and the large one in the light. */
const TWICE = [
  ["", {}],
  [", large, light", { width: 1100, ...LIGHT }],
];
const NAMES = { a: "A", b: "B", c: "C" };

const pause = (ms) => does(`${ms / 1000} s later`, (page) => page.waitForTimeout(ms));
/** The last line that says `words`, in the middle of the chat. */
const toLine = (words, what) =>
  does(`scrolled to ${what}`, (_, win) =>
    win
      .locator(`${STREAM} [data-name="chat-line"]`)
      .filter({ hasText: words })
      .last()
      .evaluate((one) => one.scrollIntoView({ block: "center" })),
  );
const onLine = (words, what) =>
  does(what, (_, win) =>
    win
      .locator(`${STREAM} [data-name="chat-line"]`)
      .filter({ hasText: words })
      .last()
      .locator('[data-name="line"]')
      .click(),
  );
const votes = (o) => does("the vote adverts get their class", (page) => sayVotes(page, o));
const tries = (text) => does(`tried: ${text}`, (page) => tryLine(page, text));
const picks = (words) => does(`picked: ${words}`, (page) => tryPicked(page, words));
const fill = (part, text) => does(`${text} typed`, (page) => named(page, part).first().fill(text));
const tick = (nth) =>
  does("a vote advert ticked", (page) =>
    named(page, "to-tick").filter({ hasText: ADVERT }).nth(nth).click(),
  );

const TASK = {
  a: [
    picture("it-opens"),
    toLine(PAYOUT, "the payout"),
    picture("the-payout"),
    toLine(WHISPER, "the whisper"),
    picture("said-to-the-bot"),
    press("chat-rules"),
    picture("the-rules"),
    press("new-rule"),
    fill("rule-text", "[Vote] {any}"),
    picture("a-new-rule"),
    press("rule-new-class"),
    fill("class-name", "Vote advert"),
    picture("its-class"),
    press("keep"),
    picture("the-rule-with-its-class"),
    press("keep"),
    show("rules-others"),
    picture("the-rule-is-kept"),
    show("classes"),
    picture("the-classes"),
    show("try-panel"),
    picture("try-a-line-is-under-them"),
    press("back"),
    pause(600),
    picture("the-chat-after"),
  ],
  b: [
    picture("it-opens"),
    press("chip-money"),
    picture("money"),
    does("Show around it, on the payout", (_, win) =>
      win
        .locator(`${STREAM} [data-name="chat-line"]`)
        .filter({ hasText: PAYOUT })
        .last()
        .locator('[data-name="show-around"]')
        .click(),
    ),
    pause(400),
    picture("around-the-payout"),
    press("chip-bot"),
    picture("to-the-bot"),
    press("chip-all"),
    toLine(ADVERT, "a vote advert"),
    onLine(ADVERT, "a press on it"),
    picture("lines-like-this-are"),
    press("choose-announcement"),
    picture("a-class-is-picked"),
    press("choose-new"),
    show("class-form"),
    picture("or-a-new-class"),
    press("choose-announcement"),
    press("edit-the-rule"),
    show("exact-rule"),
    picture("the-rule-itself"),
    press("keep"),
    pause(600),
    picture("the-chat-after"),
    press("chip-quiet"),
    picture("quiet"),
  ],
  c: [
    picture("it-opens"),
    toLine(PAYOUT, "the payout"),
    picture("the-payout"),
    toLine(WHISPER, "the whisper"),
    picture("said-to-the-bot"),
    press("chat-rules"),
    picture("the-classes"),
    press("known-noise"),
    picture("noise"),
    tick(0),
    tick(1),
    picture("two-adverts-ticked"),
    press("keep"),
    picture("they-are-caught"),
    does("closed", (page) => page.keyboard.press("Escape")),
    pause(600),
    picture("the-chat-after"),
    press("fold-announcement"),
    picture("announcements-opened"),
    press("never-fold"),
    pause(500),
    picture("never-folded-for-me"),
  ],
};
/** To "Try a line", in each option. */
const TO_TRY = {
  a: [press("chat-rules"), show("try-panel")],
  b: [onLine("[HugoSMP]", "a press on an announcement"), press("edit-the-rule"), show("try-text")],
  c: [press("chat-rules"), press("known-money"), show("try-text")],
};

const WAYS = Object.entries(NAMES).flatMap(([o, name]) => [
  ...TWICE.map(([size, more]) => [`The task in ${name}${size}`, { o, ...more }, TASK[o]]),
  ...TWICE.map(([size, more]) => [
    `A player writes like the server in ${name}${size}`,
    { o, ...more },
    [
      make("A player writes a line that looks like the server's"),
      pause(3000),
      toLine(FORGED, "the forged lines"),
      picture("shown-as-a-players"),
      ...TO_TRY[o],
      picks(FORGED),
      show("tried"),
      picture("a-player-could-write-this-line"),
      tries("[Bank] Trader22 paid you 5,00M"),
      show("tried"),
      picture("the-servers-own"),
    ],
  ]),
  [
    `The server changes its prefix in ${name}`,
    { o },
    [
      votes(o),
      make("The server changes its prefix"),
      make("Forty adverts in a minute"),
      pause(9000),
      picture("plain-server-again"),
    ],
  ],
  ...TWICE.map(([size, more]) => [
    `A Bedrock bot in ${name}${size}`,
    { o, chat: "edition:bedrock", ...more },
    [
      picture("it-opens"),
      toLine(WHISPER, "the whisper"),
      picture("a-whisper-as-text"),
      make("A player writes a line that looks like the server's"),
      pause(3000),
      toLine(FORGED, "the forged lines"),
      picture("only-the-form-tells"),
    ],
  ]),
  [
    `Very busy in ${name}`,
    { o, chat: "busy:very" },
    [picture("it-opens"), make("Forty adverts in a minute"), pause(8000), picture("forty-adverts")],
  ],
  [
    `Somebody is on the chat in ${name}`,
    { o },
    [
      does("the pointer on the chat", async (page, win) => {
        const box = await win.locator(STREAM).boundingBox();
        await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
      }),
      make("Forty adverts in a minute"),
      // The bar was pressed: back onto the chat.
      does("the pointer on the chat again", async (page, win) => {
        const box = await win.locator(STREAM).boundingBox();
        await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
      }),
      pause(7000),
      picture("what-came-is-counted"),
    ],
  ],
  [
    `Updates paused in ${name}`,
    { o },
    [press("switch"), make("Forty adverts in a minute"), pause(6000), picture("paused")],
  ],
  [
    `Another room is open in ${name}`,
    { o },
    [
      press("room-job"),
      make("A player whispers to the bot"),
      pause(1500),
      picture("the-chats-name-says-so"),
    ],
  ],
  [
    `A Member in ${name}`,
    { o, who: "user" },
    o === "b"
      ? [onLine("[HugoSMP]", "a press on an announcement"), picture("only-what-it-is")]
      : [
          press("chat-rules"),
          ...(o === "c" ? [press("known-noise")] : []),
          picture("the-rules-to-read"),
        ],
  ],
]);

const { walk, done } = await startWalks("d5", "The D5 prototype, in pictures");

for (const [title, choices, steps] of WAYS) {
  await walk(title, choices, steps);
}
for (const [size, more] of TWICE) {
  await walk(`A suggestion in B${size}`, { o: "b", who: "user", chat: "who:everyone", ...more }, [
    toLine(ADVERT, "a vote advert"),
    onLine(ADVERT, "a press on it"),
    press("choose-announcement"),
    picture("a-member-suggests"),
    press("keep"),
    pause(400),
    picture("it-waits"),
    does("Your right: Owner (in the bar)", (page) =>
      page
        .locator('[data-slot="prototype-bar"]')
        .getByRole("button", { name: "Owner", exact: true })
        .click(),
    ),
    pause(700),
    picture("an-admin-sees-it"),
    press("take-suggestion"),
    pause(500),
    picture("taken"),
  ]);
}
await walk("Rules with a mistake in A", { o: "a" }, [
  press("chat-rules"),
  press("new-rule"),
  fill("rule-text", "{any} paid you {any}"),
  picture("not-from-the-start"),
  fill("rule-text", "[Shop] {sender} sold"),
  picture("a-name-in-the-servers-line"),
]);
await walk("The HugoSMP preset in A", { o: "a" }, [
  does("Servers", (_, win) =>
    win
      .getByRole("button", { name: /^Servers/ })
      .first()
      .click(),
  ),
  press("open-preset", "HugoSMP"),
  picture("the-way-to-its-chat-rules"),
]);
await walk("Fewer colours and no highlight in A", { o: "a", chat: "palette:4,highlight:off" }, [
  toLine(PAYOUT, "the payout"),
  picture("the-payout"),
  press("chat-rules"),
  show("classes"),
  picture("the-classes"),
  press("new-class"),
  picture("the-style-picker"),
]);
await walk("Eight colours in A", { o: "a", chat: "palette:8", width: 1100, ...LIGHT }, [
  press("chat-rules"),
  press("new-class"),
  picture("the-style-picker"),
]);
await walk("Nothing folds in C", { o: "c", chat: "announcements:open,noise:open,sales:open" }, [
  picture("every-line-whole"),
]);
await walk("Ticked lines of two kinds in C", { o: "c" }, [
  make("The server changes its prefix"),
  make("Forty adverts in a minute"),
  pause(5000),
  press("chat-rules"),
  press("known-noise"),
  tick(0),
  does("one of the others ticked", (page) =>
    named(page, "to-tick").filter({ hasText: "[Voting]" }).first().click(),
  ),
  picture("they-begin-differently"),
]);
await walk("The tuning panel", { o: "a" }, [bar("Tuning"), picture("the-app-beside-it")]);
if (existsSync(MINE)) {
  for (const [o, name] of Object.entries(NAMES)) {
    await walk(`The task in ${name}`, { o, mine: true }, TASK[o]);
  }
} else {
  console.log("The user's own file isn't there (pnpm mine): no pictures of it.");
}
await done();
