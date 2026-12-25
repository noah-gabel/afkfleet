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
];

const press =
  (name, nth = 0) =>
  (page) =>
    named(page, name).nth(nth).click();
const type = (name, text) => (page) => named(page, name).first().fill(text);
const wait = (ms) => (page) => page.waitForTimeout(ms);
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
