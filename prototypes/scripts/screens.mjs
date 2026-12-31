// Every screen D2's scripts go through: its name, what the address has to say, and the steps to it from the
// first screen. A step is the name of a button, or does something itself.
import { app, named } from "./edge.mjs";

/** Something out of the bar's "Make it happen". */
const make = (what) => async (page) => {
  const menu = page.locator('[data-slot="make-it-happen"]');
  await menu.getByRole("button", { name: "Make it happen" }).click();
  await menu.getByRole("button", { name: what }).click();
};
/**
 * Until the part called `name` is there. Where the page's clock is stopped, `pass` lets some of its time
 * pass, since a bot only finds out at its next turn.
 */
const until = (name) => async (page, pass) => {
  const part = named(page, name).first();
  for (let i = 0; pass !== undefined && i < 80 && !(await part.isVisible()); i += 1) {
    await pass(500);
  }
  await part.waitFor({ timeout: pass === undefined ? 40_000 : 1000 });
};
const RENAME = "HugoSMP renames its sell menu";
/** D9 for a user, and for an admin. */
const d9 = { topic: "d9" };
const d9Admin = { topic: "d9", who: "admin" };
/** The way to a preset's screen, by its name. */
const preset = (name) => [
  /^Servers/,
  (page) => named(page, "open-preset").filter({ hasText: name }).first().click(),
];
const RENAME_COMMAND = "HugoSMP renames its sell command";
const COPY = [...preset("HugoSMP"), /^Make my own copy/];

const press =
  (name, nth = 0) =>
  (page) =>
    named(page, name).nth(nth).click();
const type = (name, text) => (page) => named(page, name).first().fill(text);
/** `ms` go by. Where the page's clock is stopped and moved by hand, the time has to pass there too. */
const wait = (ms) => (page, pass) => (pass === undefined ? page.waitForTimeout(ms) : pass(ms));
/** The part called `name` with `words` in it. */
const pick = (name, words) => (page) =>
  named(page, name).filter({ hasText: words }).first().click();
/** The part called `name` scrolled into sight. */
const show = (name) => (page) =>
  named(page, name)
    .first()
    .evaluate((part) => part.scrollIntoView({ block: "center" }));
/** A button of the prototype's own bar. */
const bar = (name) => (page) =>
  page.locator('[data-slot="prototype-bar"]').getByRole("button", { name, exact: true }).click();

/**
 * D6 for someone new, and for somebody who has bots already. Its waits need the fast clock. The names say which
 * part of it a screen belongs to, so a long measurement can take one part at a time: door, guide, card, bot,
 * Minecraft, pictures, play and admin.
 */
const d6New = (role = "member") => ({ topic: "d6", who: "new", role, time: "fast" });
const d6 = (pc = "prism", more = {}) => ({ topic: "d6", who: "user", pc, time: "fast", ...more });
const d6Admin = { topic: "d6", who: "admin", time: "fast" };
const PASTE = bar("Paste the invitation");
const FILL = make("Fill in this page");
const APPROVED = make("An admin approves your bot");
const REFUSED = make("An admin refuses your bot");
const NEW_VERSION = make("The bots move to a new Minecraft version");
const TO_SIGN_IN = [PASTE, press("connect"), until("make-sign-in")];
const TO_2FA = [...TO_SIGN_IN, FILL, press("make-sign-in"), until("six-digits")];
const TO_CODES = [...TO_2FA, FILL, until("saved-them")];
const DOOR = [...TO_CODES, press("saved-them"), press("codes-done"), until("account-handled")];
/** Whoever has a sign-in: an address, their name and password, six digits. */
const TO_LOG_IN = [press("way-sign-in"), FILL, press("connect"), until("log-in")];
const TO_DIGITS = [...TO_LOG_IN, FILL, press("log-in"), until("six-digits")];
/** Out of the guide with everything on this PC left for later, and into the app, which stands still. */
const HALF_WAY = [make("Leave the setup half-way"), until("add-first-bot"), wait(1800)];
const HOME = [
  press("way-sign-in"),
  make("Type home-fleet.example.com, which has its own certificate"),
  press("connect"),
  until("not-trusted"),
];
/** Where new codes are asked for: `wrong` is refused, and any other password is right. */
const PASSWORD = (text) => [
  (page) => app(page).getByLabel("Your afkfleet password", { exact: true }).fill(text),
  press("codes-password-done"),
  // The server answers.
  wait(1_500),
];
const NO_CODES = [
  make("You closed afkfleet on the recovery codes' page"),
  FILL,
  press("log-in"),
  until("six-digits"),
  FILL,
  until("account-handled"),
  press("next"),
  press("finish-later"),
  until("make-new-codes"),
  wait(1800),
];
const TO_CODE = [...HALF_WAY, press("add-first-bot")];
const SIGNED_IN = [...TO_CODE, make("You sign in at Microsoft now"), until("plays-on-hugo")];
const TO_JOB = [...SIGNED_IN, press("plays-on-hugo")];
const TO_START = [...TO_JOB, pick("job-choice", "AFK")];
const STARTED = [...TO_START, press("start-it")];
const ENDS = (end) => [...TO_CODE, make(end), until("link-ended")];
const TO_MINECRAFT = [press("user-menu"), /^Profile$/, press("set-up-minecraft")];
const INSTANCES = [pick("choice-card", "Prism"), press("next")];
const PRISM = [...INSTANCES, pick("choice-card", "Survival"), press("next")];
const SET_UP = [...TO_MINECRAFT, ...PRISM, press("skip-test")];
const BY_HAND = [...TO_MINECRAFT, press("next"), press("next"), press("skip-test")];
const OTHER_LAUNCHER = [...TO_MINECRAFT, pick("choice-card", "Mine isn't listed"), press("next")];
const TESTED = [...TO_MINECRAFT, ...PRISM, press("test-it"), until("it-works"), press("done")];
const FAILS = (end) => [
  ...TO_MINECRAFT,
  ...PRISM,
  make(end),
  press("test-it"),
  until("test-failed"),
];
const WITH_PICTURES = [press("change-pictures"), press("look-here"), until("done"), press("done")];

/** The screens of the first run and of a person's own Minecraft. */
const D6 = [
  ["D6 door, two ways in", d6New(), []],
  ["D6 door, an invitation to paste", d6New(), [press("way-invitation")]],
  ["D6 door, what was found", d6New(), [PASTE]],
  [
    "D6 door, found without a code",
    d6New(),
    [make("Paste only the address"), press("has-certificate")],
  ],
  ["D6 door, found to hide one", d6New(), [make("Paste an address that hides another one")]],
  [
    "D6 door, a certificate",
    d6New(),
    [make("Paste one of a fleet with its own certificate"), press("choose-certificate")],
  ],
  [
    "D6 door, a certificate to compare",
    d6New(),
    [PASTE, press("has-certificate"), press("choose-certificate"), show("compared-fingerprint")],
  ],
  [
    "D6 door, another certificate",
    d6New(),
    [
      make("Paste one of a fleet with its own certificate"),
      make("Choose a certificate file that's another one"),
      show("fingerprints-compared"),
    ],
  ],
  [
    "D6 door, a certificate too many",
    d6New(),
    [
      make("Paste one of a fleet with its own certificate"),
      make("Choose a certificate file with one more in it"),
      show("fingerprints-compared"),
    ],
  ],
  ["D6 door, a certificate that isn't trusted", d6New("owner"), HOME],
  [
    "D6 door, a certificate as text",
    d6New("owner"),
    [...HOME, press("paste-certificate"), show("certificate-text")],
  ],
  [
    "D6 door, a certificate to compare by oneself",
    d6New("owner"),
    [...HOME, press("choose-certificate"), show("compared-fingerprint")],
  ],
  [
    "D6 door, a certificate one compared",
    d6New("owner"),
    [...HOME, press("choose-certificate"), press("compared-fingerprint")],
  ],
  [
    "D6 door, nobody answers",
    d6New(),
    [make("Paste one whose server doesn't answer"), press("connect"), until("no-answer")],
  ],
  ["D6 door, your sign-in", d6New(), [...TO_SIGN_IN, press("make-sign-in")]],
  [
    "D6 door, a refused invite",
    d6New(),
    [
      make("Paste an invitation that's used or too old"),
      press("connect"),
      until("make-sign-in"),
      FILL,
      press("make-sign-in"),
      until("invite-refused"),
    ],
  ],
  ["D6 door, 2FA", d6New(), [...TO_2FA, press("key-as-text")]],
  [
    "D6 door, 2FA too late",
    d6New(),
    [
      ...TO_2FA,
      make("The ten minutes for your 2FA are over"),
      (page) => named(page, "six-digits").locator("input").first().fill("246810"),
      until("too-late"),
    ],
  ],
  ["D6 door, the recovery codes", d6New(), TO_CODES],
  ["D6 door, saved codes", d6New(), [...TO_CODES, press("saved-them")]],
  ["D6 door, an address to type", d6New("owner"), [press("way-sign-in"), FILL]],
  ["D6 door, good to see you", d6New("owner"), [...TO_LOG_IN, FILL]],
  [
    "D6 door, a wrong name",
    d6New(),
    [
      ...TO_SIGN_IN,
      press("has-sign-in"),
      FILL,
      (page) => app(page).getByLabel("Name", { exact: true }).fill("robbin"),
      press("log-in"),
      until("log-in-wrong"),
    ],
  ],
  ["D6 door, six digits", d6New("owner"), TO_DIGITS],
  [
    "D6 door, the Owner's first time",
    d6New("owner"),
    [
      make("The Owner's first time: their sign-in was just made on the host"),
      ...TO_LOG_IN,
      FILL,
      press("log-in"),
      until("qr-code"),
    ],
  ],
  ["D6 guide, your account", d6New(), DOOR],
  ["D6 guide, your Minecraft", d6New(), [...DOOR, press("next")]],
  ["D6 guide, which instance", d6New(), [...DOOR, press("next"), ...INSTANCES]],
  ["D6 guide, the test", d6New(), [...DOOR, press("next"), ...PRISM]],
  [
    "D6 guide, it works",
    d6New(),
    [...DOOR, press("next"), ...PRISM, press("test-it"), until("it-works")],
  ],
  ["D6 guide, how items look", d6New(), [make("Go to the setup's last page")]],
  [
    "D6 guide, items look as in Minecraft",
    d6New(),
    [make("Go to the setup's last page"), press("look-here"), until("done")],
  ],
  ["D6 card, the welcome", d6New(), HALF_WAY],
  ["D6 card, no codes saved", d6New(), NO_CODES],
  ["D6 card, new codes ask for the password", d6New(), [...NO_CODES, press("make-new-codes")]],
  [
    "D6 card, new codes and a wrong password",
    d6New(),
    [...NO_CODES, press("make-new-codes"), ...PASSWORD("wrong")],
  ],
  [
    "D6 card, new codes",
    d6New(),
    [...NO_CODES, press("make-new-codes"), ...PASSWORD("four words in a row")],
  ],
  [
    "D6 card, new codes saved",
    d6New(),
    [...NO_CODES, press("make-new-codes"), ...PASSWORD("four words in a row"), press("saved-them")],
  ],
  [
    "D6 card, new codes under Profile",
    d6New(),
    [...NO_CODES, press("user-menu"), /^Profile$/, until("profile-new-codes")],
  ],
  ["D6 card, it waits", d6New(), STARTED],
  ["D6 card, after a day", d6New(), [...STARTED, bar("Skip a day"), until("copy-reminder")]],
  ["D6 card, refused", d6New(), [...STARTED, REFUSED]],
  ["D6 card, an offer", d6New(), [...STARTED, APPROVED, until("no-thanks")]],
  [
    "D6 card, no room for it",
    d6New(),
    [
      ...STARTED,
      APPROVED,
      make("No machine of the fleet has room for your bot"),
      until("see-no-room"),
    ],
  ],
  ["D6 card, for a user", d6(), []],
  ["D6 bot, the code", d6New(), TO_CODE],
  [
    "D6 bot, few tries left",
    d6New(),
    [...HALF_WAY, make("You have 3 tries left at Microsoft today"), press("add-first-bot")],
  ],
  [
    "D6 bot, no tries left",
    d6New(),
    [...HALF_WAY, make("You have no tries left at Microsoft today"), press("add-first-bot")],
  ],
  ["D6 bot, where it plays", d6New(), SIGNED_IN],
  ["D6 bot, the wrong account", d6New(), [...SIGNED_IN, press("wrong-account")]],
  ["D6 bot, another server", d6New(), [...SIGNED_IN, press("plays-elsewhere")]],
  ["D6 bot, what it does", d6New(), TO_JOB],
  ["D6 bot, start when approved", d6New(), TO_START],
  ["D6 bot, approved meanwhile", d6New(), [...TO_START, APPROVED]],
  ["D6 bot, ready for the Owner", d6New("owner"), TO_START],
  ["D6 bot, its page waits", d6New(), [...STARTED, press("see-waiting")]],
  ["D6 bot, its page is refused", d6New(), [...STARTED, REFUSED, press("see-refused")]],
  ["D6 bot, linked already", d6New(), ENDS("The account is linked in this fleet already")],
  [
    "D6 bot, linked already and one's own",
    d6(),
    [press("add-bot"), make("It's linked already, and it's yours"), until("link-ended")],
  ],
  [
    "D6 bot, a spot before it was ever online",
    d6New(),
    [...TO_JOB, pick("job-choice", "Click-farm"), show("first-spot")],
  ],
  [
    "D6 bot, at the limit",
    d6(),
    [make("You have as many accounts as you may: 10"), press("add-bot")],
  ],
  [
    "D6 bot, the limit was raised",
    d6(),
    [
      make("You have as many accounts as you may: 10"),
      press("add-bot"),
      make("An admin raises your limit"),
    ],
  ],
  ["D6 bot, how it's handled", d6(), [press("nav-accounts"), press("how-handled")]],
  ["D6 bot, the accounts", d6(), [press("nav-accounts"), press("remove-account")]],
  ["D6 bot, an Admin's accounts", { ...d6Admin }, [press("nav-accounts")]],
  ["D6 Minecraft, which one", d6(), TO_MINECRAFT],
  ["D6 Minecraft, which instance", d6(), [...TO_MINECRAFT, ...INSTANCES]],
  [
    "D6 Minecraft, not in the list",
    d6(),
    [...TO_MINECRAFT, ...INSTANCES, pick("choice-card", "Mine isn't in"), show("what-was-read")],
  ],
  ["D6 Minecraft, a launcher that isn't listed", d6("nothing"), OTHER_LAUNCHER],
  ["D6 Minecraft, a version to choose in Lunar", d6("lunar"), [...TO_MINECRAFT, press("next")]],
  [
    "D6 Minecraft, an empty list",
    d6(),
    [make("Your launcher's instances were moved"), ...TO_MINECRAFT, ...INSTANCES],
  ],
  [
    "D6 Minecraft, an address in ATLauncher",
    d6("atlauncher"),
    [...TO_MINECRAFT, press("next"), show("entry-address")],
  ],
  ["D6 Minecraft, by hand", d6("official"), [...TO_MINECRAFT, press("next")]],
  ["D6 Minecraft, by hand in Modrinth", d6("modrinth"), [...TO_MINECRAFT, press("next")]],
  [
    "D6 Minecraft, the rule by hand",
    d6("official"),
    [...TO_MINECRAFT, press("next"), show("here-first")],
  ],
  [
    "D6 Minecraft, a program to choose",
    d6("multimc"),
    [...TO_MINECRAFT, pick("choice-card", "without an installer")],
  ],
  ["D6 Minecraft, before the test", d6(), [...TO_MINECRAFT, ...PRISM]],
  [
    "D6 Minecraft, waiting for the test",
    d6("official"),
    [...TO_MINECRAFT, press("next"), press("next"), press("test-it")],
  ],
  ["D6 Minecraft, the wrong version", d6(), FAILS("Your Minecraft is the wrong version")],
  ["D6 Minecraft, nothing arrived", d6(), FAILS("No Minecraft arrives")],
  ["D6 Minecraft, the port is taken", d6(), FAILS("The port is taken")],
  [
    "D6 Minecraft, it works",
    d6(),
    [...TO_MINECRAFT, ...PRISM, press("test-it"), until("it-works")],
  ],
  ["D6 Minecraft, this PC", d6(), [...SET_UP, show("this-pc")]],
  [
    "D6 Minecraft, a new version",
    d6(),
    [...TESTED, ...WITH_PICTURES, NEW_VERSION, show("new-version")],
  ],
  [
    "D6 Minecraft, set up for an old version",
    d6(),
    [...SET_UP, NEW_VERSION, press("renew-minecraft")],
  ],
  [
    "D6 Minecraft, by hand for a new version",
    d6("official"),
    [...BY_HAND, NEW_VERSION, press("renew-minecraft")],
  ],
  ["D6 pictures, asked", d6(), [...TO_MINECRAFT.slice(0, 2), press("change-pictures")]],
  [
    "D6 pictures, asked with nowhere to look",
    d6("modrinth"),
    [...TO_MINECRAFT.slice(0, 2), press("change-pictures"), until("nowhere-to-look")],
  ],
  [
    "D6 pictures, not found",
    d6(),
    [
      make("Minecraft's own file isn't on this PC yet"),
      ...TO_MINECRAFT.slice(0, 2),
      press("change-pictures"),
      press("look-here"),
      until("download"),
    ],
  ],
  [
    "D6 pictures, found",
    d6(),
    [...TO_MINECRAFT.slice(0, 2), press("change-pictures"), press("look-here"), until("done")],
  ],
  [
    "D6 pictures, new ones",
    d6(),
    [...TO_MINECRAFT.slice(0, 2), ...WITH_PICTURES, NEW_VERSION, press("renew-pictures")],
  ],
  [
    "D6 play, on its way",
    d6("official"),
    [...BY_HAND, pick("bot-row", "BerryBot"), press("play-as")],
  ],
  [
    "D6 play, it failed",
    d6("official"),
    [
      ...BY_HAND,
      pick("bot-row", "BerryBot"),
      make("The port is taken"),
      press("play-as"),
      until("play-failed"),
    ],
  ],
  [
    "D6 play, playing",
    d6("official"),
    [...BY_HAND, pick("bot-row", "BerryBot"), press("play-as"), until("playing")],
  ],
  [
    "D6 play, somebody else",
    d6(),
    [/^BerryBot/, make("sam plays as this bot"), press("take-back")],
  ],
  [
    "D6 play, Stop ends a game",
    d6(),
    [/^BerryBot/, make("sam plays as this bot"), press("power-button"), until("ends-game")],
  ],
  [
    "D6 play, Stop on a card ends a game",
    d6(),
    [
      /^BerryBot/,
      make("sam plays as this bot"),
      press("all-bots"),
      (page) =>
        named(page, "bot-card")
          .filter({ hasText: "BerryBot" })
          .locator('[data-name="power-button"]')
          .click(),
      until("ends-game"),
    ],
  ],
  [
    "D6 play, a card says who",
    d6(),
    [/^BerryBot/, make("sam plays as this bot"), press("all-bots")],
  ],
  [
    "D6 play, not without Manage",
    d6("prism", { right: "control" }),
    [/^Miner_2/, make("sam plays as this bot")],
  ],
  ["D6 admin, people and limits", d6Admin, [press("nav-admin"), show("raise-limit")]],
  [
    "D6 admin, raising a limit",
    d6Admin,
    [press("nav-admin"), show("raise-limit"), press("raise-limit")],
  ],
  ["D6 admin, the invites", d6Admin, [press("nav-admin"), show("invites")]],
  ["D6 admin, who an invite is for", d6Admin, [press("nav-admin"), press("invite-someone")]],
  [
    "D6 admin, the invitation's text",
    d6Admin,
    [press("nav-admin"), press("invite-someone"), press("make-invitation")],
  ],
];

/** The screens a look is measured on: a name, what to open, and the buttons to press. */
/**
 * D4 in each of its options, by the option's letter: the page as it opens, what isn't known, a move, and what
 * each right leaves. The rights are those on a bot somebody else shared.
 */
const ALL_NINE = "values:balance.gems.stars.kills.deaths.clan.ping.keyall.played";
const d4 = (o, page) => ({ topic: "d4", o, ...(page === undefined ? {} : { page }) });
/** The option's whole inventory, in sight. */
const INVENTORY = {
  a: [show("inventory-grid")],
  b: [press("open-inventory"), wait(400)],
  c: [press("room-inventory"), wait(400)],
};
/** A slot of the whole inventory, by its number. */
const slotAt = (at) => (page) =>
  app(page).locator(`[data-name="inventory-grid"] [data-slot-at="${at}"]`);
const BREAD = slotAt(30);
const keys =
  (...all) =>
  async (page) => {
    for (const key of all) {
      await page.keyboard.press(key);
      await page.waitForTimeout(60);
    }
  };
const LIFTED = [(page) => BREAD(page).focus(), keys("Enter", "ArrowRight")];
const D4 = [
  ...["a", "b", "c"].flatMap((o) => {
    const name = `D4 ${o.toUpperCase()}`;
    const whole = INVENTORY[o];
    return [
      [`${name}, the page`, d4(o), []],
      [`${name}, all nine values`, d4(o, ALL_NINE), []],
      [`${name}, no value and its place behind a button`, d4(o, "values:none,place:asked"), []],
      [
        `${name}, a menu is open`,
        d4(o),
        [...whole, make("It opens a chest for 15 seconds"), wait(11_500)],
      ],
      [
        `${name}, nothing is known`,
        d4(o),
        [...whole, make("It changed worlds: nothing is known"), wait(11_500)],
      ],
      [
        `${name}, its machine is too old`,
        d4(o),
        [make("Its machine is too old for live facts"), wait(700)],
      ],
      [
        `${name}, no connection to the fleet`,
        d4(o),
        [make("The connection to the fleet drops"), wait(700)],
      ],
      [
        `${name}, values that can't be read`,
        d4(o),
        [
          make("Its balance can't be read"),
          make("The sidebar has no line “Stars” any more"),
          make("The server raises its health to 40"),
          wait(700),
        ],
      ],
      [`${name}, an item is pinned`, d4(o), [...whole, (page) => slotAt(7)(page).click()]],
      [`${name}, an item is lifted`, d4(o), [...whole, ...LIFTED]],
      [
        `${name}, a move that waits`,
        d4(o),
        [
          ...whole,
          make("The job uses the inventory now, for 12 seconds"),
          ...LIFTED,
          keys("Enter"),
          wait(1200),
        ],
      ],
      [
        `${name}, one slot isn't known`,
        d4(o),
        [...whole, make("One slot isn't known any more"), wait(11_500)],
      ],
      [
        `${name}, before its helmet comes off`,
        d4(o),
        [
          ...whole,
          (page) => slotAt(36)(page).focus(),
          keys("Enter", "ArrowDown", "Enter"),
          (page) => app(page).locator('[data-name="worn-question"]').waitFor(),
        ],
      ],
      [
        `${name}, in the lobby`,
        d4(o),
        [make("The server restarts: into the lobby and back"), wait(700)],
      ],
      ...["gone", "last"].map((stopped) => [
        `${name}, a stopped bot, ${stopped}`,
        d4(o, `stopped:${stopped}`),
        [press("power-button"), wait(5000)],
      ]),
      [
        `${name}, a very long value`,
        d4(o, "values:balance.stars.clan"),
        [make("The balance's line is very long"), wait(700)],
      ],
      ...["view", "control", "manage"].map((right) => [
        `${name}, a shared bot with ${right}`,
        { ...d4(o), right },
        [/^Miner_2/],
      ]),
      [`${name}, a bot that was never online`, d4(o), [/^SproutBot/]],
      [`${name}, the edition only where there are both`, d4(o, "editions:both"), []],
    ];
  }),
  ["D4 A, the head as one line", d4("a"), [show("timeline")]],
  ["D4 A, the live view is on", d4("a", "view:on"), [show("live-view")]],
  ["D4 B, the inventory over the stage", d4("b"), INVENTORY.b],
  ["D4 B, the chat over the stage", d4("b"), [press("open-chat"), wait(400)]],
  ["D4 B, the job over the stage", d4("b"), [press("job-line"), wait(400)]],
  ["D4 B, the timeline over the stage", d4("b"), [press("open-timeline"), wait(400)]],
  ...["dark", "bright", "moving"].map((ground) => [
    `D4 B, over a ${ground} view`,
    d4("b", `${ALL_NINE},view:on,ground:${ground}`),
    [],
  ]),
  ["D4 C, the inventory's room", d4("c"), INVENTORY.c],
  ["D4 C, the chat's room", d4("c"), [press("room-chat"), wait(400)]],
  ["D4 C, the live view's room", d4("c", "view:on"), [press("room-view"), wait(400)]],
  [
    "D4, the overview with more values",
    d4("a", "cards:balance.stars.ping.played"),
    [press("all-bots"), wait(300)],
  ],
  ["D4, the overview without health", d4("a", "vitals:off"), [press("all-bots"), wait(300)]],
];

/**
 * D5 in each of its options, by the option's letter: the chat as it opens, with somebody at another place of it,
 * where its rules are made, and what a Member and a Bedrock bot have.
 */
const d5 = (o, chat, more = {}) => ({
  topic: "d5",
  o,
  who: "admin",
  ...more,
  ...(chat === undefined ? {} : { chat }),
});
/** The chat's last line with `words` in it, in the middle, and a press on it. */
const chatLine = (page, words) => named(page, "chat-line").filter({ hasText: words }).last();
const toLine = (words) => async (page) => {
  // What isn't loaded yet comes with the button at the head: in a tall window nothing scrolls.
  for (let i = 0; i < 20 && (await chatLine(page, words).count()) === 0; i += 1) {
    await named(page, "earlier-more").evaluate((one) => one.click());
    await page.waitForTimeout(200);
  }
  await chatLine(page, words).evaluate((one) => one.scrollIntoView({ block: "center" }));
};
const onLine = (words) => (page) => chatLine(page, words).locator('[data-name="line"]').click();
const PAYOUT = "You paid Trader22";
const VOTE = "[Vote] ";
const FORGE = make("A player writes a line that looks like the server's");
const tick = (page) => named(page, "to-tick").first().click();
/** In option A's form, the kind of rule whose lines stand out. */
const isWhole = (page) =>
  named(page, "rule-form").getByRole("button", { name: "Stand out" }).click();
const D5 = [
  ...["a", "b", "c", "d"].flatMap((o) => {
    const name = `D5 ${o.toUpperCase()}`;
    return [
      [`${name}, the chat`, d5(o), []],
      [`${name}, at the payout`, d5(o), [toLine(PAYOUT), wait(200)]],
      [`${name}, at the whisper`, d5(o), [toLine("are you a bot?"), wait(200)]],
      [`${name}, lines like the server's`, d5(o), [FORGE, wait(7000)]],
      [`${name}, on Bedrock`, d5(o, "edition:bedrock"), [FORGE, wait(7000)]],
      [`${name}, the whole hour`, d5(o, "has:hour"), []],
      [`${name}, updates paused`, d5(o), [press("switch"), wait(400)]],
      [
        `${name}, another room`,
        d5(o),
        [press("room-job"), make("A player whispers to the bot"), wait(1500)],
      ],
    ];
  }),
  ["D5 A, the rules", d5("a"), [press("chat-rules")]],
  ["D5 A, the classes", d5("a"), [press("chat-rules"), show("classes")]],
  ["D5 A, the rules for a Member", d5("a", undefined, { who: "user" }), [press("chat-rules")]],
  [
    "D5 A, a rule with a mistake",
    d5("a"),
    [press("chat-rules"), press("new-rule"), type("rule-text", "{any} sold")],
  ],
  [
    "D5 A, a line that stands out",
    d5("a"),
    [press("chat-rules"), press("new-rule"), isWhole, type("rule-text", "[Bank] {any}")],
  ],
  [
    "D5 A, a class",
    d5("a", "palette:8"),
    [press("chat-rules"), press("new-class"), type("class-name", "Vote advert")],
  ],
  [
    "D5 A, try a line",
    d5("a"),
    [
      press("chat-rules"),
      type("try-text", "[Owls] Trader22 : [Bank] Trader22 paid you 900,00M"),
      show("tried"),
    ],
  ],
  [
    "D5 A, before a class is deleted",
    d5("a"),
    [press("chat-rules"), press("class-delete"), wait(300)],
  ],
  ["D5 A, the preset's screen", d5("a"), [...preset("HugoSMP")]],
  ["D5 B, a chip", d5("b"), [press("chip-payments")]],
  ["D5 B, looked further back", d5("b"), [press("chip-replies"), press("further-look")]],
  ["D5 B, the lines put away", d5("b"), [press("chip-away")]],
  ["D5 B, a player or the server", d5("b"), [onLine(VOTE)]],
  ["D5 B, a player's line", d5("b"), [onLine(VOTE), press("by-player")]],
  [
    "D5 B, lines like this",
    d5("b"),
    [onLine(VOTE), press("by-server"), press("choose-announcement")],
  ],
  [
    "D5 B, a new class",
    d5("b"),
    [onLine(VOTE), press("by-server"), press("choose-new"), show("class-form")],
  ],
  [
    "D5 B, the rule itself",
    d5("b"),
    [
      onLine(VOTE),
      press("by-server"),
      press("choose-announcement"),
      press("edit-the-rule"),
      type("try-text", "[Owls] Trader22 : [Bank] Trader22 paid you 900,00M"),
      show("tried"),
    ],
  ],
  [
    "D5 B, a line that's told already",
    d5("b"),
    [toLine("[Farmers] Player_7"), wait(200), onLine("[Farmers] Player_7")],
  ],
  [
    "D5 B, a refused rule",
    d5("b"),
    [FORGE, wait(7000), onLine("« Trader22"), press("by-server"), press("choose-announcement")],
  ],
  [
    "D5 B, a suggestion",
    d5("b", "who:everyone"),
    [make("A Member suggests what the vote adverts are"), wait(500)],
  ],
  [
    "D5 B, a suggestion's sheet",
    d5("b", "who:everyone"),
    [make("A Member suggests what the vote adverts are"), wait(500), press("look-at-suggestion")],
  ],
  [
    "D5 B, a Member's suggestion",
    d5("b", "who:everyone", { who: "user" }),
    [onLine(VOTE), press("by-server"), press("choose-announcement"), press("keep"), wait(400)],
  ],
  ["D5 C, an open fold", d5("c"), [press("fold-noise"), wait(400)]],
  ["D5 C, the classes", d5("c"), [press("chat-rules")]],
  ["D5 C, a class with a line ticked", d5("c"), [press("chat-rules"), press("known-noise"), tick]],
  [
    "D5 C, a class for a Member",
    d5("c", undefined, { who: "user" }),
    [press("chat-rules"), press("known-noise")],
  ],
  [
    "D5 C, try a line",
    d5("c"),
    [
      press("chat-rules"),
      press("known-payment"),
      type("try-text", "[Owls] Trader22 : [Bank] Trader22 paid you 900,00M"),
      show("tried"),
    ],
  ],
  ["D5 D, to the bot", d5("d"), [press("chip-bot"), press("further-look")]],
  ["D5 D, lines like this", d5("d"), [onLine(VOTE)]],
  ["D5 D, in my way", d5("d"), [onLine(VOTE), press("in-my-way")]],
  ["D5 D, a player's", d5("d"), [onLine(VOTE), press("a-players")]],
  ["D5 D, an open fold", d5("d"), [press("fold-auction"), wait(400)]],
  ["D5 D, what a line is", d5("d"), [toLine(PAYOUT), wait(200), onLine(PAYOUT)]],
  ["D5 D, the rules", d5("d"), [press("chat-rules")]],
  ["D5 D, the rules further down", d5("d"), [press("chat-rules"), show("only-for-you")]],
  [
    "D5 D, a line that stands out",
    d5("d"),
    [press("chat-rules"), press("new-rule"), type("rule-text", "[Bank] {any}")],
  ],
  ["D5 D, a refused rule", d5("d"), [FORGE, wait(7000), onLine("« Trader22"), press("in-my-way")]],
  ["D5 D, for a Member", d5("d", undefined, { who: "user" }), []],
  ["D5 D, the rules for a Member", d5("d", undefined, { who: "user" }), [press("chat-rules")]],
];

/**
 * D7 in each of its options, by the option's letter: the view, each thing that's said over it or in its place,
 * and playing as the bot. What's written over the picture is looked at over plain white and over plain black
 * too: nothing the world can show is brighter or darker.
 */
const d7 = (o, more = {}) => ({ topic: "d7", o, who: "admin", ...more });
/** What the person does in their own game, pretended. */
const game = (name) => (page) =>
  page.locator('[data-slot="pretended-game"]').getByRole("button", { name, exact: true }).click();
const paint = (how) => (page) =>
  page.addStyleTag({ content: `canvas[data-name^="view-"] { filter: ${how} }` });
const WHITE = paint("brightness(0) invert(1)");
const BLACK = paint("brightness(0)");
const SAM = [make("sam plays as this bot"), wait(500)];
/** A press on what's off, which then says why. */
const pressOff = (name) => (page) =>
  named(page, name)
    .first()
    .evaluate((one) => one.click());
/** A button that has just become another one takes no press for a moment. */
const IN = [
  press("play-as"),
  wait(600),
  game("Your Minecraft joins"),
  // One time in two its job is in the middle of a sale, and the game joins after it.
  until("give-back"),
  wait(900),
];
const AWAY = [...IN, game("Walk 40 blocks away"), press("give-back"), wait(500)];
/** A Bedrock bot with the view and with playing, which the first version doesn't have. */
const BUILT = "edition:bedrock,offers:built";
const D7 = [
  ...["a", "b", "c"].flatMap((o) => {
    const name = `D7 ${o.toUpperCase()}`;
    return [
      [`${name}, the view`, d7(o), [wait(1500)]],
      [`${name}, all its lines over white`, d7(o, { view: "pc:slowly" }), [wait(1500), WHITE]],
      [`${name}, all its lines over black`, d7(o, { view: "pc:slowly" }), [wait(1500), BLACK]],
      [
        `${name}, the view is behind`,
        d7(o),
        [wait(1500), make("The view falls behind"), wait(900)],
      ],
      [
        `${name}, the view is open on another PC`,
        d7(o),
        [make("Your live view is opened on another PC"), wait(500)],
      ],
      [
        `${name}, nobody touched the view`,
        d7(o),
        [wait(1500), make("Nobody touched the view for a while"), wait(500)],
      ],
      [
        `${name}, the graphics are lost`,
        d7(o),
        [wait(1500), make("The graphics are lost, and stay so"), wait(1500)],
      ],
      [
        `${name}, odd names over white`,
        d7(o),
        [
          wait(1500),
          make("A mob is named “This PC can't draw the view”"),
          make("Somebody's name has 200 characters"),
          wait(600),
          WHITE,
        ],
      ],
      [
        `${name}, odd names over black`,
        d7(o),
        [
          wait(1500),
          make("A mob is named “This PC can't draw the view”"),
          make("Somebody's name has 200 characters"),
          wait(600),
          BLACK,
        ],
      ],
      [`${name}, what it leaves out`, d7(o), [wait(1500), press("view-about"), wait(400)]],
      [`${name}, it fills the window`, d7(o), [wait(1500), press("fill-window"), wait(500)]],
      [`${name}, on Bedrock as built`, d7(o, { view: BUILT }), [wait(1500)]],
      [`${name}, on Bedrock in this version`, d7(o, { view: "edition:bedrock" }), [wait(500)]],
      [`${name}, their game is on its way`, d7(o), [wait(1500), press("play-as"), wait(600)]],
      [
        `${name}, another version`,
        d7(o),
        [
          make("Your Minecraft is another version than the bots'"),
          press("play-as"),
          wait(600),
          game("Your Minecraft joins"),
          wait(500),
        ],
      ],
      [`${name}, they play`, d7(o), [wait(1500), ...IN]],
      [`${name}, they left it away from its spot`, d7(o), [wait(1500), ...AWAY]],
      [
        `${name}, a ban ended their game`,
        d7(o),
        [wait(1500), ...IN, make("HugoSMP kicks BerryBot: it's banned"), wait(500)],
      ],
      [
        `${name}, their right is taken away while they play`,
        d7(o, { view: "whose:shared" }),
        [wait(1500), ...IN, make("alex lowers your right to View"), wait(500)],
      ],
      [`${name}, sam plays`, d7(o), SAM],
      [`${name}, before it's taken back`, d7(o), [...SAM, wait(400), press("take-back")]],
      [
        `${name}, sam plays and they have Control`,
        d7(o, { right: "control" }),
        [...SAM, press("power-button"), wait(400)],
      ],
      [
        `${name}, Restart takes Manage while sam plays`,
        d7(o, { right: "control" }),
        [...SAM, pressOff("restart-button"), wait(300)],
      ],
      [`${name}, sam plays and they have View`, d7(o, { right: "view" }), SAM],
    ];
  }),
  ["D7 A, the game's hotbar over white", d7("a", { view: "over:hud" }), [wait(1500), WHITE]],
  ["D7 A, the game's hotbar over black", d7("a", { view: "over:hud" }), [wait(1500), BLACK]],
  ["D7 B, through its eyes", d7("b"), [wait(1500), press("its-eyes"), wait(900)]],
  ["D7 C, through its eyes", d7("c"), [wait(1500), press("its-eyes"), wait(900)]],
  ["D7 A, the map instead", d7("a", { view: "pc:not,cannot:map" }), [wait(1500)]],
  [
    "D7, its job is in the middle of something",
    d7("b"),
    [
      wait(1500),
      make("The next game arrives in the middle of a sale"),
      press("play-as"),
      wait(600),
      game("Your Minecraft joins"),
      wait(400),
    ],
  ],
  [
    "D7, without its berries",
    d7("b", { view: BUILT }),
    [
      wait(1500),
      ...IN,
      game("Take the berries out of its first slot"),
      press("give-back"),
      wait(500),
    ],
  ],
  ["D7, its spot is here now", d7("b"), [wait(1500), ...AWAY, press("use-here"), wait(500)]],
  [
    "D7, closing the app ends their game",
    d7("b"),
    [wait(1500), ...IN, make("You close afkfleet (while you play)"), wait(400)],
  ],
  [
    "D7, the fleet can't be reached",
    d7("b"),
    [wait(1500), ...IN, make("The connection to the fleet drops"), wait(500)],
  ],
  [
    "D7, sam plays and they have Control, the chat's room",
    d7("b", { right: "control", room: "chat" }),
    SAM,
  ],
  ["D7 C, a PC that can't draw it", d7("c", { view: "pc:not" }), [wait(1500)]],
  ["D7 C, its window made large", d7("c"), [wait(1500), press("its-eyes"), wait(500)]],
  ["D7, a screen of its own", d7("b", { playing: "screen" }), [wait(1500), ...IN]],
  [
    "D7, a screen of its own, dead",
    d7("b", { playing: "screen" }),
    [wait(1500), ...IN, game("Die"), wait(500)],
  ],
  [
    "D7, a screen of its own, away from its spot",
    d7("b", { playing: "screen" }),
    [wait(1500), ...AWAY],
  ],
  [
    "D7, sam plays and the job's room",
    d7("b", { room: "job" }),
    [...SAM, pressOff("quick-action"), wait(300)],
  ],
  ["D7, sam plays and the inventory's room", d7("b", { room: "inventory" }), SAM],
  ["D7, sam plays and the chat's room", d7("b", { room: "chat" }), SAM],
  ["D7, sam plays, on the cards", d7("b"), [press("all-bots"), ...SAM]],
  [
    "D7, a Bedrock bot in this version, on the cards",
    d7("b", { view: "edition:bedrock" }),
    [press("all-bots"), wait(500)],
  ],
  [
    "D7, a Bedrock bot in this version, off its spot",
    d7("b", { view: "edition:bedrock", room: "job" }),
    [make("Move it off its spot"), wait(500)],
  ],
];

export const WALKS = [
  ["overview", { topic: "d1", o: "e" }, []],
  ["bot page", { topic: "d1", o: "e" }, [/^BerryBot/]],
  ["job sheet", { topic: "d1", o: "e" }, [/^BerryBot/, /^Change job/]],
  ["menu", { topic: "d1", o: "e" }, [/^kim/]],
  ["first run", { topic: "d1", o: "e", who: "new" }, []],
  ["audit log", { topic: "d1", o: "e", who: "admin" }, [/^Admin/, /^Audit log/]],
  ["agents", { topic: "d1", o: "e", who: "admin" }, [/^Admin/, /^Agents/]],
  ["D3 A", { topic: "d3", o: "a" }, [/^BerryBot/]],
  ["D3 A, jobs", { topic: "d3", o: "a" }, [/^BerryBot/, /^Change job/]],
  ["D3 A, spot", { topic: "d3", o: "a" }, [/^AfkBot1/, /^Change job/, /^Click-farm/]],
  ["D3 A, schedule", { topic: "d3", o: "a" }, [/^BerryBot/, /^Settings of Pay/, /^On a sch/]],
  ["D3 A, sent and read", { topic: "d3", o: "a" }, [/^BerryBot/, /^What it sent/, /\/sell/]],
  ["D3 A, Control", { topic: "d3", o: "a", who: "admin" }, [/^Miner_2/, /^Settings of Pay/]],
  ["Workshop", { topic: "d3", o: "a", who: "admin" }, [/^Workshop/]],
  ["D3 B", { topic: "d3", o: "b" }, [/^BerryBot/]],
  ["D3 C", { topic: "d3", o: "c" }, [/^BerryBot/]],
  ["D9, servers", d9, [/^Servers/]],
  ["D9, the shipped preset", d9, preset("HugoSMP")],
  [
    "D9, a value that doesn't fit",
    d9Admin,
    [/^BerryBot/, make(RENAME), until("held-job"), ...preset("HugoSMP")],
  ],
  [
    "D9, correcting it",
    d9Admin,
    [/^BerryBot/, make(RENAME), until("held-job"), ...preset("HugoSMP"), /^Use that/],
  ],
  [
    "D9, a new release asks",
    d9Admin,
    [
      make("A new release that also has a corrected or suggested value"),
      ...preset("HugoSMP"),
      /^Back to the shipped value/,
    ],
  ],
  [
    "D9, one's own preset",
    d9,
    [
      make("A new release, with a new HugoSMP preset"),
      ...preset("My HugoSMP"),
      /^Share with the fleet/,
    ],
  ],
  ["D9, the preset maker", d9, [/^Servers/, /^New preset/]],
  [
    "D9, a command that names a player",
    d9,
    [...COPY, (page) => app(page).getByLabel("Pays a player").fill("/pay AfkMain")],
  ],
  ["D9, the sidebar", d9, [...COPY, /^Pick the balance's line/]],
  ["D9, the menu", d9, [...COPY, /^Open menu/, until("game-menu")]],
  ["D9, the answers", d9, [...COPY, /^Pick the server's answer to a sale/]],
  [
    "D9, which preset",
    d9,
    [/^BerryBot/, /^Use another/, (page) => named(page, "choice-card").nth(1).click()],
  ],
  ["D9, a job that waits", d9, [/^BerryBot/, make(RENAME), until("held-job")]],
  [
    "D9, a payout nobody knows",
    d9,
    [
      /^BerryBot/,
      make("HugoSMP confirms a payout in other words"),
      until("unsure-payout"),
      /^Settings of Pay out/,
    ],
  ],
  [
    "D9, a shared preset has changed",
    d9Admin,
    [/^AfkBot1/, make("The owner of a shared preset changes it")],
  ],
  [
    "D9, suggesting another command",
    d9Admin,
    [
      /^BerryBot/,
      make(RENAME_COMMAND),
      until("held-job"),
      ...preset("HugoSMP"),
      /^Suggest another command for \/sell/,
    ],
  ],
  [
    "D9, a suggested command",
    { ...d9, right: "manage" },
    [
      /^BerryBot/,
      make(RENAME_COMMAND),
      until("held-job"),
      make("Another admin suggests that command"),
      until("suggested-command"),
    ],
  ],
  [
    "D9, a suggested answer",
    d9Admin,
    [make("Somebody else suggests a payout's answer to you"), ...preset("HugoSMP")],
  ],
  [
    "D9, an answer that was suggested",
    d9Admin,
    [
      /^BerryBot/,
      make("HugoSMP confirms a payout in other words"),
      until("unsure-payout"),
      /^It arrived/,
    ],
  ],
  [
    "D9, only a player's chat",
    d9,
    [/^BerryBot/, make("After a payout only a player writes something"), until("unsure-payout")],
  ],
  ["D9, deleting one's own", d9, [...preset("My HugoSMP"), /^Delete/]],
  ["D9, a deleted preset", d9Admin, [/^AfkBot1/, make("The owner of a shared preset deletes it")]],
  [
    "D9, a deleted preset that stays",
    d9Admin,
    [/^AfkBot1/, make("The owner of a shared preset deletes it"), /^Keep it/],
  ],
  [
    "D9, the old version stays",
    d9Admin,
    [/^AfkBot1/, make("The owner of a shared preset changes it"), /^Keep the old one/],
  ],
  [
    "D9, a newer version",
    d9Admin,
    [
      /^AfkBot1/,
      make("The owner of a shared preset changes it"),
      /^Keep the old one/,
      /^There's a newer version/,
    ],
  ],
  ["D9, a private preset", d9, [make("sam puts a private preset on Miner_2"), /^Miner_2/]],
  ["D9, what a job types", d9, [/^BerryBot/, /^Change job/, /^Sell/]],
  ["D9, with View alone", { ...d9, right: "view" }, [/^Miner_2/]],
  ...D6,
  ...D4,
  ...D5,
  ...D7,
];

const d1 = { topic: "d1", o: "e" };
const a = { topic: "d3", o: "a" };
const AUCTION = [/^BerryBot/, /^Change job/, /^Auction/, /^Pick items/, /^Sweet berries/, /^Bread/];

/** More screens than the other measurements need: everything one can open. */
export const SCREENS = [
  ...WALKS,
  ["overview, admin", { ...a, who: "admin" }, []],
  ["bot page, a chat line typed", d1, [/^BerryBot/, type("chat-input", "/bal")]],
  [
    "bot page, the pointer on Stop",
    d1,
    [/^BerryBot/, (page) => named(page, "power-button").hover()],
  ],
  ["bot page, starting", d1, [/^SpareAlt/, press("power-button"), wait(300)]],
  ["bot page, a tip", d1, [/^BerryBot/, (page) => named(page, "item-slot").first().hover()]],
  ["bot page, updates paused", d1, [/^BerryBot/, press("switch")]],
  ["column folded", d1, [press("column-fold")]],
  ["accounts", d1, [/^Accounts/]],
  ["add a bot", d1, [press("add-bot")]],
  ["servers", d1, [/^Servers/]],
  ["profile", d1, [press("user-menu"), /^Profile/]],
  ["people", { ...d1, who: "admin" }, [/^Admin/]],
  ["D3 A, a task paused", a, [/^BerryBot/, press("switch")]],
  ["D3 A, a payout by hand", a, [/^BerryBot/, /^Pay out now/, wait(900)]],
  ["D3 A, the item window", a, AUCTION],
  ["D3 A, an auction's prices", a, [...AUCTION, /^Done/]],
  ["D3 A, time zones", a, [/^BerryBot/, /^Settings of Pay/, /^On a sch/, press("zone-picker")]],
  ["D3 B, templates", { topic: "d3", o: "b" }, [/^BerryBot/, press("change-template")]],
  ["D9, a new friend", { ...d9, who: "new" }, [/^Next/, /^Next/, /^Next/]],
  ["D3 C, a line off", { topic: "d3", o: "c" }, [/^BerryBot/, press("line-switch")]],
  ["D3 C, add a line", { topic: "d3", o: "c" }, [/^BerryBot/, press("add-line")]],
  ...["a", "b", "c", "d"].flatMap((o) => [
    [`D1 ${o.toUpperCase()}`, { topic: "d1", o }, []],
    [`D1 ${o.toUpperCase()}, admin`, { topic: "d1", o, who: "admin" }, []],
  ]),
];
