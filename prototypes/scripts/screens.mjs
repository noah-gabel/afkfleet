// Every screen D2's scripts go through: its name, what the address has to say, and the steps to it from the
// first screen. A step is the name of a button, or does something itself.
import { app, named } from "./edge.mjs";

/** Something out of the bar's "Make it happen". */
const make = (what) => async (page) => {
  const menu = page.locator('[data-slot="make-it-happen"]');
  await menu.getByRole("button", { name: "Make it happen" }).click();
  await menu.getByRole("button", { name: what }).click();
};
/** A press on the switch called `name`. */
const flip = (name) => (page) =>
  app(page).getByRole("switch", { name }).filter({ visible: true }).first().click();
const RENAME = "HugoSMP renames its sell menu";
const NEW_VERSION = "A new afkfleet brings a new version of HugoSMP's preset";
/** D9's option `o` for a user, and for an admin. */
const d9 = (o) => ({ topic: "d9", o });
const d9Admin = (o) => ({ topic: "d9", o, who: "admin" });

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
  ["D9, servers", d9("a"), [/^Servers/]],
  ["D9, a preset", d9("a"), [/^Servers/, /^HugoSMP preset/]],
  [
    "D9, switching one on",
    { ...d9("a"), p: "off" },
    [/^Servers/, flip("HugoSMP preset"), /^Not now/, flip("HugoSMP preset")],
  ],
  ["D9, a job that stopped", d9("a"), [/^BerryBot/, make(RENAME)]],
  ["D9 A, servers, admin", d9Admin("a"), [make(RENAME), make(NEW_VERSION), /^Servers/]],
  ["D9 A, details", d9Admin("a"), [/^Servers/, /^Details of HugoSMP/]],
  ["D9 B, its own job", d9Admin("b"), [/^Servers/, /^Details of HugoSMP/, /^Sell, by the/]],
  ["D9 B, no preset", d9Admin("b"), [/^Servers/, /^Details of Example Survival/]],
  ["D9 C, a value that doesn't fit", d9Admin("c"), [make(RENAME), /^Servers/, /^Fix it/]],
  ["D9 C, not saved", d9Admin("c"), [make(RENAME), /^Servers/, /^Fix it/, /^Use that/, /^Save$/]],
  ["D9 C, value by value", d9Admin("c"), [make(NEW_VERSION), /^Servers/, /^Decide/]],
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
  ["D9, a new friend", { ...d9("a"), who: "new", p: "off" }, [/^Next/, /^Next/, /^Next/, /^Next/]],
  ["D9 C, an empty form", d9Admin("c"), [/^Servers/, /^Details of Example Survival/]],
  ["D9 C, as a file", d9Admin("c"), [/^Servers/, /^Details of HugoSMP/, /^Show the file/]],
  ["D3 C, a line off", { topic: "d3", o: "c" }, [/^BerryBot/, press("line-switch")]],
  ["D3 C, add a line", { topic: "d3", o: "c" }, [/^BerryBot/, press("add-line")]],
  ...["a", "b", "c", "d"].flatMap((o) => [
    [`D1 ${o.toUpperCase()}`, { topic: "d1", o }, []],
    [`D1 ${o.toUpperCase()}, admin`, { topic: "d1", o, who: "admin" }, []],
  ]),
];
