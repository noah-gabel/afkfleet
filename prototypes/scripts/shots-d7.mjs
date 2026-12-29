// Screenshots of the D7 prototype (the live view and playing as a bot) for people who can't run it, with the
// clicks that led to each picture listed in index.md beside them: the task everybody tries, in each option and
// both ways of playing; every state the view can be in; the view filling the window; each way a game ends; what
// everybody else sees while somebody plays; a Bedrock bot; and the switches of the tuning panel.
//
// Run `pnpm single` first, then from this folder: `node scripts/shots-d7.mjs`. Words picture only the ways whose
// title has one of them (`node scripts/shots-d7.mjs "in b" bedrock`), and leave the other pictures. Where the
// user's own file is there too (`pnpm mine`), a few ways are walked in it as well; those pictures are named
// `…-mine-…` and are the user's alone. All of it takes about twelve minutes, so rather in pieces.
// Output: target/shots/d7/ (git ignores target/).
import { existsSync } from "node:fs";
import { game } from "./d7.mjs";
import { MINE, named } from "./edge.mjs";
import { does, keys, make, picture, press, startWalks, until, wait } from "./walks.mjs";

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
const JOINS = [press("play-as"), pause(900), inGame("Your Minecraft joins"), pause(800)];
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
  pause(800),
  picture("they-play"),
  inGame("Walk 40 blocks away"),
  press("give-back"),
  pause(700),
  picture("what-came-of-it"),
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
      until("Getting BerryBot's view…", "on-its-way"),
      until("Live", "live"),
      make("The view falls behind"),
      until("The view is a few seconds behind.", "behind"),
      wait(/^Live$/),
      make("BerryBot changes worlds"),
      until("BerryBot is changing worlds.", "changing-worlds"),
      wait(/^Live$/),
      picture("in-the-lobby"),
      make("The window was in the background for a minute"),
      until(/was in the background/, "it-was-in-the-background"),
      wait(/^Live$/),
      make("This PC draws slowly"),
      until(/This PC draws slowly/, "drawn-slowly"),
      make("This PC can't draw the view"),
      until("This PC can't draw the view.", "cannot-be-drawn"),
      make("This PC draws it well again"),
      make("Its machine is too old for the view"),
      until(/is too old for the live view/, "too-old"),
      make("Its machine was updated for the view"),
      make("All of the machine's views are in use"),
      until(/2 others are watching/, "all-in-use"),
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
      make("Another window of yours uses all your views"),
      until(/Another window of yours uses/, "another-window-has-them"),
      press("power-button"),
      until(/isn't online, so there's nothing to see/, "the-bot-is-stopped"),
    ]);
  }
}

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
    press("window-large"),
    pause(900),
    picture("the-window-is-large"),
    press("map-large"),
    pause(900),
    picture("the-map-is-large-again"),
  ]);
}

/** Every way a game ends that isn't the task's. */
const ENDS = {
  "on-its-spot": [press("give-back")],
  "in-the-lobby": [inGame("Go to the lobby"), press("give-back")],
  "without-its-berries": [inGame("Take the berries out of its first slot"), press("give-back")],
  "taken-by-sam": [make("sam takes it back (while you play)")],
  "the-connection-stalled": [
    inGame("The connection stalls"),
    pause(700),
    picture("the-connection-stalls"),
    pause(6_000),
  ],
  "kicked-by-the-server": [make("HugoSMP kicks BerryBot")],
  "left-at-the-death-screen": [
    inGame("Die"),
    pause(500),
    picture("it-is-dead"),
    inGame("Leave the game"),
  ],
};
for (const [way, wayName] of Object.entries(WAYS)) {
  for (const [size, choices] of TWICE) {
    for (const [end, steps] of Object.entries(ENDS)) {
      await walk(
        `It ends ${end.replaceAll("-", " ")}, ${wayName}${size}`,
        { ...choices, o: "b", playing: way },
        [SEEN, ...JOINS, ...steps, pause(700), picture(end)],
      );
    }
  }
}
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
    ]);
  }
  await walk(`A Bedrock bot${size}`, { ...choices, o: "b", view: "edition:bedrock" }, [
    SEEN,
    picture("it-opens"),
    press("view-about"),
    picture("what-it-leaves-out"),
    press("close-about"),
    press("play-as"),
    pause(800),
    picture("their-game-is-on-its-way"),
    inGame("Your Minecraft joins"),
    pause(800),
    picture("they-play"),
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
  until(/It's walking back/, "it-walks-back"),
  until(/on its spot and goes on/, "it-is-back"),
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
