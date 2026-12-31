// Screenshots of the D7 prototype (the live view and playing as a bot) for people who can't run it, with the
// clicks that led to each picture listed in index.md beside them: the task everybody tries, in each option and
// both ways of playing, also with the page scrolled down; every state the view can be in; names nobody would
// expect; the view filling the window; each way a game ends, in each option; what everybody else sees while
// somebody plays; a Bedrock bot, in this version and as built; and the switches of the tuning panel.
//
// Run `pnpm single` first, then from this folder: `node scripts/shots-d7.mjs`. Words picture only the ways whose
// title has one of them (`node scripts/shots-d7.mjs "in b" bedrock`), and leave the other pictures. Where the
// user's own file is there too (`pnpm mine`), a few ways are walked in it as well; those pictures are named
// `…-mine-…` and are the user's alone. All of it takes about forty minutes, so rather in pieces.
// Output: target/shots/d7/ (git ignores target/).
import { existsSync } from "node:fs";
import { game, until as untilSo } from "./d7.mjs";
import { MINE, named } from "./edge.mjs";
import { bar, does, keys, make, picture, press, startWalks, until, wait } from "./walks.mjs";

/** The small window in the dark, and the large one in the light. */
const TWICE = [
  ["", {}],
  [", large, light", { width: 1100, theme: "light" }],
];
const NAMES = { a: "A", b: "B", c: "C" };
const WAYS = { page: "on the page", screen: "a screen of its own" };

const pause = (ms) => does(`${ms / 1000} s later`, (page) => page.waitForTimeout(ms));
const inGame = (what) => does(`${what} (in their game, pretended)`, (page) => game(page, what));
/** The picture is dragged from one side to the other, as far as `part` of it. */
const drag = (part) =>
  does("the picture dragged to one side", async (page) => {
    const box = await named(page, "view-grip").first().boundingBox();
    const [x, y] = [box.x + box.width / 2, box.y + box.height * 0.55];
    const far = (box.width - 60) * part;
    await page.mouse.move(x + far / 2, y);
    await page.mouse.down();
    await page.mouse.move(x - far / 2, y, { steps: 12 });
    await page.mouse.up();
  });
/** The first pictures are on their way for a moment, and a button that has changed takes no press as long. */
const SEEN = pause(1_600);
/** One time in two the job is in the middle of a sale, and then the game joins after it. */
const isIn = does("once it's in", async (page) => {
  await untilSo(page, async () => (await named(page, "give-back").count()) > 0, "they're in", 25);
  await page.waitForTimeout(800);
});
const JOINS = [press("play-as"), pause(900), inGame("Your Minecraft joins"), isIn];
/** The page scrolled down until the picture is in sight as far as it can be. */
const down = does("the page scrolled down", (page) =>
  named(page, "under-view")
    .first()
    .evaluate((one) => one.scrollIntoView({ block: "end" })),
);
const row = does("BerryBot in the column", (page) =>
  named(page, "bot-row").and(page.locator('[aria-label^="BerryBot"]')).first().click(),
);

const { walk, done } = await startWalks(
  "d7",
  "D7 · The live view and playing as a bot: three ways to see it, two ways to play",
);

/** The task everybody tries. */
const taskIn = (option, way) => [
  SEEN,
  picture("it-opens"),
  ...(option === "a"
    ? [drag(1), pause(400), drag(1), pause(500), picture("looked-behind-it")]
    : []),
  press("play-as"),
  pause(800),
  picture("their-game-is-on-its-way"),
  inGame("Your Minecraft joins"),
  isIn,
  picture("they-play"),
  ...(way === "page" ? [down, picture("they-play-scrolled-down")] : []),
  inGame("Walk 40 blocks away"),
  press("give-back"),
  pause(700),
  picture("what-came-of-it"),
  ...(way === "page" ? [down, picture("what-came-of-it-scrolled-down")] : []),
  ...(way === "screen" ? [press("read-it"), pause(1_800), picture("its-page-again")] : []),
  ...(way === "page"
    ? [press("use-here"), pause(700), picture("its-spot-is-here-now"), press("read-it"), SEEN]
    : []),
  picture("afterwards"),
];
for (const [option, name] of Object.entries(NAMES)) {
  for (const [way, wayName] of Object.entries(WAYS)) {
    for (const [size, choices] of TWICE) {
      await walk(
        `The task in ${name}, ${wayName}${size}`,
        { ...choices, o: option, playing: way },
        taskIn(option, way),
      );
    }
  }
}

for (const [option, name] of Object.entries(NAMES)) {
  for (const [size, choices] of TWICE) {
    await walk(`The view's states in ${name}${size}`, { ...choices, o: option, room: "job" }, [
      press("room-view"),
      until(/Getting BerryBot's view…/, "on-its-way"),
      until("Live", "live"),
      make("The view falls behind"),
      until(/seconds behind/, "behind"),
      wait(/^Live$/),
      make("BerryBot changes worlds"),
      until(/is changing worlds/, "changing-worlds"),
      wait(/^Live$/),
      picture("in-the-lobby"),
      make("The window was in the background for a minute"),
      until(/was in the background/, "it-was-in-the-background"),
      wait(/^Live$/),
      make("The view falls silent"),
      until(/^Nothing came for/, "nothing-comes"),
      wait(/^Live$/),
      make("Nobody touched the view for a while"),
      until(/Are you still watching/, "it-asks-whether-they-watch"),
      until(/was stopped to leave room/, "it-stopped-by-itself"),
      press("view-again"),
      wait(/^Live$/),
      make("This PC draws slowly"),
      until(/This PC draws slowly/, "drawn-slowly"),
      make("This PC can't draw the view"),
      until(/^This PC can't draw the view/, "cannot-be-drawn"),
      make("This PC draws it well again"),
      make("Its machine is too old for the view"),
      until(/is too old/, "too-old"),
      make("Its machine was updated for the view"),
      make("All of the machine's views are in use"),
      until(/can't send another live view/, "all-in-use"),
    ]);
    await walk(`More of the view in ${name}${size}`, { ...choices, o: option }, [
      SEEN,
      press("view-about"),
      picture("what-it-leaves-out"),
      press("close-about"),
      make("A player comes near"),
      make("A mob walks into the farm"),
      pause(2_500),
      picture("somebody-comes"),
      press("fill-window"),
      pause(500),
      picture("it-fills-the-window"),
      press("fill-window"),
      make("Your live view is opened on another PC"),
      until(/is open on another PC/, "it-is-open-on-another-pc"),
      press("power-button"),
      until(/isn't online/, "the-bot-is-stopped"),
    ]);
    await walk(`Names nobody would expect in ${name}${size}`, { ...choices, o: option }, [
      SEEN,
      make("A mob is named “This PC can't draw the view”"),
      make("Somebody's name has 200 characters"),
      pause(900),
      picture("two-odd-names"),
      make("100 armour stands with names stand around it"),
      pause(900),
      picture("a-hundred-names"),
      press("fill-window"),
      pause(600),
      picture("a-hundred-names-fill-the-window"),
    ]);
    await walk(`Its graphics are lost in ${name}${size}`, { ...choices, o: option }, [
      SEEN,
      make("The graphics are lost"),
      pause(1_500),
      picture("drawn-once-more"),
      make("The graphics are lost, and stay so"),
      pause(1_500),
      picture("it-cannot-be-drawn-any-more"),
    ]);
  }
}
for (const [option, name] of [
  ["b", "B"],
  ["c", "C"],
]) {
  await walk(`Its eyes in ${name}`, { o: option }, [
    SEEN,
    press("its-eyes"),
    pause(900),
    picture("through-its-eyes"),
    press("its-own"),
    pause(900),
    picture("back-again"),
  ]);
}
await walk("Somebody hides beside it", { o: "b", view: "hidden:shown" }, [
  SEEN,
  make("An invisible player stands beside it"),
  pause(900),
  picture("the-panel-shows-who-hides"),
]);

for (const [size, choices] of TWICE) {
  await walk(`The game's hotbar in A${size}`, { ...choices, o: "a", view: "over:hud" }, [
    SEEN,
    picture("over-the-picture"),
    press("fill-window"),
    pause(600),
    picture("filling-the-window"),
  ]);
  await walk(`By the keys in B${size}`, { ...choices, o: "b" }, [
    SEEN,
    does("the picture has the focus", (page) => named(page, "view-grip").first().focus()),
    keys("ArrowRight", "ArrowRight", "ArrowUp", "-"),
    pause(600),
    picture("turned-and-further-away"),
    press("view-back"),
    pause(600),
    picture("back-behind-it"),
  ]);
  await walk(`The map and the window in C${size}`, { ...choices, o: "c" }, [
    SEEN,
    press("zoom-in"),
    press("zoom-in"),
    pause(500),
    picture("nearer"),
    press("its-eyes"),
    pause(900),
    picture("the-window-is-large"),
    press("its-own"),
    pause(900),
    picture("the-map-is-large-again"),
  ]);
}

/** Every way a game ends that isn't the task's. */
const ENDS = {
  "on-its-spot": [press("give-back")],
  "in-the-lobby": [inGame("Go to the lobby"), press("give-back")],
  "without-its-berries": [inGame("Take the berries out of its first slot"), press("give-back")],
  "in-a-hole": [inGame("Fall into a hole"), press("give-back")],
  "ended-by-sam": [make("sam ends your game (while you play)")],
  "the-connection-stalled": [
    inGame("The connection stalls"),
    pause(700),
    picture("the-connection-stalls"),
    pause(6_000),
  ],
  "the-server-restarted": [make("HugoSMP kicks BerryBot: it restarts")],
  "somebody-joined-with-its-account": [
    make("HugoSMP kicks BerryBot: somebody joined with its account"),
  ],
  "a-ban": [make("HugoSMP kicks BerryBot: it's banned")],
  "that-was-not-their-minecraft": [press("not-mine")],
  "the-fleet-was-out-of-reach": [
    make("The connection to the fleet drops"),
    pause(700),
    picture("the-fleet-is-out-of-reach"),
    make("The connection to the fleet is back"),
  ],
  "the-app-was-closed": [
    make("You close afkfleet (while you play)"),
    picture("closing-is-asked"),
    press("close-anyway"),
  ],
  "a-payout-waits": [make("A payout falls due"), inGame("Go to the lobby"), press("give-back")],
  "left-at-the-death-screen": [
    inGame("Die"),
    pause(500),
    picture("it-is-dead"),
    inGame("Leave the game"),
  ],
};
/** Those that end with less than the right they began with. */
const RIGHTS = {
  "their-right-is-lowered": "alex lowers your right to View",
  "it-is-not-shared-any-more": "alex stops sharing BerryBot with you",
};
for (const [option, name] of Object.entries(NAMES)) {
  for (const [way, wayName] of Object.entries(WAYS)) {
    // In the large window once for each way: what's said there is the same in every option.
    for (const [size, choices] of option === "b" ? TWICE : TWICE.slice(0, 1)) {
      for (const [end, steps] of Object.entries(ENDS)) {
        await walk(
          `It ends ${end.replaceAll("-", " ")} in ${name}, ${wayName}${size}`,
          { ...choices, o: option, playing: way },
          [SEEN, ...JOINS, ...steps, pause(700), picture(end)],
        );
      }
      for (const [end, what] of Object.entries(RIGHTS)) {
        await walk(
          `It ends ${end.replaceAll("-", " ")} in ${name}, ${wayName}${size}`,
          { ...choices, o: option, playing: way, view: "whose:shared" },
          [SEEN, ...JOINS, make(what), pause(700), picture(end)],
        );
      }
    }
  }
}
for (const [way, wayName] of Object.entries(WAYS)) {
  await walk(`Before it joins, ${wayName}`, { o: "b", playing: way }, [
    SEEN,
    make("The next game arrives in the middle of a payout"),
    press("play-as"),
    pause(900),
    inGame("Your Minecraft joins"),
    pause(500),
    picture("a-payout-is-finished-first"),
  ]);
  await walk(`Somebody was faster, ${wayName}`, { o: "b", playing: way }, [
    SEEN,
    press("play-as"),
    pause(900),
    make("sam is faster (while your game is on its way)"),
    pause(700),
    picture("sam-was-faster"),
  ]);
}
await walk("It became its spot, and not", { o: "b" }, [
  SEEN,
  ...JOINS,
  inGame("Walk 40 blocks away"),
  press("give-back"),
  press("use-here"),
  pause(500),
  picture("its-spot-is-here-now"),
  press("undo-spot"),
  pause(500),
  picture("undone"),
]);
for (const [size, choices] of TWICE) {
  await walk(`It ends with stop, on the page${size}`, { ...choices, o: "b" }, [
    SEEN,
    ...JOINS,
    press("power-button"),
    pause(400),
    picture("stop-is-asked"),
    press("confirm-yes"),
    pause(700),
    picture("stopped"),
  ]);
}

/** What everybody else sees while sam plays. */
for (const [size, choices] of TWICE) {
  for (const [right, says] of [
    ["manage", "with Manage"],
    ["control", "with Control"],
    ["view", "with View"],
  ]) {
    await walk(`sam plays, seen ${says}${size}`, { ...choices, o: "b", right }, [
      SEEN,
      picture("before"),
      make("sam plays as this bot"),
      pause(800),
      picture("on-its-page"),
      ...(right === "view"
        ? []
        : [press("power-button"), pause(400), picture("stop-is-asked"), press("confirm-no")]),
      ...(right === "control"
        ? [
            does("Restart, which is off", (page) =>
              named(page, "restart-button")
                .first()
                .evaluate((one) => one.click()),
            ),
            picture("restart-takes-manage"),
          ]
        : []),
      ...(right === "manage"
        ? [press("take-back"), pause(400), picture("take-it-back-is-asked"), press("confirm-no")]
        : []),
      press("all-bots"),
      pause(600),
      picture("on-its-card"),
      row,
      press("room-job"),
      pause(400),
      picture("in-the-jobs-room"),
      press("room-inventory"),
      pause(400),
      picture("in-the-inventorys-room"),
      press("room-chat"),
      pause(400),
      picture("in-the-chats-room"),
      make("sam gives it back"),
      pause(400),
      picture("in-the-chats-room-afterwards"),
    ]);
  }
  await walk(
    `A Bedrock bot, not in this version${size}`,
    { ...choices, o: "b", view: "edition:bedrock" },
    [
      SEEN,
      picture("it-opens"),
      press("room-job"),
      pause(600),
      picture("its-job"),
      make("Move it off its spot"),
      pause(700),
      picture("off-its-spot"),
      press("room-view"),
      bar("Control"),
      pause(500),
      picture("with-control"),
      bar("Manage (the Owner)"),
      press("all-bots"),
      pause(600),
      picture("on-the-cards"),
    ],
  );
  const built = { ...choices, o: "b", view: "edition:bedrock,offers:built" };
  await walk(`A Bedrock bot, as built${size}`, built, [
    SEEN,
    picture("it-opens"),
    press("view-about"),
    picture("what-it-leaves-out"),
    press("close-about"),
    press("play-as"),
    pause(800),
    picture("their-game-is-on-its-way"),
    inGame("Your Minecraft joins"),
    isIn,
    picture("they-play"),
    inGame("Take the berries out of its first slot"),
    press("give-back"),
    pause(700),
    picture("without-its-berries"),
    press("move-berries"),
    pause(1_500),
    picture("the-berries-are-back"),
  ]);
  await walk(`Their Minecraft isn't right${size}`, { ...choices, o: "b" }, [
    SEEN,
    make("Your Minecraft is another version than the bots'"),
    press("play-as"),
    pause(800),
    inGame("Your Minecraft joins"),
    until(/The bots play on/, "another-version"),
  ]);
  await walk(`There's no Minecraft here${size}`, { ...choices, o: "b" }, [
    SEEN,
    make("There's no Minecraft: Java Edition on this PC"),
    press("play-as"),
    pause(800),
    picture("which-minecraft"),
  ]);
}

/** The tuning panel's part "View". */
await walk("Afterwards it walks back by itself", { o: "b", view: "after:walks" }, [
  SEEN,
  ...JOINS,
  picture("it-says-so-while-they-play"),
  inGame("Walk 40 blocks away"),
  press("give-back"),
  until(/walks back to its spot\. /, "it-walks-back"),
  until(/is on its spot/, "it-is-back"),
]);
await walk("A place in a line for the view", { o: "b", view: "full:line" }, [
  SEEN,
  make("All of the machine's views are in use"),
  until(/You're next/, "they-are-next"),
]);
await walk("Others can watch while somebody plays", { o: "b", view: "watch:yes" }, [
  SEEN,
  make("sam plays as this bot"),
  SEEN,
  picture("the-view-goes-on"),
]);
await walk("A job without a spot", { o: "b", view: "spot:none" }, [
  SEEN,
  ...JOINS,
  inGame("Walk 40 blocks away"),
  press("give-back"),
  pause(700),
  picture("it-goes-on-where-it-was-left"),
]);
await walk("What's known of the server names no worlds", { o: "b", view: "worlds:plain" }, [
  SEEN,
  ...JOINS,
  inGame("Go to the lobby"),
  press("give-back"),
  pause(700),
  picture("in-another-world"),
]);
await walk("The map where no picture can be drawn", { o: "b", view: "pc:not,cannot:map" }, [
  SEEN,
  picture("the-map-instead"),
]);
await walk("Where it stands isn't shown while somebody plays", { o: "b", view: "place:goes" }, [
  press("room-job"),
  make("sam plays as this bot"),
  pause(500),
  picture("its-place-is-not-shown"),
]);
await walk("It reaches one chunk", { o: "b", view: "reach:1" }, [
  SEEN,
  picture("one-chunk-each-way"),
]);
await walk("It reaches three chunks", { o: "b", view: "reach:3" }, [
  SEEN,
  picture("three-chunks-each-way"),
]);

if (existsSync(MINE)) {
  const mine = { mine: true };
  for (const [option, name] of Object.entries(NAMES)) {
    for (const [size, choices] of TWICE) {
      await walk(`The view in ${name}${size}`, { ...mine, ...choices, o: option }, [
        SEEN,
        picture("with-minecrafts-textures"),
        press("fill-window"),
        pause(700),
        picture("filling-the-window"),
      ]);
    }
  }
  await walk(
    "The task in B, on the page",
    { ...mine, theme: "light", o: "b" },
    taskIn("b", "page"),
  );
  await walk("The game's hotbar in A", { ...mine, o: "a", view: "over:hud" }, [
    SEEN,
    picture("over-the-picture"),
  ]);
}
await done();
