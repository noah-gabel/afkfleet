// What's on the Workshop's shelf when the prototype opens, and the jobs that come with afkfleet as something to
// start from. Their scripts are the prototype's own: the real ones are written with the real app.
import { type Control, JOBS } from "../d3/a/declared";
import type { ShippedJobId } from "../shared/world/types";
import type { Action, Made, Message, Says, Shelved, Step } from "./types";

const NOW = { hour: 18, minute: 0, zone: "Europe/Berlin" } as const;
const NO_STEPS = { join: [], online: [], respawn: [] } as const;
export const SAFE = { leash: 8, tool: 2, blocks: [] } as const;

export const EMPTY_SCRIPT = `// What it does when it's in the game.
fn on_join(first) {
    log.info("It begins.");
}
`;
export const EMPTY_TASK = `// What it does when it's its turn.
fn on_run() {
    log.info("It begins.");
    task.done();
}
`;

const plain = {
  settings: [],
  starts: {},
  actions: [],
  tasks: [],
  says: [],
  counts: [],
  wants: "every",
  does: "script",
  steps: NO_STEPS,
  messages: [],
  replies: [],
  signs: [],
  safety: SAFE,
} as const satisfies Partial<Made>;

export const emptyJob = (id: Made["id"]): Made => ({
  ...plain,
  id,
  name: "",
  line: "",
  picture: "Paper",
  script: EMPTY_SCRIPT,
});
export const emptyTask = (id: Made["id"]): Made => ({
  ...plain,
  id,
  name: "",
  line: "",
  picture: "Paper",
  settings: [{ key: "every", label: "Every", kind: "duration", unit: "minutes" }],
  starts: { every: 10 },
  script: EMPTY_TASK,
});

const says = (key: string, text: string, gaps: Says["gaps"] = {}): Says => ({ key, text, gaps });
const said = (key: string, text: string, values: Message["values"] = []): Message => ({
  key,
  text,
  values,
});
const now = (label: string, icon: Action["icon"]): Action => ({
  key: "now",
  label,
  icon,
  runs: { do: "part" },
  off: [{ when: "off-spot" }],
  gives: false,
});
const PAY: Action = {
  key: "pay",
  label: "Pay out now",
  icon: "send",
  runs: { do: "task", id: "payout" },
  off: [],
  gives: true,
};

const SELL = `// Sells your items at the shop, again and again.
fn on_join(first) {
    if settings.meanwhile == "right" {
        mouse.right.hold();
    }
    if settings.when == "every" {
        timer.every(settings.every, "sell");
        status.show("next", #{ time: settings.every });
    } else {
        timer.every(2000, "look");
        status.show("farms");
    }
}

fn on_timer(name) {
    if name == "sell" || (name == "look" && is_full()) {
        sell();
    }
}

fn on_press(key) {
    sell();
}

// Every slot from 9 to 44 holds something.
fn is_full() {
    for n in 9..=44 {
        if inventory.slot(n).empty {
            return false;
        }
    }
    true
}

fn carried() {
    let many = 0;
    for id in settings.items {
        many += inventory.count(id);
    }
    many
}

fn sell() {
    let many = carried();
    if many == 0 {
        log.info("Nothing to sell.");
        return;
    }
    chat.send("sell");
    chat.expect("sold", 10000);
    count.add("sold", many);
    if settings.when == "every" {
        status.show("next", #{ time: settings.every });
    }
}

fn on_chat(key, values) {
    if key == "sold" {
        count.add("earned", values.money);
    }
}
`;

const AUCTION = `// Puts your items up for auction at your prices.
fn on_join(first) {
    if settings.when == "every" {
        timer.every(settings.every, "list");
        status.show("next", #{ time: settings.every });
    } else {
        timer.every(30000, "clock");
        status.show("daily");
    }
}

fn on_timer(name) {
    if name == "list" {
        list();
    } else if name == "clock" {
        let now = clock.local("Europe/Berlin");
        let time = \`\${two(now.hour)}:\${two(now.minute)}\`;
        if time == settings.at && state.last != time {
            list();
        }
        state.last = time;
    }
}

fn on_press(key) {
    list();
}

fn two(n) {
    if n < 10 { \`0\${n}\` } else { \`\${n}\` }
}

// Every item it carries, once each.
fn list() {
    for id in settings.prices.keys() {
        let slot = inventory.find(id);
        if slot != () {
            hotbar.select(1);
            chat.send("list", #{ price: settings.prices[id] });
            count.add("listed", slot.count);
        }
    }
    if settings.when == "every" {
        status.show("next", #{ time: settings.every });
    }
}
`;

const CLICK = `// Clicks what's in front of it.
fn on_join(first) {
    if settings.how == "held" {
        button().hold();
        status.show("holds");
    } else {
        timer.every(settings.everyMs, "click");
        status.show("clicks");
    }
}

fn on_timer(name) {
    button().tap();
    count.add("clicks", 1);
}

fn button() {
    if settings.button == "right" { mouse.right } else { mouse.left }
}
`;

const MINE = `// Mines what's in front of it.
fn on_join(first) {
    timer.every(1000, "look");
    status.show("mines");
}

fn on_timer(name) {
    let tool = bot.held;
    if settings.sparesTool && tool != () && tool.durability < 12 {
        mouse.left.release();
        status.show("spares");
        return;
    }
    let block = bot.looking_at;
    if block == () || !may(block.id) {
        mouse.left.release();
        return;
    }
    mouse.left.hold();
    count.add("mined", 1);
}

// Without a list it takes whatever is there.
fn may(id) {
    settings.blocks.len() == 0 || settings.blocks.contains(id)
}
`;

const PLACE = `// Places blocks in front of it until it has none left.
fn on_join(first) {
    timer.every(settings.everyS, "place");
    status.show("places");
}

fn on_timer(name) {
    if inventory.count(settings.block) == 0 {
        timer.cancel("place");
        status.show("empty");
        return;
    }
    mouse.right.tap();
    count.add("placed", 1);
}
`;

const AFK = `// Stays online and does nothing else.
fn on_join(first) {
    status.show("stands");
}
`;

const PAY_TASKS = ["payout", "eat"] as const;
const OF_OURS: Readonly<
  Record<
    ShippedJobId,
    Pick<
      Made,
      "script" | "picture" | "starts" | "says" | "counts" | "actions" | "messages" | "replies"
    >
  >
> = {
  afk: {
    script: AFK,
    picture: "Torch",
    starts: {},
    says: [says("stands", "Stands still")],
    counts: [],
    actions: [],
    messages: [],
    replies: [],
  },
  sell: {
    script: SELL,
    picture: "Sweet berries",
    starts: { spot: null, items: ["Sweet berries"], when: "full", every: 5, meanwhile: "right" },
    says: [
      says("farms", "Farms until it's full"),
      says("next", "Sells next in {time}", { time: "down" }),
    ],
    counts: [
      { key: "sold", label: "Sold today", is: "count" },
      { key: "earned", label: "Earned today", is: "money" },
    ],
    actions: [now("Sell now", "coins"), PAY],
    messages: [said("sell", "/sell all")],
    replies: [
      {
        key: "sold",
        text: "You sold {many} items for {money}",
        always: false,
        captures: [
          { name: "many", is: "whole", mark: ".", from: 1, to: 100_000, words: [] },
          { name: "money", is: "amount", mark: ".", from: 0, to: 1_000_000_000, words: [] },
        ],
      },
    ],
  },
  auction: {
    script: AUCTION,
    picture: "Gold ingot",
    starts: { spot: null, prices: { "Gold ingot": 45_000 }, when: "every", every: 60, at: NOW },
    says: [
      says("next", "Lists next in {time}", { time: "down" }),
      says("daily", "Lists once a day"),
    ],
    counts: [{ key: "listed", label: "Listed today", is: "count" }],
    actions: [{ ...now("List now", "gavel"), gives: true }, PAY],
    messages: [
      said("list", "/ah sell {price}", [
        {
          name: "price",
          is: "whole",
          from: 1,
          to: 1_000_000_000,
          places: 2,
          words: [],
          setting: "",
        },
      ]),
    ],
    replies: [],
  },
  click: {
    script: CLICK,
    picture: "Iron axe",
    starts: { spot: null, button: "right", how: "held", everyMs: 1_500 },
    says: [says("holds", "Holds the button down"), says("clicks", "Clicks again and again")],
    counts: [{ key: "clicks", label: "Clicks today", is: "count" }],
    actions: [],
    messages: [],
    replies: [],
  },
  mine: {
    script: MINE,
    picture: "Diamond pickaxe",
    starts: { spot: null, blocks: ["Stone"], sparesTool: true },
    says: [
      says("mines", "Mines what's in front of it"),
      says("spares", "Stopped: its tool is nearly used up"),
    ],
    counts: [{ key: "mined", label: "Mined today", is: "count" }],
    actions: [],
    messages: [],
    replies: [],
  },
  place: {
    script: PLACE,
    picture: "Stone",
    starts: { spot: null, block: "Stone", everyS: 2 },
    says: [says("places", "Places blocks"), says("empty", "Has none left to place")],
    counts: [{ key: "placed", label: "Placed today", is: "count" }],
    actions: [],
    messages: [],
    replies: [],
  },
};

/** One of our jobs, as something to start from. */
export function fromOurs(from: ShippedJobId, id: Made["id"]): Made {
  const job = JOBS.find((one) => one.id === from);
  const ours = OF_OURS[from];
  return {
    ...plain,
    ...ours,
    id,
    name: job?.name ?? "",
    line: job?.line ?? "",
    settings: job?.settings ?? [],
    tasks: from === "sell" || from === "auction" ? PAY_TASKS : from === "afk" ? [] : ["eat"],
    does: "script",
    safety: from === "mine" ? { ...SAFE, blocks: ["Stone"] } : SAFE,
  };
}

const COLLECT = `// Collect stars: asks the star vendor for what's ready, again and again.
fn on_join(first) {
    timer.after(5000, "round");
    status.show("next", #{ time: 5000 });
}

fn on_timer(name) {
    if name == "round" {
        round();
    }
}

fn on_press(key) {
    round();
}

// One round, and the next one after the time that was set.
fn round() {
    chat.send("collect");
    chat.expect("got", 10000);
    timer.after(settings.every, "round");
    status.show("next", #{ time: settings.every });
}

fn on_chat(key, values) {
    if key == "got" {
        count.add("stars", values.many);
        log.info(\`Got \${values.many} stars\`);
    }
}
`;

const SIGN = `// Shop sign: writes the price on the sign in front of it.
fn on_join(first) {
    timer.every(600000, "write");
    status.show("waits");
}

fn on_timer(name) {
    mouse.right.tap();
}

fn on_sign_open() {
    sign.write("price", #{ price: settings.price });
    count.add("signs", 1);
}
`;

const JUNK = `// Drop junk: throws away what you chose, and nothing else.
fn on_run() {
    inventory.open();
}

fn on_menu_open() {
    for n in menu.player {
        let slot = menu.slot(n);
        if !slot.empty && settings.items.contains(slot.id) {
            menu.drop_stack(slot);
            count.add("dropped", slot.count);
            return;
        }
    }
    menu.close();
    task.done();
}

// One stack at a time: the next one once this one is gone.
fn on_click(result) {
    on_menu_open();
}
`;

const every = (label: string): Control => ({
  key: "every",
  label,
  kind: "duration",
  unit: "minutes",
});
const step = (id: number, does: Step["does"], more: Partial<Step> = {}): Step => ({
  id,
  does,
  yaw: 30,
  pitch: 10,
  on: true,
  slot: 1,
  text: "",
  every: 60,
  more: 30,
  chance: 100,
  ...more,
});
export const newStep = step;

export const COLLECT_STARS = "job:collect-stars";
export const SHOP_SIGN = "job:shop-sign";
const DROP_JUNK = "task:drop-junk";

const shelved = (made: Made, more: Partial<Shelved>): Shelved => ({
  now: made,
  before: null,
  draft: null,
  by: "alex",
  isShared: true,
  isNew: false,
  saved: "yesterday",
  tried: null,
  ranOn: { java: false, bedrock: false },
  clash: null,
  ...more,
});

const collect: Made = {
  ...plain,
  id: COLLECT_STARS,
  name: "Collect stars",
  line: "Fetches what the star vendor has for you.",
  picture: "Star shard",
  settings: [
    { key: "spot", label: "The block", kind: "spot", block: true },
    every("One round every"),
  ],
  starts: { spot: null, every: 30 },
  actions: [now("Collect now", "star")],
  tasks: ["eat", DROP_JUNK],
  says: [says("next", "Next round in {time}", { time: "down" })],
  counts: [{ key: "stars", label: "Stars today", is: "count" }],
  script: COLLECT,
  messages: [said("collect", "/stars claim")],
  replies: [
    {
      key: "got",
      text: "You collected {many} stars",
      always: false,
      captures: [{ name: "many", is: "whole", mark: ".", from: 1, to: 64, words: [] }],
    },
  ],
};

/** The shelf at the start, the jobs first. */
export const FIRST: readonly Shelved[] = [
  shelved(collect, {
    before: {
      ...collect,
      settings: [collect.settings[0] as Control],
      script: COLLECT.replaceAll("settings.every", "1800000"),
    },
    tried: { bot: "AfkBot1", isGood: true, of: "" },
    ranOn: { java: true, bedrock: false },
  }),
  shelved(
    {
      ...plain,
      id: SHOP_SIGN,
      name: "Shop sign",
      line: "Writes your price on the sign of your shop.",
      picture: "Oak planks",
      settings: [
        { key: "spot", label: "The block", kind: "spot", block: true },
        { key: "price", label: "The price on it", kind: "amount" },
      ],
      starts: { spot: null, price: 5_000 },
      tasks: ["eat"],
      says: [says("waits", "Looks every 10 minutes whether the price is right")],
      counts: [{ key: "signs", label: "Signs written today", is: "count" }],
      script: SIGN,
      signs: [
        {
          key: "price",
          lines: ["[Shop]", "{price}", "", ""],
          values: [
            {
              name: "price",
              is: "whole",
              from: 1,
              to: 1_000_000_000,
              places: 2,
              words: [],
              setting: "",
            },
          ],
        },
      ],
    },
    { by: "sam", saved: "4 days ago", ranOn: { java: true, bedrock: false } },
  ),
  shelved(
    {
      ...plain,
      id: "job:looks-alive",
      name: "Looks alive",
      line: "Stays online, and looks around and jumps now and then.",
      picture: "Torch",
      does: "steps",
      script: EMPTY_SCRIPT,
      steps: {
        join: [step(1, "slot")],
        online: [
          step(2, "look-around", { every: 40, more: 60 }),
          step(3, "jump", { every: 90, more: 120, chance: 60 }),
        ],
        respawn: [],
      },
    },
    { isShared: false, saved: "last week" },
  ),
  // kim, a Member, made it before only Admins and the Owner made jobs.
  shelved(
    {
      ...plain,
      id: "job:look-around",
      name: "Look around",
      line: "Stays online, and looks around now and then.",
      picture: "Torch",
      does: "steps",
      script: EMPTY_SCRIPT,
      steps: {
        join: [],
        online: [step(1, "look-around", { every: 60, more: 60 })],
        respawn: [],
      },
    },
    { by: "kim", isShared: false, saved: "last week" },
  ),
  shelved(
    {
      ...plain,
      id: DROP_JUNK,
      name: "Drop junk",
      line: "Throws away what you chose, and nothing else.",
      picture: "Rotten flesh",
      settings: [
        {
          key: "items",
          label: "What it throws away",
          kind: "item",
          asks: "What may it throw away?",
          many: true,
          blocks: false,
          needed: true,
          gives: true,
        },
        every("Every"),
      ],
      starts: { items: ["Rotten flesh"], every: 10 },
      counts: [{ key: "dropped", label: "Thrown away today", is: "count" }],
      script: JUNK,
    },
    {
      saved: "3 days ago",
      tried: { bot: "AfkBot1", isGood: true, of: "" },
      ranOn: { java: true, bedrock: false },
    },
  ),
];
