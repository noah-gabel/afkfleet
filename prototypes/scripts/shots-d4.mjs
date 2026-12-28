// Screenshots of the D4 prototype (the bot's page) for people who can't run it, with the clicks that led to
// each picture listed in index.md beside them: each option as it opens and through the task everybody tries,
// with every value and with none, what isn't known, what an item says, a move that lands, waits, is refused or
// ends unclear, the question before something is taken off the bot, a bot that isn't doing its job or isn't
// online, what each right leaves, and the overview's cards.
//
// Run `pnpm single` first, then from this folder: `node scripts/shots-d4.mjs`. Words picture only the ways
// whose title has one of them (`node scripts/shots-d4.mjs "in b" right`), and leave the other pictures. Where
// the user's own file is there too (`pnpm mine`), the task is walked in it as well; those pictures are named
// `…-mine-…` and are the user's alone. All of it takes about ten minutes.
// Output: target/shots/d4/ (git ignores target/).
import { existsSync } from "node:fs";
import { MINE } from "./edge.mjs";
import { does, keys, make, picture, press, show, startWalks } from "./walks.mjs";

const LIGHT = { theme: "light" };
/** The small window in the dark, and the large one in the light. */
const TWICE = [
  ["", {}],
  [", large, light", { width: 1100, ...LIGHT }],
];
const ALL_NINE = "values:balance.gems.stars.kills.deaths.clan.ping.keyall.played";
const BREAD = 30;
const OFFHAND = 40;
const PICKAXE = 7;
const FREE = 34;
const HELMET = 36;

const pause = (ms) => does(`${ms / 1000} s later`, (page) => page.waitForTimeout(ms));
const slotOf = (win, at) =>
  win
    .locator(`[data-name="inventory-grid"] [data-slot-at="${at}"]`)
    .filter({ visible: true })
    .last();
const middle = async (win, at) => {
  const { x, y, width, height } = await slotOf(win, at).boundingBox();
  return [x + width / 2, y + height / 2];
};
/** Points at a slot, or presses it. */
const point = (at, what) =>
  does(`the pointer on ${what}`, async (page, win) => page.mouse.move(...(await middle(win, at))));
const pin = (at, what) => does(`${what}, pressed`, (_, win) => slotOf(win, at).click());
const take = (from, to, what) =>
  does(what, async (page, win) => {
    await page.mouse.move(...(await middle(win, from)));
    await page.mouse.down();
    await page.mouse.move(...(await middle(win, to)), { steps: 14 });
  });
const letGo = does("let go", (page) => page.mouse.up());
const away = does("the pointer elsewhere", (page) => page.mouse.move(5, 5));
const goTo = (at, what) => does(`the focus on ${what}`, (_, win) => slotOf(win, at).focus());

const NAMES = { a: "A", b: "B", c: "C" };
/** How each option gets to its whole inventory, and from there to the chat. */
const TO_INVENTORY = {
  a: [show("inventory-grid")],
  b: [press("open-inventory")],
  c: [press("room-inventory")],
};
const TO_CHAT = {
  a: [show("chat")],
  b: [press("close-over")],
  c: [press("room-chat")],
};

const task = (o) => [
  picture("it-opens"),
  ...TO_INVENTORY[o],
  picture("the-inventory"),
  take(BREAD, OFFHAND, "the bread, dragged over the offhand"),
  picture("the-bread-over-the-offhand"),
  letGo,
  picture("it-lands"),
  pause(1500),
  picture("in-the-offhand"),
  ...TO_CHAT[o],
  picture("what-the-server-said"),
];

const WAYS = Object.entries(NAMES).flatMap(([o, name]) => [
  ...TWICE.map(([more, how]) => [`The task in ${name}${more}`, { o, ...how }, task(o)]),
  ...TWICE.map(([more, how]) => [
    `All nine values in ${name}${more}`,
    { o, page: ALL_NINE, ...how },
    [picture("nine-values")],
  ]),
  [
    `No value, and its place asked for, in ${name}`,
    { o, page: "values:none,place:asked,editions:both" },
    [picture("place-behind-a-button"), press("show-place"), picture("place-shown")],
  ],
  [
    `Not known in ${name}`,
    { o },
    [
      ...TO_INVENTORY[o],
      make("It opens a chest for 15 seconds"),
      picture("a-menu-just-opened"),
      pause(10_500),
      picture("a-menu-open-for-longer"),
      pause(5000),
      make("It changed worlds: nothing is known, for 14 seconds"),
      pause(10_500),
      picture("nothing-is-known"),
    ],
  ],
  [
    `What doesn't come, in ${name}`,
    { o },
    [
      make("Its machine is too old for live facts"),
      pause(700),
      picture("its-machine-is-too-old"),
      make("Its machine was updated"),
      make("Its balance can't be read: the server's own text"),
      make("The sidebar has no line “Stars” any more"),
      make("The server raises its health to 40"),
      pause(1200),
      picture("values-that-cannot-be-read"),
      make("The connection to the fleet drops"),
      pause(700),
      picture("no-connection-to-the-fleet"),
    ],
  ],
  ...TWICE.map(([more, how]) => [
    `Items and moves in ${name}${more}`,
    { o, ...how },
    [
      ...TO_INVENTORY[o],
      point(PICKAXE, "the pickaxe"),
      picture("what-an-item-says"),
      pin(PICKAXE, "the pickaxe"),
      picture("pinned"),
      keys("Escape"),
      goTo(BREAD, "the bread"),
      keys("Enter", "ArrowRight", "ArrowRight"),
      picture("lifted-by-the-keys"),
      keys("Escape"),
      make("The job uses the inventory now, for 12 seconds"),
      take(BREAD, FREE, "the bread, dragged to a free slot"),
      letGo,
      away,
      pause(1100),
      picture("it-waits-for-the-job"),
      pause(12_500),
      picture("it-has-moved"),
    ],
  ]),
  ...TWICE.map(([more, how]) => [
    `In the lobby in ${name}${more}`,
    { o, ...how },
    [
      make("The server restarts: into the lobby and back"),
      pause(900),
      picture("it-is-not-selling"),
    ],
  ]),
  ...TWICE.map(([more, how]) => [
    `Emptying a worn slot in ${name}${more}`,
    { o, ...how },
    [
      ...TO_INVENTORY[o],
      take(HELMET, FREE, "its helmet, dragged to a free slot"),
      letGo,
      away,
      pause(500),
      picture("the-page-asks"),
      press("take-it-off"),
      pause(1800),
      picture("it-is-off"),
    ],
  ]),
  [
    `An end nobody knows in ${name}`,
    { o },
    [
      ...TO_INVENTORY[o],
      make("The next move's answer gets lost"),
      take(BREAD, FREE, "the bread, dragged to a free slot"),
      letGo,
      away,
      pause(3800),
      picture("it-is-not-clear"),
    ],
  ],
  [
    `One slot that isn't known in ${name}`,
    { o },
    [
      ...TO_INVENTORY[o],
      make("One slot isn't known any more, for 20 seconds"),
      pause(10_800),
      picture("the-bread-faded"),
      take(BREAD, FREE, "the bread, dragged to a free slot"),
      letGo,
      away,
      pause(500),
      picture("it-cannot-be-moved"),
    ],
  ],
  ...["gone", "last"].map((stopped) => [
    `A stopped bot in ${name}, ${stopped === "gone" ? "that it isn't online" : "what it last carried"}`,
    { o, page: `stopped:${stopped}` },
    [
      press("power-button"),
      pause(5000),
      picture("the-page"),
      // A leaves the inventory's card out while there's nothing in it to show.
      ...(o === "a" && stopped === "gone" ? [] : [...TO_INVENTORY[o], picture("the-inventory")]),
    ],
  ]),
  ...TWICE.map(([more, how]) => [
    `A very long value in ${name}${more}`,
    { o, page: "values:balance.stars.clan", ...how },
    [
      make("The balance's line is very long"),
      pause(700),
      picture("cut"),
      press("value-reason"),
      pause(500),
      picture("all-of-it-behind-its-question-mark"),
    ],
  ]),
  [
    `A message sent in ${name}`,
    { o },
    [
      ...(o === "b" ? [press("open-chat")] : TO_CHAT[o]),
      does("“hello” in the chat's field, and Enter", async (page, win) => {
        await win.locator('[data-name="chat-input"]').filter({ visible: true }).fill("hello");
        await page.keyboard.press("Enter");
      }),
      pause(900),
      picture("it-is-in-the-chat"),
    ],
  ],
  ...["view", "control", "manage"].map((right) => [
    `The right ${right} on a shared bot in ${name}`,
    { o, right },
    [
      /^Miner_2/,
      picture("opens"),
      ...TO_INVENTORY[o],
      picture("the-inventory"),
      ...{ a: [show("live-view")], b: [press("close-over")], c: [press("room-view")] }[o],
      picture("the-live-view"),
    ],
  ]),
  ...TWICE.map(([more, how]) => [
    `Never online in ${name}${more}`,
    { o, ...how },
    [/^SproutBot/, picture("nothing-yet")],
  ]),
]);

WAYS.push(
  [
    "A move the job refuses, in A",
    { o: "a", page: "busy:refuse" },
    [
      ...TO_INVENTORY.a,
      make("The job uses the inventory now, for 12 seconds"),
      take(BREAD, FREE, "the bread, dragged to a free slot"),
      letGo,
      away,
      pause(900),
      picture("the-job-is-first"),
      take(BREAD, 0, "the bread, dragged onto the slot the job uses"),
      letGo,
      away,
      pause(500),
      picture("the-jobs-own-slot"),
    ],
  ],
  ["The head in one line, in A", { o: "a" }, [show("timeline"), picture("the-head-stays")]],
  ...TWICE.map(([more, how]) => [
    `The live view in A${more}`,
    { o: "a", ...how },
    [
      show("live-view"),
      picture("off"),
      does("the switch", (_, win) => win.getByRole("switch", { name: "Live view" }).click()),
      show("live-view"),
      picture("on"),
    ],
  ]),
  ...["dark", "bright", "moving"].flatMap((ground) =>
    TWICE.map(([more, how]) => [
      `Over a ${ground} view in B${more}`,
      { o: "b", page: `${ALL_NINE},view:on,ground:${ground}`, ...how },
      [picture("the-stage")],
    ]),
  ),
  ...TWICE.map(([more, how]) => [
    `What opens over the stage in B${more}`,
    { o: "b", ...how },
    [
      press("open-chat"),
      picture("the-chat"),
      keys("Escape"),
      press("job-line"),
      picture("the-job"),
      keys("Escape"),
      press("open-timeline"),
      picture("the-timeline"),
    ],
  ]),
  ...TWICE.map(([more, how]) => [
    `The rooms in C${more}`,
    { o: "c", ...how },
    [
      picture("job"),
      press("room-inventory"),
      picture("inventory"),
      press("room-chat"),
      picture("chat"),
      press("room-view"),
      picture("view-off"),
      does("the switch", (_, win) => win.getByRole("switch", { name: "Live view" }).click()),
      picture("view-on"),
      make("The server restarts: into the lobby and back"),
      pause(9000),
      picture("something-new-in-a-room"),
    ],
  ]),
  ...TWICE.map(([more, how]) => [
    `The overview${more}`,
    { o: "a", page: "cards:balance.stars.ping", ...how },
    [press("all-bots"), picture("more-values")],
  ]),
  [
    "The overview without health",
    { o: "a", page: "vitals:off", width: 1100 },
    [press("all-bots"), picture("no-health")],
  ],
);

const { walk, done } = await startWalks("d4", "The D4 prototype's screenshots");
for (const [title, how, steps] of WAYS) {
  await walk(title, how, steps);
}
if (existsSync(MINE)) {
  for (const [title, how, steps] of WAYS.filter(
    ([title]) => title.startsWith("The task") || title.startsWith("Items and moves"),
  )) {
    await walk(title, { ...how, mine: true }, steps);
  }
}
await done();
