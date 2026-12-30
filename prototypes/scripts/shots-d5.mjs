// Screenshots of the D5 prototype (the chat and its classes) for people who can't run it, with the clicks that
// led to each picture listed in index.md beside them: each option as it opens and through the task everybody
// tries, what each has to say what a line is, "Try a line" with what a player could write, players who write
// like the server, a rule that's refused, pages and "Look further back", a server that changes its prefix, a
// line that's typed while others come, a very busy server, a Bedrock bot, what a Member sees and suggests, and
// the switches of the tuning panel.
//
// Run `pnpm single` first, then from this folder: `node scripts/shots-d5.mjs`. Words picture only the ways
// whose title has one of them (`node scripts/shots-d5.mjs "in b" bedrock`), and leave the other pictures. Where
// the user's own file is there too (`pnpm mine`), the task is walked in it as well; those pictures are named
// `…-mine-…` and are the user's alone. All of it takes about twelve minutes.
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
const NAMES = { a: "A", b: "B", c: "C", d: "D" };

const pause = (ms) => does(`${ms / 1000} s later`, (page) => page.waitForTimeout(ms));
/** The last line that says `words`, in the middle of the chat: what isn't loaded yet comes by scrolling up. */
const toLine = (words, what) =>
  does(`scrolled to ${what}`, async (page, win) => {
    const line = win.locator(`${STREAM} [data-name="chat-line"]`).filter({ hasText: words }).last();
    for (let i = 0; i < 20 && (await line.count()) === 0; i += 1) {
      await win.locator(STREAM).evaluate((one) => one.scrollTo({ top: 0 }));
      await page.waitForTimeout(200);
    }
    await line.evaluate((one) => one.scrollIntoView({ block: "center" }));
  });
const onLine = (words, what) =>
  does(what, (_, win) =>
    win
      .locator(`${STREAM} [data-name="chat-line"]`)
      .filter({ hasText: words })
      .last()
      .locator('[data-name="line"]')
      .click(),
  );
const VOTE_LINE = [toLine(ADVERT, "a vote advert"), onLine(ADVERT, "a press on it")];
/** The last of the forged lines that begins like a payment's, and nobody is named for. */
const LAST = "« Trader22";
/** Up to the first line, by the wheel: the page before it is loaded. */
const toTop = does("scrolled up, past the first line", async (page, win) => {
  const box = await win.locator(STREAM).boundingBox();
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  for (let i = 0; i < 40; i += 1) {
    await page.mouse.wheel(0, -240);
    await page.waitForTimeout(80);
  }
});
/** The newest vote advert as the whole of a rule's pattern. */
const takes = does("a vote advert taken from the chat", async (page) => {
  const list = named(page, "rule-from-line");
  await list.selectOption(
    await list.evaluate(
      (one, text) => [...one.options].find(({ value }) => value.startsWith(text)).value,
      ADVERT,
    ),
  );
});
const chooses = (value, what) =>
  does(what, (page) => named(page, "rule-class").selectOption(value));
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
    takes,
    picture("a-new-rule"),
    press("rule-new-class"),
    fill("class-name", "Vote advert"),
    picture("its-class"),
    press("keep"),
    picture("the-rule-with-its-class"),
    press("keep"),
    show("rules-start"),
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
    press("chip-payments"),
    picture("payments"),
    press("further-look"),
    picture("looked-further-back"),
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
    ...VOTE_LINE,
    picture("a-player-or-the-server"),
    press("by-server"),
    picture("what-the-server-writes"),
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
    press("chip-away"),
    picture("put-away"),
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
    picture("an-advert-ticked"),
    press("keep"),
    picture("they-are-caught"),
    does("closed", (page) => page.keyboard.press("Escape")),
    pause(600),
    picture("the-chat-after"),
    press("fold-noise"),
    picture("noise-opened"),
    press("never-fold"),
    pause(500),
    picture("never-folded-for-me"),
    press("chat-rules"),
    show("only-for-you"),
    picture("only-for-you"),
  ],
  d: [
    picture("it-opens"),
    toLine(PAYOUT, "the payout"),
    picture("the-payout"),
    press("chip-bot"),
    picture("to-the-bot"),
    does("Show around it, on the whisper", (_, win) =>
      win.locator(`${STREAM} [data-name="show-around"]`).last().click(),
    ),
    pause(400),
    picture("around-the-whisper"),
    ...VOTE_LINE,
    picture("lines-like-this"),
    press("a-players"),
    picture("are-a-players"),
    press("in-my-way"),
    picture("are-in-my-way"),
    press("keep"),
    pause(300),
    picture("the-chat-after"),
    does("a press on the fold", (page) =>
      page.locator('[data-name="fold"] [aria-expanded]').last().click(),
    ),
    pause(300),
    picture("the-adverts-opened"),
    does("a press on one of them", (page) =>
      page.locator('[data-name="fold"] [data-name="line"]').first().click(),
    ),
    picture("what-this-line-is"),
    press("open-chat-rules"),
    picture("the-rules"),
    show("rules-whole"),
    picture("lines-that-stand-out"),
    show("only-for-you"),
    picture("only-for-you"),
  ],
};
/** To "Try a line", in each option. */
const TO_TRY = {
  a: [press("chat-rules"), show("try-panel")],
  b: [
    onLine("The shop is open", "a press on an announcement"),
    press("edit-the-rule"),
    show("try-text"),
  ],
  c: [press("chat-rules"), press("known-payment"), show("try-text")],
  d: [press("chat-rules"), show("try")],
};
/** Where "[Bank]" would be put away, beside the payment lines and the clans' form. */
const REFUSED = {
  a: [
    press("chat-rules"),
    press("new-rule"),
    fill("rule-text", "[Bank] {any}"),
    chooses("announcement", "Announcement chosen"),
  ],
  b: [
    toLine(LAST, "the last of them"),
    onLine(LAST, "a press on it"),
    press("by-server"),
    press("choose-announcement"),
  ],
  c: [
    press("chat-rules"),
    press("known-noise"),
    does("it's ticked", (page) => named(page, "to-tick").filter({ hasText: LAST }).first().click()),
  ],
  d: [toLine(LAST, "the last of them"), onLine(LAST, "a press on it"), press("in-my-way")],
};
/** Where a line begins like those of a rule that stopped fitting. */
const LIKE_BEFORE = {
  a: [press("chat-rules"), show("rules-start")],
  b: [onLine("[Voting]", "a press on one of the new ones"), press("by-server")],
  c: [press("chat-rules"), press("known-noise"), show("what-else")],
  d: [onLine("[Voting]", "a press on one of the new ones"), press("in-my-way")],
};

const WAYS = Object.entries(NAMES).flatMap(([o, name]) => [
  ...TWICE.map(([size, more]) => [`The task in ${name}${size}`, { o, ...more }, TASK[o]]),
  ...TWICE.map(([size, more]) => [
    `A player writes like the server in ${name}${size}`,
    { o, ...more },
    [
      make("A player writes a line that looks like the server's"),
      pause(7000),
      toLine(LAST, "the forged lines"),
      picture("none-stands-out"),
      ...TO_TRY[o],
      picks(FORGED),
      show("tried"),
      picture("whose-line-it-is"),
      tries("[Bank] Trader22 paid you 5,00M"),
      show("tried"),
      picture("a-payment-line"),
    ],
  ]),
  ...TWICE.map(([size, more]) => [
    `A refused rule in ${name}${size}`,
    { o, ...more },
    [
      make("A player writes a line that looks like the server's"),
      pause(7000),
      ...REFUSED[o],
      picture("it-says-why"),
    ],
  ]),
  ...TWICE.map(([size, more]) => [
    `Pages of 50 in ${name}${size}`,
    { o, ...more },
    [
      does("scrolled to the first line", (_, win) =>
        win.locator(STREAM).evaluate((one) => one.scrollTo({ top: 30 })),
      ),
      pause(300),
      picture("the-first-line-the-app-has"),
      toTop,
      pause(300),
      picture("more-was-loaded"),
      ...(o === "b" || o === "d"
        ? [
            press(o === "b" ? "chip-replies" : "chip-bot"),
            picture("under-the-chip"),
            press("further-look"),
            pause(300),
            picture("looked-further-back"),
          ]
        : []),
    ],
  ]),
  [
    `A line is typed while others come in ${name}`,
    { o },
    [
      does("the chat's field pressed", (page) => named(page, "chat-input").click()),
      make("Forty adverts in a minute"),
      does("a line typed, letter by letter", async (page) => {
        await named(page, "chat-input").focus();
        await page.keyboard.type("Selling sweet berries at spawn, 64 for 3.200", { delay: 90 });
      }),
      picture("the-line-is-whole"),
      does("sent", (page) => page.keyboard.press("Enter")),
      pause(1500),
      picture("sent-and-the-servers-echo"),
    ],
  ],
  [
    `The server changes its prefix in ${name}`,
    { o },
    [
      votes(o),
      make("The server changes its prefix"),
      make("Forty adverts in a minute"),
      pause(9000),
      picture("plain-again"),
      ...LIKE_BEFORE[o],
      picture("the-rule-stopped"),
    ],
  ],
  ...TWICE.map(([size, more]) => [
    `A Bedrock bot in ${name}${size}`,
    { o, chat: "edition:bedrock", ...more },
    [
      picture("it-opens"),
      toLine(WHISPER, "the whisper"),
      picture("a-whisper"),
      make("A player writes a line that looks like the server's"),
      pause(7000),
      toLine(LAST, "the forged lines"),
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
      ? [onLine("The shop is open", "a press on an announcement"), picture("only-what-it-is")]
      : [
          ...(o === "d" ? [picture("the-chat")] : []),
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
    ...VOTE_LINE,
    press("by-server"),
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
    press("look-at-suggestion"),
    picture("the-full-sheet"),
    press("take-suggestion"),
    pause(500),
    picture("taken"),
  ]);
}
await walk("Rules with a mistake in A", { o: "a" }, [
  toLine(PAYOUT, "the payout"),
  press("chat-rules"),
  press("new-rule"),
  fill("rule-text", "{any} paid you {any}"),
  picture("not-from-the-start"),
  fill("rule-text", "[Shop] {sender} sold"),
  picture("a-name-where-none-belongs"),
  does("Stand out", (page) =>
    named(page, "rule-form").getByRole("button", { name: "Stand out" }).click(),
  ),
  fill("rule-text", "[Bank] {any}"),
  chooses("payment", "Payment line chosen"),
  picture("a-start-cant-stand-out"),
  does("a payment line taken from the chat", async (page) => {
    const list = named(page, "rule-from-line");
    await list.selectOption(
      await list.evaluate(
        (one) => [...one.options].find(({ value }) => value.startsWith("[Bank] You paid")).value,
      ),
    );
  }),
  picture("its-parts-are-proposed"),
]);
await walk("A line that stands out in D", { o: "d" }, [
  press("chat-rules"),
  press("new-rule"),
  picture("a-new-line"),
  fill("rule-text", "[Bank] {any}"),
  picture("a-start-cant-stand-out"),
]);
await walk("A line somebody else's name stands in, in B", { o: "b" }, [
  make("A player writes a line that looks like the server's"),
  pause(7000),
  toLine(LAST, "the last of them"),
  onLine(LAST, "a press on it"),
  press("by-player"),
  picture("where-does-the-name-stand"),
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
for (const o of ["c", "d"]) {
  await walk(
    `Nothing folds in ${NAMES[o]}`,
    { o, chat: `announcements:open,noise:open${o === "c" ? ",sales:open" : ""}` },
    [picture("every-line-whole")],
  );
}
for (const [o, name] of Object.entries(NAMES)) {
  await walk(`The whole hour in ${name}`, { o, chat: "has:hour" }, [picture("it-opens")]);
}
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
await walk("The tuning panel", { o: "d" }, [bar("Tuning"), picture("the-app-beside-it")]);
if (existsSync(MINE)) {
  for (const [o, name] of Object.entries(NAMES)) {
    await walk(`The task in ${name}`, { o, mine: true }, TASK[o]);
  }
} else {
  console.log("The user's own file isn't there (pnpm mine): no pictures of it.");
}
await done();
