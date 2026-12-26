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

/** D6 for someone new, in one of its options; and for somebody who has bots already. Its waits need the fast clock. */
const d6New = (o, role = "member") => ({
  topic: "d6",
  o,
  who: "new",
  role,
  time: "fast",
});
/** The same with the new first screens. */
const d6First = (o, role) => ({ ...d6New(o, role), first: "new" });
const d6 = (pc = "prism", o = "b") => ({
  topic: "d6",
  o,
  who: "user",
  pc,
  time: "fast",
});
const PASTE = bar("Paste the invitation");
const FILL = make("Fill in this page");
const APPROVED = make("An admin approves your bot");
const REFUSED = make("An admin refuses your bot");
const TO_SIGN_IN = [PASTE, press("connect"), until("make-sign-in")];
const TO_2FA = [...TO_SIGN_IN, FILL, press("make-sign-in"), until("six-digits")];
const TO_CODES = [...TO_2FA, FILL, until("saved-them")];
const TO_NEXT_CODE = [...TO_CODES, press("saved-them"), press("codes-done"), until("six-digits")];
const DOOR = [...TO_NEXT_CODE, FILL];
/** The Owner's: an address, their sign-in, six digits. */
const TO_LOG_IN = [bar("Paste the address"), press("connect"), until("log-in")];
const OWNERS_DOOR = [...TO_LOG_IN, FILL, press("log-in"), until("six-digits"), FILL];
const TO_CODE = [press("get-code")];
const SIGNED_IN = [...TO_CODE, make("You sign in at Microsoft now"), until("plays-on-hugo")];
const TO_JOB = [...SIGNED_IN, press("plays-on-hugo")];
const TO_START = [...TO_JOB, pick("job-choice", "AFK")];
const STARTED = [...TO_START, press("start-it")];
const TO_MINECRAFT = [press("user-menu"), /^Profile$/, press("set-up-minecraft")];
const PRISM = [pick("choice-card", "Prism"), press("next"), press("shortcut-drop"), press("next")];
const SET_UP = [...TO_MINECRAFT, ...PRISM, press("skip-test")];
const BY_HAND = [...TO_MINECRAFT, press("next"), press("next"), press("skip-test")];
const FAILS = (end) => [
  ...TO_MINECRAFT,
  ...PRISM,
  make(end),
  press("test-it"),
  until("test-failed"),
];
const ENDS = (end) => [...DOOR, press("add-first-bot"), ...TO_CODE, make(end), until("link-ended")];

/** E: from the door into the app, with everything left for later. */
const LEFT = [...DOOR, press("finish-later"), until("add-first-bot"), wait(1800)];
const LAST_PAGE = make("Go to the setup's last page");

/** The new first screens, and option E. */
const D6_NEW = [
  ["D6, two ways in", d6First("d"), []],
  ["D6 E, two ways in", d6First("e"), []],
  ["D6, an invitation to paste", d6First("d"), [press("way-invitation")]],
  ["D6, what was found", d6First("d"), [PASTE]],
  ["D6 E, what was found", d6First("e"), [PASTE]],
  [
    "D6, found without a code",
    d6First("d"),
    [make("Paste only the address"), press("has-certificate")],
  ],
  ["D6, found to hide one", d6First("d"), [make("Paste an address that hides another one")]],
  [
    "D6, found with a certificate",
    d6First("d"),
    [make("Paste one of a fleet with its own certificate"), press("choose-certificate")],
  ],
  [
    "D6, found and silent",
    d6First("d"),
    [make("Paste one whose server doesn't answer"), press("connect"), until("no-answer")],
  ],
  ["D6, an address to type", d6First("d", "owner"), [press("way-sign-in"), FILL]],
  [
    "D6, good to see you",
    d6First("d", "owner"),
    [press("way-sign-in"), FILL, press("connect"), until("log-in"), FILL],
  ],
  [
    "D6, saved codes",
    d6First("d"),
    [
      PASTE,
      press("connect"),
      until("make-sign-in"),
      FILL,
      press("make-sign-in"),
      until("six-digits"),
      FILL,
      until("saved-them"),
      press("saved-them"),
    ],
  ],
  ["D6 E, the door", d6New("e"), []],
  ["D6 E, your account", d6New("e"), DOOR],
  ["D6 E, your Minecraft", d6New("e"), [...DOOR, press("next")]],
  ["D6 E, the test", d6New("e"), [...DOOR, press("next"), ...PRISM]],
  [
    "D6 E, it works",
    d6New("e"),
    [...DOOR, press("next"), ...PRISM, press("test-it"), until("it-works")],
  ],
  ["D6 E, how items look", d6New("e"), [...DOOR, press("next"), press("later")]],
  ["D6 E, ready", d6New("e"), [LAST_PAGE]],
  ["D6 E, the welcome", d6New("e"), [LAST_PAGE, press("open-app"), wait(1800)]],
  ["D6 E, a bot to add", d6New("e"), [...LEFT, press("add-first-bot")]],
  [
    "D6 E, the card waits",
    d6New("e"),
    [
      ...LEFT,
      press("add-first-bot"),
      make("You sign in at Microsoft now"),
      until("plays-on-hugo"),
      press("plays-on-hugo"),
      pick("job-choice", "AFK"),
      press("start-it"),
    ],
  ],
  ["D6 E, the card for a user", { topic: "d6", o: "e", who: "user", time: "fast" }, []],
  ["D6 D, a bot more", d6("prism", "d"), [press("add-bot")]],
  ["D6, how it's handled", d6("prism", "d"), [press("nav-accounts"), press("how-handled")]],
];

/** The screens of the first run and of a person's own Minecraft. */
const D6 = [
  ...D6_NEW,
  ["D6, the door", d6New("b"), []],
  ["D6, an invitation pasted", d6New("b"), [PASTE]],
  ["D6, only the address", d6New("b"), [make("Paste only the address")]],
  ["D6, an address that hides one", d6New("b"), [make("Paste an address that hides another one")]],
  [
    "D6, nobody answers",
    d6New("b"),
    [make("Paste one whose server doesn't answer"), press("connect"), until("no-answer")],
  ],
  [
    "D6, a certificate file",
    d6New("b"),
    [PASTE, press("has-certificate"), press("choose-certificate"), show("compared-fingerprint")],
  ],
  [
    "D6, another certificate",
    d6New("b"),
    [
      make("Paste one of a fleet with its own certificate"),
      make("Choose a certificate file that's another one"),
      show("fingerprints-compared"),
    ],
  ],
  ["D6, your sign-in", d6New("b"), [...TO_SIGN_IN, press("make-sign-in")]],
  [
    "D6, a refused invite",
    d6New("b"),
    [
      make("Paste an invitation that's used or too old"),
      press("connect"),
      until("make-sign-in"),
      FILL,
      press("make-sign-in"),
      until("invite-refused"),
    ],
  ],
  ["D6, 2FA", d6New("b"), [...TO_2FA, press("key-as-text")]],
  ["D6, the recovery codes", d6New("b"), TO_CODES],
  ["D6, the next six digits", d6New("b"), TO_NEXT_CODE],
  ["D6, the Owner's door", d6New("a", "owner"), []],
  ["D6, signing in", d6New("a", "owner"), [...TO_LOG_IN, FILL]],
  ["D6, a wrong name", d6New("b"), [...TO_SIGN_IN, press("has-sign-in"), FILL, press("log-in")]],
  ["D6, signing in with six digits", d6New("b", "owner"), OWNERS_DOOR.slice(0, -1)],
  ["D6 A, before the code", d6New("a"), DOOR],
  ["D6 A, the code", d6New("a"), [...DOOR, ...TO_CODE]],
  ["D6 A, where it plays", d6New("a"), [...DOOR, ...SIGNED_IN]],
  ["D6 A, what it does", d6New("a"), [...DOOR, ...TO_JOB]],
  ["D6 A, ready to start", d6New("a"), [...DOOR, ...TO_START]],
  ["D6 A, waiting for an admin", d6New("a"), [...DOOR, ...STARTED]],
  [
    "D6 A, the card that leads back",
    d6New("a"),
    [...DOOR, ...STARTED, press("leave-guide"), until("back-into-guide")],
  ],
  ["D6 A, refused", d6New("a"), [...DOOR, ...STARTED, REFUSED]],
  ["D6 A, your Minecraft", d6New("a", "owner"), [...OWNERS_DOOR, ...STARTED, press("next")]],
  [
    "D6 A, ready",
    d6New("a", "owner"),
    [...OWNERS_DOOR, ...STARTED, press("next"), press("later"), press("later"), until("open-app")],
  ],
  ["D6 B, the list", d6New("b"), DOOR],
  ["D6 B, the list waits", d6New("b"), [...DOOR, /^Add a bot/, ...STARTED]],
  ["D6 C, nothing yet", d6New("c"), DOOR],
  ["D6 C, a bot that waits", d6New("c"), [...DOOR, press("add-first-bot"), ...STARTED]],
  [
    "D6 C, a bot that's refused",
    d6New("c"),
    [...DOOR, press("add-first-bot"), ...STARTED, REFUSED],
  ],
  [
    "D6 C, another server",
    d6New("c", "owner"),
    [...OWNERS_DOOR, press("add-first-bot"), ...SIGNED_IN, press("plays-elsewhere")],
  ],
  ["D6 D, the first bot", d6New("d"), DOOR],
  ["D6 D, the card waits", d6New("d"), [...DOOR, press("add-first-bot"), ...STARTED]],
  [
    "D6 D, after a day",
    d6New("d"),
    [...DOOR, press("add-first-bot"), ...STARTED, bar("Skip a day"), until("copy-reminder")],
  ],
  ["D6 D, refused", d6New("d"), [...DOOR, press("add-first-bot"), ...STARTED, REFUSED]],
  [
    "D6 D, an offer",
    d6New("d"),
    [...DOOR, press("add-first-bot"), ...STARTED, APPROVED, until("no-thanks")],
  ],
  ["D6, linked already", d6New("c"), ENDS("The account is linked already, by somebody else")],
  ["D6, too many bots", d6New("c"), ENDS("Too many bots for a Member")],
  [
    "D6, the wrong account",
    d6New("d"),
    [...DOOR, press("add-first-bot"), ...SIGNED_IN, press("wrong-account")],
  ],
  ["D6, the accounts", d6("prism", "d"), [press("nav-accounts"), press("remove-account")]],
  ["D6, which Minecraft", d6(), TO_MINECRAFT],
  ["D6, which instance", d6(), [...TO_MINECRAFT, pick("choice-card", "Prism"), press("next")]],
  ["D6, by hand", d6("official"), [...TO_MINECRAFT, press("next")]],
  ["D6, the rule by hand", d6("official"), [...TO_MINECRAFT, press("next"), show("here-first")]],
  [
    "D6, a program to choose",
    d6("multimc"),
    [...TO_MINECRAFT, pick("choice-card", "without an installer")],
  ],
  ["D6, before the test", d6(), [...TO_MINECRAFT, ...PRISM]],
  [
    "D6, waiting for the test",
    d6("official"),
    [...TO_MINECRAFT, press("next"), press("next"), press("test-it")],
  ],
  ["D6, the wrong version", d6(), FAILS("Your Minecraft is the wrong version")],
  ["D6, nothing arrived", d6(), FAILS("No Minecraft arrives")],
  ["D6, the port is taken", d6(), FAILS("The port is taken")],
  ["D6, it works", d6(), [...TO_MINECRAFT, ...PRISM, press("test-it"), until("it-works")]],
  ["D6, this PC", d6(), [...SET_UP, show("this-pc")]],
  [
    "D6, a new version",
    d6(),
    [...SET_UP, make("The bots move to a new Minecraft version"), show("this-pc")],
  ],
  [
    "D6, set up for an old version",
    d6(),
    [...SET_UP, make("The bots move to a new Minecraft version"), press("renew-minecraft")],
  ],
  [
    "D6, on its way",
    d6("official", "c"),
    [...BY_HAND, pick("bot-row", "BerryBot"), press("play-as")],
  ],
  [
    "D6, playing failed",
    d6("official", "c"),
    [
      ...BY_HAND,
      pick("bot-row", "BerryBot"),
      make("The port is taken"),
      press("play-as"),
      until("play-failed"),
    ],
  ],
  [
    "D6, playing",
    d6("official", "c"),
    [...BY_HAND, pick("bot-row", "BerryBot"), press("play-as"), until("playing")],
  ],
  [
    "D6, somebody else plays",
    d6("prism", "d"),
    [/^BerryBot/, make("sam plays as this bot"), press("take-back")],
  ],
  [
    "D6, a card says who plays",
    d6("prism", "d"),
    [/^BerryBot/, make("sam plays as this bot"), press("all-bots")],
  ],
  ["D6 C, the pictures offered", d6("modrinth", "c"), [/^BerryBot/, show("inventory")]],
  ["D6, the game's pictures", d6("modrinth", "c"), [/^BerryBot/, press("offer-pictures")]],
  [
    "D6, pictures not found",
    d6("modrinth", "c"),
    [/^BerryBot/, press("offer-pictures"), press("look-here"), until("download")],
  ],
  [
    "D6, pictures found",
    d6("prism", "c"),
    [/^BerryBot/, press("offer-pictures"), press("look-here"), until("done")],
  ],
  ["D6, the invites", { topic: "d6", o: "b", who: "admin" }, [press("nav-admin"), show("invites")]],
  [
    "D6, who an invite is for",
    { topic: "d6", o: "b", who: "admin" },
    [press("nav-admin"), press("invite-someone")],
  ],
  [
    "D6, the invitation's text",
    { topic: "d6", o: "b", who: "admin" },
    [press("nav-admin"), press("invite-someone"), press("make-invitation")],
  ],
];

/** The screens a look is measured on: a name, what to open, and the buttons to press. */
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
