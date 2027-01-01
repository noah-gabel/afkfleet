// Plays what an admin made against a made-up server, for the prototype alone: every hook runs as the app would
// run it, with a clock of its own, so "Try it" shows what the script really does and a mistake stops it at its
// line. The same script and the same presses always play the same.
import { amount } from "../../shared/format";
import { type Gap, isTask, type Made, type Message, type Values } from "../types";
import { type Block, type Expr, type Mistake, type Program, read } from "./parse";

export type MomentKind =
  | "sent"
  | "not-sent"
  | "waits"
  | "no-reply"
  | "read"
  | "log"
  | "click"
  | "did"
  | "refused"
  | "broke"
  | "done";
/** A line of the log. */
export interface Moment {
  /** In seconds since it began. */
  at: number;
  kind: MomentKind;
  text: string;
}
export interface Shown {
  at: number;
  key: string;
  values: Readonly<Record<string, unknown>>;
}
export interface Played {
  moments: readonly Moment[];
  shown: readonly Shown[];
  counts: readonly { at: number; key: string; sum: number }[];
  /** What stopped it, at its line, and in which part. */
  broke: (Mistake & { at: number; part: string }) | null;
  /** How far it was played, in seconds. */
  until: number;
}

/** How many steps one part may take, as the app's own limit holds a loop that never ends. */
const MOST_STEPS = 40_000;
const MOST_MOMENTS = 700;
const MOST_COUNTS = 8_000;
/** What two of the examples trade with, so that they have something to do. */
const POTION = "minecraft:turtle_master";

class Stop extends Error {
  readonly at: Expr | null;
  constructor(message: string, at: Expr | null = null) {
    super(message);
    this.at = at;
  }
}
class Leave {
  readonly how: "return" | "break" | "continue";
  readonly value: unknown;
  constructor(how: "return" | "break" | "continue", value: unknown = null) {
    this.how = how;
    this.value = value;
  }
}

type Dict = Record<string, unknown>;
const isDict = (one: unknown): one is Dict =>
  typeof one === "object" && one !== null && !Array.isArray(one);

/** An item's ID in the game, by its name here. */
export const idOf = (name: string): string =>
  `minecraft:${name.toLowerCase().replaceAll(" ", "_")}`;
const nameOf = (id: string): string => {
  const words = id.replace("minecraft:", "").replaceAll("_", " ");
  return words.charAt(0).toUpperCase() + words.slice(1);
};

/** How a setting's value reaches the script: an item as its ID, a time span in milliseconds. */
export function valueFor(made: Made, given: Values, key: string): unknown {
  const control = made.settings.find((one) => one.key === key);
  const value = given[key] ?? made.starts[key] ?? null;
  switch (control?.kind) {
    case "item":
      return Array.isArray(value)
        ? value.map((one) => idOf(String(one)))
        : value === null
          ? null
          : idOf(String(value));
    case "price":
      return Object.fromEntries(
        Object.entries((value ?? {}) as Dict).map(([name, price]) => [idOf(name), price]),
      );
    case "duration":
      return Number(value) * { minutes: 60_000, seconds: 1_000, ms: 1 }[control.unit];
    case "time": {
      const at = (isDict(value) && "at" in value ? value.at : value) as {
        hour: number;
        minute: number;
      };
      return `${String(at?.hour ?? 0).padStart(2, "0")}:${String(at?.minute ?? 0).padStart(2, "0")}`;
    }
    default:
      return value;
  }
}

/** `text` with its `{gaps}` filled. */
export const filled = (text: string, values: Readonly<Record<string, unknown>>): string =>
  text.replace(/\{(\w+)\}/g, (whole, name: string) =>
    name in values ? String(values[name]) : whole,
  );

/** What a gap shows, `since` seconds after it was said. */
export function gapWords(is: Gap | undefined, value: unknown, since: number): string {
  switch (is) {
    case "money":
      return amount(Math.round(Number(value)));
    case "item":
      return nameOf(String(value)).toLowerCase();
    case "down": {
      const left = Math.max(0, Math.ceil(Number(value) / 1_000 - since));
      return `${Math.floor(left / 60)}:${String(left % 60).padStart(2, "0")}`;
    }
    default:
      return String(value);
  }
}

interface Due {
  at: number;
  hook: string;
  args: readonly unknown[];
  /** A timer's name, and how often it comes again. */
  timer?: string;
  every?: number;
}

export function play(
  made: Made,
  given: Values,
  {
    seconds,
    presses = [],
    silent = false,
  }: {
    seconds: number;
    presses?: readonly { at: number; key: string }[];
    /** The server answers nothing. */
    silent?: boolean;
  },
): Played {
  const moments: Moment[] = [];
  const shown: Shown[] = [];
  const counts: { at: number; key: string; sum: number }[] = [];
  const got = read(made.script);
  if ("mistake" in got) {
    return { moments, shown, counts, broke: { ...got.mistake, at: 0, part: "" }, until: seconds };
  }
  const { program } = got;
  let now = 0;
  let isOver = false;
  const say = (kind: MomentKind, text: string) => {
    if (moments.length < MOST_MOMENTS) {
      moments.push({ at: now, kind, text });
    }
  };
  let queue: Due[] = [];
  const due = (one: Due) => {
    queue.push(one);
  };
  const has = (hook: string) => program.has(hook);

  // What the bot carries, and what's in front of it.
  const crop = cropOf(made, given);
  const bag: (Dict | null)[] = Array.from({ length: 36 }, (_, at) =>
    at < 3
      ? stack(crop, 64)
      : at === 27
        ? stack("minecraft:iron_axe", 1)
        : at === 28 && made.script.includes(POTION)
          ? { ...stack("minecraft:potion", 1), potion: POTION }
          : null,
  );
  let grownAt = 0;
  let farmed = false;
  const grow = () => {
    const more = farmed ? Math.floor((now - grownAt) / 6) : 0;
    if (!farmed) {
      grownAt = now;
    }
    for (let n = 0; n < Math.min(more, 36); n += 1) {
      const free = bag.indexOf(null);
      if (free >= 0) {
        bag[free] = stack(crop, 64);
      }
    }
    grownAt += more * 6;
  };
  const bagSlot = (at: number, index: number, screen: unknown = null): Dict => ({
    index,
    row: null,
    column: null,
    screen,
    empty: bag[at] === null,
    id: null,
    count: 0,
    name: "",
    lore: [],
    durability: null,
    potion: null,
    enchantments: {},
    stored_enchantments: {},
    ...(bag[at] ?? {}),
  });
  /** The inventory's own numbers: 9 to 35 are the rows, 36 to 44 the hotbar. */
  const placeIn = (slot: number) =>
    slot >= 36 && slot <= 44 ? slot - 9 : slot >= 9 && slot <= 35 ? slot - 9 : -1;

  let screen: { title: string; own: (Dict | null)[]; nr: number } | null = null;
  let screens = 0;
  let rides = false;
  let sentLast: Message | null = null;
  let sentAt: number[] = [];
  const state: Dict = {};
  const sums: Record<string, number> = {};
  const held: Record<string, boolean> = {};

  const input = (name: string, words: string): Dict => ({
    get held() {
      return held[name] === true;
    },
    tap: () => {
      farmed = true;
      say("did", words);
    },
    hold: () => {
      held[name] = true;
      farmed = true;
      say("did", `${words}, held down`);
    },
    hold_for: (ms: number) => say("did", `${words} for ${Math.round(ms / 100) / 10} s`),
    hold_until_used: () => say("did", `${words} until it's used up`),
    release: () => {
      if (held[name] === true) {
        say("did", `Lets go of ${words.charAt(0).toLowerCase()}${words.slice(1)}`);
      }
      held[name] = false;
    },
  });
  const KEYS: Readonly<Record<string, string>> = {
    forward: "Walks forward",
    back: "Walks back",
    left: "Walks left",
    right: "Walks right",
    jump: "Jumps",
    sneak: "Sneaks",
    sprint: "Runs",
    drop: "Drops one item",
    drop_stack: "Drops the stack",
    swap_offhand: "Swaps its hands",
  };
  const indexOf = (slot: unknown): number => (isDict(slot) ? Number(slot.index) : Number(slot));
  const openScreen = (title: string) => {
    screens += 1;
    const own: (Dict | null)[] = Array.from({ length: 54 }, () => null);
    own[49] = { ...stack("minecraft:emerald", 1), name: "Sell" };
    own[13] = { ...stack("minecraft:chest", 1), name: "Rewards" };
    screen = { title, own, nr: screens };
    say("did", `A screen opens: ${title}`);
    if (has("on_menu_open")) {
      due({ at: now, hook: "on_menu_open", args: [] });
    }
  };
  const act = (words: string, does: (at: number) => void) => (slot: unknown) => {
    if (screen === null) {
      return { ok: false, reason: "no_screen", slot: null };
    }
    const at = indexOf(slot);
    say("click", `${words} slot ${at}`);
    does(at);
    if (has("on_click")) {
      due({ at: now + 0.15, hook: "on_click", args: [{ ok: true, reason: null, slot: at }] });
    }
    return { ok: true, reason: null, slot: at };
  };
  const menuSlot = (at: number): Dict | null =>
    screen === null
      ? null
      : at < 54
        ? {
            index: at,
            row: Math.floor(at / 9),
            column: at % 9,
            screen: screen.nr,
            empty: screen.own[at] == null,
            id: null,
            count: 0,
            name: "",
            lore: [],
            durability: null,
            potion: null,
            enchantments: {},
            stored_enchantments: {},
            ...(screen.own[at] ?? {}),
          }
        : bagSlot(at - 54, at, screen.nr);
  const takeOut = (at: number) => {
    if (at >= 54) {
      bag[at - 54] = null;
    }
  };
  const press = (at: number) => {
    if (screen?.own[at]?.name === "Sell") {
      say("did", "The server takes what lies in the screen");
    }
  };

  const messageText = (key: string, values: unknown, what: string): string => {
    const message = made.messages.find((one) => one.key === key);
    if (message === undefined) {
      throw new Stop(`There's no message “${key}” for ${what}`);
    }
    const all: Dict = isDict(values) ? { ...values } : {};
    for (const value of message.values) {
      const is = value.is === "setting" ? valueFor(made, given, value.setting) : all[value.name];
      if (is === undefined) {
        throw new Stop(`The message “${key}” needs ${value.name}`);
      }
      if (
        (value.is === "whole" || value.is === "decimal") &&
        (Number(is) < value.from || Number(is) > value.to)
      ) {
        throw new Stop(`${value.name} is ${is}, and may be ${value.from} to ${value.to}`);
      }
      all[value.name] = is === "" ? "nobody yet" : is;
    }
    return filled(message.text, all);
  };

  const game: Dict = {
    settings: new Proxy({} as Dict, {
      get: (_, key) => valueFor(made, given, String(key)),
      has: (_, key) => made.settings.some((one) => one.key === key),
    }),
    state,
    keys: {
      ...Object.fromEntries(Object.entries(KEYS).map(([key, words]) => [key, input(key, words)])),
      release_all: () => say("did", "Lets go of everything"),
    },
    mouse: {
      left: input("left-click", "Left-clicks"),
      right: {
        ...input("right-click", "Right-clicks"),
        tap: () => {
          say("did", "Right-clicks");
          if (has("on_sign_open")) {
            due({ at: now + 0.3, hook: "on_sign_open", args: [] });
          }
        },
      },
    },
    look: {
      at: (yaw: number, pitch: number) => say("did", `Looks at ${yaw}, ${pitch}`),
      turn: (yaw: number, pitch: number) => say("did", `Turns by ${yaw}, ${pitch}`),
      at_position: (x: number, y: number, z: number) => say("did", `Looks at ${x}, ${y}, ${z}`),
      at_entity: () => say("did", "Looks at what's near it"),
      yaw: 90,
      pitch: 10,
    },
    hotbar: {
      select: (n: number) => say("did", `Selects slot ${n}`),
      selected: 1,
    },
    vehicle: {
      mount: (kind: string) => {
        say("did", `Gets into the nearest ${kind}`);
        rides = true;
      },
      dismount: () => {
        say("did", "Gets out");
        rides = false;
      },
    },
    chat: {
      send: (key: string, values: unknown) => {
        const text = messageText(key, values, "chat.send");
        sentAt = sentAt.filter((at) => now - at < 9);
        if (sentAt.length >= 3) {
          sentLast = null;
          say("not-sent", `${text}: too many in a short time. One goes out every 3 s`);
          return { ok: false, reason: "rate_limited" };
        }
        sentAt.push(now);
        sentLast = made.messages.find((one) => one.key === key) ?? null;
        say("sent", text);
        if (has("on_menu_open") && /^\/(?:sell|shop|ah|menu|vendor|stars)\b/.test(text)) {
          due({ at: now + 0.5, hook: "open-screen", args: [titleOf(text)] });
        } else if (/^\/sell\b/.test(text)) {
          grow();
          bag.forEach((one, at) => {
            if (one?.id === crop) {
              bag[at] = null;
            }
          });
        }
        return { ok: true, reason: null };
      },
      expect: (key: string, ms: number) => {
        const reply = made.replies.find((one) => one.key === key && !one.always);
        if (reply === undefined) {
          throw new Stop(`There's no reply “${key}” for chat.expect`);
        }
        if (sentLast === null) {
          say("no-reply", `Doesn't wait for “${key}”: its command wasn't sent`);
          return;
        }
        say("waits", `Waits for “${key}”, up to ${Math.round(ms / 100) / 10} s`);
        if (silent) {
          due({ at: now + ms / 1_000, hook: "no-reply", args: [key] });
          return;
        }
        const values = Object.fromEntries(reply.captures.map((one) => [one.name, sampleOf(one)]));
        due({ at: now + 0.7, hook: "read", args: [filled(reply.text, wordsOf(values))] });
        if (has("on_chat")) {
          due({ at: now + 0.7, hook: "on_chat", args: [key, values] });
        }
      },
    },
    timer: {
      after: (ms: number, name: string) => {
        queue = queue.filter((one) => one.timer !== name);
        due({ at: now + bounded(ms) / 1_000, hook: "on_timer", args: [name], timer: name });
      },
      every: (ms: number, name: string) => {
        queue = queue.filter((one) => one.timer !== name);
        const every = bounded(ms) / 1_000;
        due({ at: now + every, hook: "on_timer", args: [name], timer: name, every });
      },
      cancel: (name: string) => {
        queue = queue.filter((one) => one.timer !== name);
      },
    },
    random: {
      between: (low: number, high: number) =>
        Math.round(low + (high - low) * chance(now * 7.3 + moments.length)),
      chance: (percent: number) => chance(now * 3.1 + moments.length) * 100 < percent,
    },
    log: { info: (text: unknown) => say("log", plain(text)) },
    bot: {
      name: "AfkBot1",
      health: 20,
      food: 17,
      x: 131.5,
      y: 64,
      z: -297.5,
      dimension: "minecraft:overworld",
      get riding() {
        return rides;
      },
      held: { id: "minecraft:iron_axe", count: 1, durability: 212 },
      looking_at: { kind: "block", id: "minecraft:stone", x: 132, y: 64, z: -298 },
    },
    world: {
      nearest: (kind: string) => ({ kind, x: 133, y: 64, z: -298, distance: 2, occupied: false }),
      nearest_free: (kind: string) => ({
        kind,
        x: 133,
        y: 64,
        z: -298,
        distance: 2,
        occupied: false,
      }),
      block: () => "minecraft:stone",
    },
    inventory: {
      slots: Array.from({ length: 41 }, (_, at) => at + 5),
      slot: (n: number) => {
        grow();
        return placeIn(n) < 0 ? { ...bagSlot(-1, n), empty: true } : bagSlot(placeIn(n), n);
      },
      find: (id: string) => {
        grow();
        const at = bag.findIndex((one) => one?.id === id);
        return at < 0 ? null : bagSlot(at, at + 9);
      },
      count: (id: unknown) => {
        grow();
        const ids = Array.isArray(id) ? id : [id];
        return bag.reduce((sum, one) => sum + (ids.includes(one?.id) ? Number(one?.count) : 0), 0);
      },
      hotbar: (n: number) => bagSlot(26 + n, 35 + n),
      open: () => openScreen("Inventory"),
      lore_has: () => false,
      lore_number: () => null,
    },
    menu: new Proxy({} as Dict, {
      get: (_, key) => menuOf()[String(key)],
      has: (_, key) => key in menuOf(),
    }),
    sign: {
      open: false,
      x: 0,
      y: 0,
      z: 0,
      side: "front",
      write: (key: string, values: unknown) => {
        const one = made.signs.find((each) => each.key === key);
        if (one === undefined) {
          throw new Stop(`There's no sign “${key}”`);
        }
        const all: Dict = isDict(values) ? values : {};
        say("sent", `On the sign: ${filled(one.lines.filter(Boolean).join(" / "), all)}`);
      },
      cancel: () => say("did", "Writes nothing on the sign"),
    },
    clock: {
      local: () => {
        const at = 18 * 3_600 + Math.floor(now);
        return {
          year: 2027,
          month: 1,
          day: 1,
          hour: Math.floor(at / 3_600) % 24,
          minute: Math.floor(at / 60) % 60,
          second: at % 60,
          weekday: 5,
          offset: 60,
        };
      },
    },
    status: {
      show: (key: string, values: unknown) => {
        if (!made.says.some((one) => one.key === key)) {
          throw new Stop(`There's no sentence “${key}” for status.show`);
        }
        shown.push({ at: now, key, values: isDict(values) ? { ...values } : {} });
      },
    },
    count: {
      add: (key: string, more: number) => {
        if (!made.counts.some((one) => one.key === key)) {
          throw new Stop(`There's no counter “${key}” for count.add`);
        }
        sums[key] = (sums[key] ?? 0) + Number(more);
        if (counts.length < MOST_COUNTS) {
          counts.push({ at: now, key, sum: sums[key] });
        }
      },
    },
    ...(isTask(made)
      ? {
          task: {
            done: () => {
              say("done", "It's done. The job goes on");
              isOver = true;
            },
            fail: (why: string) => {
              say("refused", `It stopped: ${why}`);
              isOver = true;
            },
          },
        }
      : {}),
  };
  const menuOf = (): Dict => ({
    open: screen !== null,
    screen: screen?.nr ?? null,
    kind: screen === null ? null : "generic_9x6",
    title: screen?.title ?? null,
    rows: screen === null ? null : 6,
    columns: screen === null ? null : 9,
    slots: Array.from({ length: screen === null ? 0 : 54 }, (_, at) => at),
    player: Array.from({ length: screen === null ? 0 : 36 }, (_, at) => at + 54),
    slot: menuSlot,
    at: (row: number, column: number) => menuSlot(row * 9 + column),
    find: (id: string) => {
      const at = screen?.own.findIndex((one) => one?.id === id) ?? -1;
      return at < 0 ? null : menuSlot(at);
    },
    cursor: null,
    trades: 0,
    trade: () => null,
    pending: false,
    lore_has: () => false,
    lore_number: () => null,
    number: (text: string) => Number(/[\d.]+/.exec(text)?.[0] ?? 0),
    click: act("Clicks", press),
    right_click: act("Right-clicks", () => {}),
    shift_click: act("Shift-clicks", takeOut),
    shift_click_all: act("Shift-clicks all like", (at) => {
      const id = menuSlot(at)?.id;
      bag.forEach((one, n) => {
        if (one?.id === id) {
          bag[n] = null;
        }
      });
    }),
    swap: act("Swaps", () => {}),
    drop: act("Drops one from", () => {}),
    drop_stack: act("Drops the stack in", takeOut),
    button: act("Presses button", () => {}),
    select_trade: act("Selects trade", () => {}),
    rename: (key: string, values: unknown) => {
      say("sent", `Names the item: ${messageText(key, values, "menu.rename")}`);
      return { ok: true, reason: null, slot: null };
    },
    close: () => {
      if (screen !== null) {
        say("did", `Closes ${screen.title}`);
        screen = null;
        if (has("on_menu_close")) {
          due({ at: now + 0.1, hook: "on_menu_close", args: [] });
        }
      }
    },
  });

  let steps = 0;
  const run = (name: string, args: readonly unknown[], depth = 0): unknown => {
    const part = program.get(name);
    if (part === undefined) {
      return null;
    }
    if (depth > 24) {
      throw new Stop(`${name} calls itself again and again`);
    }
    const inside: Dict = Object.fromEntries(part.takes.map((one, at) => [one, args[at] ?? null]));
    const got = block(part.body, [inside], depth);
    return got instanceof Leave ? got.value : got;
  };
  const block = (body: Block, around: Dict[], depth: number): unknown => {
    const names = [...around, {} as Dict];
    let last: unknown = null;
    for (const one of body) {
      last = null;
      steps += 1;
      if (steps > MOST_STEPS) {
        throw new Stop("This goes on and on: a part may only take so long", {
          is: "value",
          value: null,
          line: one.line,
          column: one.column,
        });
      }
      switch (one.is) {
        case "let":
          (names.at(-1) as Dict)[one.name] =
            one.value === null ? null : value(one.value, names, depth);
          break;
        case "set":
          put(one.to, one.op, value(one.value, names, depth), names, depth);
          break;
        case "return":
          return new Leave("return", one.value === null ? null : value(one.value, names, depth));
        case "break":
        case "continue":
          return new Leave(one.is);
        case "while":
          while (one.test === null || value(one.test, names, depth) === true) {
            const got = block(one.body, names, depth);
            if (got instanceof Leave && got.how === "return") {
              return got;
            }
            if (got instanceof Leave && got.how === "break") {
              break;
            }
            steps += 1;
            if (steps > MOST_STEPS) {
              throw new Stop("This loop never ends: a part may only take so long", {
                is: "value",
                value: null,
                line: one.line,
                column: one.column,
              });
            }
          }
          break;
        case "for": {
          const all = value(one.of, names, depth);
          if (!Array.isArray(all)) {
            throw new Stop("for needs a list or a range", one.of);
          }
          for (const each of all) {
            const got = block(one.body, [...names, { [one.name]: each }], depth);
            if (got instanceof Leave && got.how === "return") {
              return got;
            }
            if (got instanceof Leave && got.how === "break") {
              break;
            }
          }
          break;
        }
        case "do": {
          const got = value(one.what, names, depth);
          if (got instanceof Leave) {
            return got;
          }
          last = got;
        }
      }
    }
    return last;
  };
  const put = (to: Expr, op: string, next: unknown, names: Dict[], depth: number) => {
    const mix = (was: unknown) => (op === "=" ? next : both(op.slice(0, -1), was, next, to));
    if (to.is === "name") {
      const home = names.findLast((one) => to.name in one);
      if (home === undefined) {
        throw new Stop(`There's no ${to.name} here. Write let ${to.name} = … first`, to);
      }
      home[to.name] = mix(home[to.name]);
      return;
    }
    if (to.is === "member" || to.is === "index") {
      const of = value(to.of, names, depth);
      const key = to.is === "member" ? to.name : String(value(to.at, names, depth));
      if (
        of === game.settings ||
        (isDict(of) && of !== state && Object.values(game).includes(of))
      ) {
        throw new Stop("This can only be read", to);
      }
      if (isDict(of) || Array.isArray(of)) {
        (of as Dict)[key] = mix((of as Dict)[key]);
        return;
      }
    }
    throw new Stop("Nothing can be put into this", to);
  };
  const value = (one: Expr, names: Dict[], depth: number): unknown => {
    steps += 1;
    switch (one.is) {
      case "value":
        return one.value;
      case "text":
        return one.parts
          .map((part) => (typeof part === "string" ? part : plain(value(part, names, depth))))
          .join("");
      case "name": {
        const home = names.findLast((each) => one.name in each);
        if (home !== undefined) {
          return home[one.name];
        }
        if (one.name in game) {
          return game[one.name];
        }
        throw new Stop(`There's no ${one.name} here`, one);
      }
      case "list":
        return one.items.map((each) => value(each, names, depth));
      case "map":
        return Object.fromEntries(
          one.entries.map(([key, each]) => [key, value(each, names, depth)]),
        );
      case "not":
        return value(one.of, names, depth) !== true;
      case "minus":
        return -Number(value(one.of, names, depth));
      case "both": {
        if (one.op === "&&") {
          return value(one.left, names, depth) === true && value(one.right, names, depth) === true;
        }
        if (one.op === "||") {
          return value(one.left, names, depth) === true || value(one.right, names, depth) === true;
        }
        const left = value(one.left, names, depth);
        return one.op === "??" && left !== null
          ? left
          : both(one.op, left, value(one.right, names, depth), one);
      }
      case "if": {
        const body = value(one.test, names, depth) === true ? one.then : one.other;
        return body === null ? null : block(body, names, depth);
      }
      case "block":
        return block(one.body, names, depth);
      case "switch": {
        const is = value(one.of, names, depth);
        const chosen = one.cases.find(
          ({ when }) => when === null || when.some((each) => value(each, names, depth) === is),
        );
        return chosen === undefined ? null : value(chosen.does, names, depth);
      }
      case "index": {
        const of = value(one.of, names, depth);
        const at = value(one.at, names, depth);
        return Array.isArray(of)
          ? (of[Number(at)] ?? null)
          : isDict(of)
            ? (of[String(at)] ?? null)
            : null;
      }
      case "member":
        return member(value(one.of, names, depth), one);
      case "call": {
        const args = one.args.map((each) => value(each, names, depth));
        if (one.of.is === "name") {
          const { name } = one.of;
          if (!program.has(name)) {
            throw new Stop(`There's no part called ${name}`, one.of);
          }
          const takes = program.get(name)?.takes.length ?? 0;
          if (takes !== args.length) {
            throw new Stop(`${name} takes ${takes}, and gets ${args.length}`, one.of);
          }
          return run(name, args, depth + 1);
        }
        if (one.of.is === "member") {
          const of = value(one.of.of, names, depth);
          const does = member(of, one.of, args);
          if (typeof does === "function") {
            try {
              const got = (does as (...all: readonly unknown[]) => unknown)(...args);
              return got === undefined ? { ok: true, reason: null } : got;
            } catch (wrong) {
              throw wrong instanceof Stop && wrong.at === null
                ? new Stop(wrong.message, one.of)
                : wrong;
            }
          }
          return does;
        }
        throw new Stop("This can't be called", one);
      }
    }
  };

  const hooks = isTask(made) ? "on_run" : "on_join";
  due({ at: 0, hook: hooks, args: hooks === "on_join" ? [true] : [] });
  for (const one of presses) {
    due({ at: one.at, hook: "on_press", args: [one.key] });
  }
  let broke: Played["broke"] = null;
  let part = hooks;
  try {
    for (let rounds = 0; rounds < 60_000 && !isOver; rounds += 1) {
      const next = queue.reduce<Due | null>(
        (first, one) => (first === null || one.at < first.at ? one : first),
        null,
      );
      if (next === null || next.at > seconds) {
        break;
      }
      queue.splice(queue.indexOf(next), 1);
      now = Math.max(now, next.at);
      steps = 0;
      part = next.hook;
      if (next.every !== undefined) {
        due({ ...next, at: next.at + next.every });
      }
      switch (next.hook) {
        case "open-screen":
          openScreen(String(next.args[0]));
          break;
        case "read":
          say("read", String(next.args[0]));
          break;
        case "no-reply":
          say("no-reply", `No reply came for “${next.args[0]}”`);
          break;
        case "on_press": {
          const action = made.actions.find(({ key }) => key === next.args[0]);
          say("did", `Somebody presses “${action?.label ?? next.args[0]}”`);
          if (action?.runs.do === "message") {
            steps = 0;
            const { key } = action.runs;
            say("sent", messageText(key, {}, "the button"));
          } else if (action?.runs.do !== "task") {
            run("on_press", next.args);
          }
          break;
        }
        default:
          run(next.hook, next.args);
      }
    }
  } catch (wrong) {
    if (!(wrong instanceof Stop)) {
      throw wrong;
    }
    broke = {
      at: now,
      part,
      line: wrong.at?.line ?? program.get(part)?.line ?? 1,
      column: wrong.at?.column ?? 1,
      message: `${wrong.message}.`,
    };
    say("broke", `Stopped at line ${broke.line}: ${broke.message}`);
  }
  return { moments, shown, counts, broke, until: broke?.at ?? seconds };
}

/** What a timer takes: a quarter of a second to a day. */
function bounded(ms: unknown): number {
  const is = Number(ms);
  if (Number.isNaN(is) || is < 250 || is > 86_400_000) {
    throw new Stop(`A timer takes 250 to 86400000 milliseconds, and gets ${plain(ms)}`);
  }
  return is;
}

/** From 0 to 1, always the same for the same `seed`. */
const chance = (seed: number): number => {
  const wild = Math.sin(seed * 12.9898 + 4.1414) * 43_758.5453;
  return wild - Math.floor(wild);
};

const plain = (one: unknown): string =>
  one === null ? "()" : typeof one === "object" ? JSON.stringify(one) : String(one);

const stack = (id: string, count: number): Dict => ({ id, count, name: nameOf(id) });

/** What its farm gives: the first item it's set to, or sweet berries. */
function cropOf(made: Made, given: Values): string {
  for (const { kind, key } of made.settings) {
    if (kind === "item" || kind === "price") {
      const is = valueFor(made, given, key);
      const first = Array.isArray(is) ? is[0] : isDict(is) ? Object.keys(is)[0] : is;
      if (typeof first === "string") {
        return first;
      }
    }
  }
  return "minecraft:sweet_berries";
}

const titleOf = (command: string): string =>
  command.startsWith("/sell") ? "Sell Items" : command.startsWith("/ah") ? "Auction House" : "Shop";

function sampleOf({ is, from, to, words }: Made["replies"][number]["captures"][number]): unknown {
  return is === "word"
    ? (words[0] ?? "")
    : Math.min(to, Math.max(from, is === "amount" ? 124_800 : 64));
}
const wordsOf = (values: Dict): Dict =>
  Object.fromEntries(
    Object.entries(values).map(([key, one]) => [key, typeof one === "number" ? amount(one) : one]),
  );

function both(op: string, left: unknown, right: unknown, at: Expr): unknown {
  switch (op) {
    case "==":
      return left === right;
    case "!=":
      return left !== right;
    case "in":
      return Array.isArray(right)
        ? right.includes(left)
        : isDict(right)
          ? String(left) in right
          : false;
    case "+":
      if (typeof left === "string" || typeof right === "string") {
        return plain(left) + plain(right);
      }
      break;
    case "..":
    case "..=": {
      const [from, to] = [Number(left), Number(right) + (op === "..=" ? 1 : 0)];
      return Array.from({ length: Math.max(0, Math.min(10_000, to - from)) }, (_, n) => from + n);
    }
  }
  if (typeof left !== "number" || typeof right !== "number") {
    throw new Stop(`${op} needs two numbers, and gets ${plain(left)} and ${plain(right)}`, at);
  }
  switch (op) {
    case "+":
      return left + right;
    case "-":
      return left - right;
    case "*":
      return left * right;
    case "/": {
      if (right === 0) {
        throw new Stop("This divides by zero", at);
      }
      const is = left / right;
      return Number.isInteger(left) && Number.isInteger(right) ? Math.trunc(is) : is;
    }
    case "%":
      return left % right;
    case "**":
      return left ** right;
    case "<":
      return left < right;
    case "<=":
      return left <= right;
    case ">":
      return left > right;
    case ">=":
      return left >= right;
    default:
      throw new Stop(`The prototype doesn't know ${op}. The app does`, at);
  }
}

/** `name` of `of`; `args` where it's called, for what a text or a list can do by itself. */
function member(
  of: unknown,
  { name, ...at }: Extract<Expr, { is: "member" }>,
  args?: readonly unknown[],
): unknown {
  const here: Expr = { name, ...at };
  if (of === null || of === undefined) {
    throw new Stop(`There's nothing here to read ${name} from: it's ()`, here);
  }
  if (typeof of === "string" || Array.isArray(of)) {
    switch (name) {
      case "len":
        return args === undefined ? of.length : () => of.length;
      case "contains":
        return (one: unknown) => of.includes(one as never);
      case "starts_with":
        return (one: string) => String(of).startsWith(one);
      case "push":
        return (one: unknown) => void (of as unknown[]).push(one);
      case "is_empty":
        return () => of.length === 0;
    }
  }
  if (isDict(of)) {
    if (name in of) {
      return of[name];
    }
    if (name === "keys" && args !== undefined) {
      return () => Object.keys(of);
    }
    if (args === undefined) {
      return null;
    }
  }
  throw new Stop(`This has no ${name}`, here);
}

/** What the sentence `shown` says now, `at` seconds after it began. */
export function sentence(
  made: Pick<Made, "says">,
  shown: readonly Shown[],
  at: number,
): string | null {
  const last = shown.findLast((one) => one.at <= at);
  const says = made.says.find((one) => one.key === last?.key);
  return last === undefined || says === undefined
    ? null
    : filled(
        says.text,
        Object.fromEntries(
          Object.entries(last.values).map(([gap, is]) => [
            gap,
            gapWords(says.gaps[gap], is, at - last.at),
          ]),
        ),
      );
}

export type { Program };
