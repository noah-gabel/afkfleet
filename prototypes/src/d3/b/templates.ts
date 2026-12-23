// Option B's templates: each declares its settings, and the app draws a form from them. A label is its
// author's, not ours: the two by alex are worded as somebody who writes scripts words things.
import type { Main, Plan, Spot, Tally, Task, TaskKind, When } from "../../shared/world/turnTypes";
import type { FieldValue, TemplateSetup, Values } from "../own";

/** One declared setting. */
export type Field = {
  id: string;
  label: string;
  hint?: string;
  optional?: boolean;
  /** An optional field that's needed after all, unless the field `field` is `value`. */
  neededUnless?: { field: string; value: string };
} & (
  | { type: "items" }
  | { type: "prices" }
  | { type: "position" }
  | { type: "interval" }
  | { type: "number"; unit: string; min: number; max: number }
  | { type: "player" }
  | { type: "amount" }
  | { type: "switch" }
  | { type: "choice"; values: readonly { value: string; label: string }[] }
);

/** A number the template counts, under the key its plan uses. */
export interface DeclaredCounter {
  label: string;
  key: string;
  /** What's counted, or when the task comes next. */
  of: keyof Tally | "next";
}

export interface Template {
  id: string;
  name: string;
  about: string;
  author: "HugoSMP preset" | "afkfleet" | "alex";
  /** What the bot runs all the time, beside it, or once. */
  kind: "main" | "background" | "quick";
  needsPreset: boolean;
  fields: readonly Field[];
  defaults: Values;
  /** Its status line, in its author's words; `{next}` is when it acts next. */
  status: string;
  counters: readonly DeclaredCounter[];
  plan: (values: Values) => { main?: Main; tasks: readonly Task[] };
}

const names = (value: FieldValue | undefined): readonly string[] =>
  Array.isArray(value) ? value : [];
const text = (value: FieldValue | undefined): string => (typeof value === "string" ? value : "");
const number = (value: FieldValue | undefined, fallback: number): number =>
  typeof value === "number" ? value : fallback;
/** A field's prices, by item. */
export function pricesIn(value: FieldValue | undefined): Readonly<Record<string, number>> {
  return typeof value === "object" && value !== null && !Array.isArray(value) && !isSpot(value)
    ? (value as Readonly<Record<string, number>>)
    : {};
}
/** Whether a field's value is a position. */
export function isSpot(value: FieldValue | undefined): value is Spot {
  return typeof value === "object" && value !== null && "x" in value && "z" in value;
}
export { names as itemsIn };

const task = (key: string, kind: TaskKind, when: When, more: Partial<Task> = {}): Task => ({
  key,
  kind,
  when,
  items: [],
  prices: {},
  to: "",
  ...more,
});
const every = (minutes: number): When => ({ at: "every", minutes });
const level = (value: number): When => ({ at: "level", value });
const ASKED: When = { at: "asked" };
/** When a payout goes out: every so often, above an amount, or not until somebody chose. */
const payWhen = (by?: FieldValue, above?: FieldValue, minutes?: FieldValue): When => {
  switch (text(by)) {
    case "every":
      return every(number(minutes, 24 * 60));
    case "above":
      return level(number(above, 10_000_000));
    default:
      return ASKED;
  }
};
const stand = (key: string, moves = false): Main => ({ kind: "stand", key, moves });

export const TEMPLATES: readonly Template[] = [
  {
    id: "sell-items",
    name: "Sell items",
    about: "Stands on its spot and sells what you pick at the shop, again and again.",
    author: "HugoSMP preset",
    kind: "main",
    needsPreset: true,
    fields: [
      { id: "items", label: "Items", type: "items", hint: "Everything else stays with the bot." },
      { id: "every", label: "Every", type: "interval" },
      {
        id: "meanwhile",
        label: "While waiting",
        type: "choice",
        values: [
          { value: "nothing", label: "Nothing" },
          { value: "right", label: "Hold right-click" },
        ],
      },
      { id: "position", label: "Position", type: "position", optional: true },
    ],
    defaults: { items: [], every: 5, meanwhile: "nothing", position: null },
    status: "Waiting, next sale in {next}",
    counters: [
      { label: "Sold today", key: "sell-items", of: "count" },
      { label: "Earned today", key: "sell-items", of: "money" },
    ],
    plan: (values) => ({
      main:
        text(values.meanwhile) === "right"
          ? {
              kind: "click",
              key: "sell-items:hold",
              button: "right",
              everyMs: null,
              holds: null,
            }
          : stand("sell-items:stand"),
      tasks: [
        task("sell-items", "sell", every(number(values.every, 5)), { items: names(values.items) }),
      ],
    }),
  },
  {
    id: "farm-and-sell",
    name: "Farm and sell",
    about: "Holds a mouse button on a farm, sells the harvest, and pays out if you want.",
    author: "HugoSMP preset",
    kind: "main",
    needsPreset: true,
    fields: [
      {
        id: "button",
        label: "Button to hold",
        type: "choice",
        values: [
          { value: "right", label: "Right-click" },
          { value: "left", label: "Left-click" },
        ],
      },
      { id: "items", label: "What to sell", type: "items" },
      { id: "every", label: "Sell every", type: "interval" },
      {
        id: "payout",
        label: "Pay out too",
        type: "choice",
        values: [
          { value: "no", label: "No" },
          { value: "above", label: "Above an amount" },
          { value: "every", label: "By time" },
        ],
      },
      {
        id: "to",
        label: "Pay out to",
        type: "player",
        optional: true,
        neededUnless: { field: "payout", value: "no" },
        hint: "Not with “No”.",
      },
      { id: "above", label: "Pay out above", type: "amount", hint: "Only with “Above an amount”." },
      { id: "payEvery", label: "Pay out every", type: "interval", hint: "Only with “By time”." },
      { id: "position", label: "Position", type: "position", optional: true },
    ],
    defaults: {
      button: "right",
      items: [],
      every: 5,
      payout: "no",
      to: "",
      above: 10_000_000,
      payEvery: 24 * 60,
      position: null,
    },
    status: "Farming, next sale in {next}",
    counters: [
      { label: "Sold today", key: "farm-and-sell", of: "count" },
      { label: "Earned today", key: "farm-and-sell", of: "money" },
      { label: "Paid out today", key: "farm-and-sell:payout", of: "money" },
      { label: "Next payout", key: "farm-and-sell:payout", of: "next" },
    ],
    plan: (values) => ({
      main: {
        kind: "click",
        key: "farm-and-sell:hold",
        button: text(values.button) === "left" ? "left" : "right",
        everyMs: null,
        holds: null,
      },
      tasks: [
        task("farm-and-sell", "sell", every(number(values.every, 5)), {
          items: names(values.items),
        }),
        ...(text(values.payout) !== "no" && text(values.to) !== ""
          ? [
              task(
                "farm-and-sell:payout",
                "payout",
                payWhen(values.payout, values.above, values.payEvery),
                { to: text(values.to) },
              ),
            ]
          : []),
      ],
    }),
  },
  {
    id: "auction-lister",
    name: "Auction lister",
    about: "Puts your items up for auction and lists them again when they're gone.",
    author: "HugoSMP preset",
    kind: "main",
    needsPreset: true,
    fields: [
      { id: "prices", label: "Items and prices", type: "prices", hint: "For up to 64 together." },
      { id: "every", label: "List every", type: "interval" },
    ],
    defaults: { prices: {}, every: 30 },
    status: "Waiting, next listing in {next}",
    counters: [
      { label: "Listed today", key: "auction-lister", of: "count" },
      { label: "Earned today", key: "auction-lister", of: "money" },
    ],
    plan: (values) => {
      const prices = pricesIn(values.prices);
      return {
        main: stand("auction-lister:stand"),
        tasks: [
          task("auction-lister", "auction", every(number(values.every, 30)), {
            items: Object.keys(prices),
            prices,
          }),
        ],
      };
    },
  },
  {
    id: "stay-online",
    name: "Stay online",
    about: "Stands still and does nothing else.",
    author: "afkfleet",
    kind: "main",
    needsPreset: false,
    fields: [
      {
        id: "moves",
        label: "Move a little",
        type: "switch",
        hint: "Every 45 s, on servers that kick who stands still.",
      },
    ],
    defaults: { moves: false },
    status: "Standing still and staying online",
    counters: [],
    plan: (values) => ({ main: stand("stay-online", values.moves === true), tasks: [] }),
  },
  {
    id: "cobble-gen",
    name: "Cobblestone generator",
    about: "Breaks the block at Pos, repeats. Needs a gen built in front.",
    author: "alex",
    kind: "main",
    needsPreset: false,
    fields: [
      { id: "position", label: "Pos", type: "position" },
      { id: "delay", label: "Break delay", type: "number", unit: "ticks", min: 0, max: 40 },
      { id: "slot", label: "Tool slot", type: "number", unit: "0-8", min: 0, max: 8 },
      { id: "dura", label: "Stop at dura", type: "number", unit: "%", min: 1, max: 100 },
    ],
    defaults: { position: null, delay: 4, slot: 0, dura: 5 },
    status: "Gen running",
    counters: [{ label: "Blocks", key: "cobble-gen", of: "count" }],
    plan: () => ({
      main: { kind: "mine", key: "cobble-gen", blocks: [], sparesTool: true },
      tasks: [],
    }),
  },
  {
    id: "mob-grinder",
    name: "Mob grinder",
    about: "Left-clicks on a fixed interval. Sweeping edge recommended.",
    author: "alex",
    kind: "main",
    needsPreset: false,
    fields: [
      { id: "ms", label: "Interval", type: "number", unit: "ms", min: 50, max: 10_000 },
      { id: "slot", label: "Weapon slot", type: "number", unit: "0-8", min: 0, max: 8 },
      { id: "position", label: "Pos", type: "position", optional: true },
    ],
    defaults: { ms: 1_500, slot: 0, position: null },
    status: "Hitting",
    counters: [{ label: "Hits", key: "mob-grinder", of: "times" }],
    plan: (values) => ({
      main: {
        kind: "click",
        key: "mob-grinder",
        button: "left",
        everyMs: number(values.ms, 1_500),
        holds: null,
      },
      tasks: [],
    }),
  },
  {
    id: "pay-out",
    name: "Pay out",
    about: "Sends everything the bot has to one player.",
    author: "HugoSMP preset",
    kind: "background",
    needsPreset: true,
    fields: [
      { id: "to", label: "To", type: "player" },
      {
        id: "when",
        label: "When",
        type: "choice",
        values: [
          { value: "above", label: "Above an amount" },
          { value: "every", label: "By time" },
        ],
      },
      {
        id: "above",
        label: "When it has more than",
        type: "amount",
        hint: "Only with “Above an amount”.",
      },
      { id: "every", label: "Every", type: "interval", hint: "Only with “By time”." },
    ],
    defaults: { to: "", when: "", above: 10_000_000, every: 24 * 60 },
    status: "Paying out",
    counters: [{ label: "Paid out today", key: "pay-out", of: "money" }],
    plan: (values) => ({
      tasks: [
        task("pay-out", "payout", payWhen(values.when, values.above, values.every), {
          to: text(values.to),
        }),
      ],
    }),
  },
  {
    id: "eat",
    name: "Eat",
    about: "Eats food out of its inventory.",
    author: "afkfleet",
    kind: "background",
    needsPreset: false,
    fields: [
      {
        id: "below",
        label: "When hunger is below",
        type: "number",
        unit: "of 20",
        min: 2,
        max: 20,
      },
    ],
    defaults: { below: 14 },
    status: "Eating",
    counters: [{ label: "Eaten today", key: "eat", of: "count" }],
    plan: (values) => ({ tasks: [task("eat", "eat", level(number(values.below, 14)))] }),
  },
  {
    id: "stars-to-spawners",
    name: "Stars to spawners",
    about: "Buys spawners with its stars, 64 for one.",
    author: "HugoSMP preset",
    kind: "background",
    needsPreset: true,
    fields: [{ id: "from", label: "From", type: "number", unit: "stars", min: 64, max: 100_000 }],
    defaults: { from: 64 },
    status: "Buying spawners",
    counters: [{ label: "Spawners today", key: "stars-to-spawners", of: "count" }],
    plan: (values) => ({
      tasks: [task("stars-to-spawners", "stars", level(number(values.from, 64)))],
    }),
  },
  {
    id: "sell-now",
    name: "Sell now",
    about: "Sells what you pick, once.",
    author: "HugoSMP preset",
    kind: "quick",
    needsPreset: true,
    fields: [{ id: "items", label: "Items", type: "items" }],
    defaults: { items: [] },
    status: "Selling",
    counters: [],
    plan: (values) => ({
      tasks: [task("sell-now", "sell", ASKED, { items: names(values.items) })],
    }),
  },
  {
    id: "pay-out-now",
    name: "Pay out now",
    about: "Sends everything the bot has to one player, once.",
    author: "HugoSMP preset",
    kind: "quick",
    needsPreset: true,
    fields: [{ id: "to", label: "To", type: "player" }],
    defaults: { to: "" },
    status: "Paying out",
    counters: [],
    plan: (values) => ({ tasks: [task("pay-out-now", "payout", ASKED, { to: text(values.to) })] }),
  },
  {
    id: "check-balance",
    name: "Check balance",
    about: "Asks the server how much the bot has.",
    author: "HugoSMP preset",
    kind: "quick",
    needsPreset: true,
    fields: [],
    defaults: {},
    status: "Checking",
    counters: [],
    plan: () => ({ tasks: [task("check-balance", "balance", ASKED)] }),
  },
  {
    id: "auction-held",
    name: "Sell the held item at auction",
    about: "Lists what the bot has in its hand.",
    author: "HugoSMP preset",
    kind: "quick",
    needsPreset: true,
    fields: [{ id: "price", label: "Price", type: "amount" }],
    defaults: { price: 50_000 },
    status: "Listing",
    counters: [],
    plan: (values) => ({
      // The price is for whatever it holds, so it stands under every name.
      tasks: [
        task("auction-held", "held", ASKED, { prices: { "*": number(values.price, 50_000) } }),
      ],
    }),
  },
];

/** The template `id`. */
export function templateOf(id: string): Template {
  const found = TEMPLATES.find((one) => one.id === id);
  if (found === undefined) {
    throw new Error(`no template ${id}`);
  }
  return found;
}

/** The values `setup` has for `template`, its defaults where nobody set one. */
export function valuesOf(setup: TemplateSetup, template: Template): Values {
  return { ...template.defaults, ...setup.values[template.id] };
}

/** Whether `field` is empty in a form's `values` though it's needed. */
export function isMissing(field: Field, values: Values): boolean {
  const value = values[field.id];
  const unless = field.neededUnless;
  if (field.optional === true && (unless === undefined || values[unless.field] === unless.value)) {
    return false;
  }
  switch (field.type) {
    case "items":
      return names(value).length === 0;
    case "prices":
      return Object.keys(pricesIn(value)).length === 0;
    case "player":
    case "choice":
      return text(value) === "";
    case "position":
      return value === null || value === undefined;
    default:
      return false;
  }
}

/** What `setup` makes a bot do. */
export function planOfTemplates(setup: TemplateSetup): Plan {
  const parts = (id: string) => {
    const template = templateOf(id);
    return template.plan(valuesOf(setup, template));
  };
  const main = parts(setup.template);
  return {
    main: main.main ?? stand("stay-online"),
    tasks: [
      ...main.tasks,
      ...setup.background.flatMap(({ template, on }) =>
        parts(template).tasks.map((one) => (on ? one : { ...one, when: ASKED })),
      ),
      ...setup.quick.flatMap((id) => parts(id).tasks),
    ],
  };
}

/** A bot that stays online. */
export const PLAIN_TEMPLATES: TemplateSetup = {
  face: "b",
  template: "stay-online",
  background: [],
  quick: ["check-balance"],
  values: {},
};
