// What each of option A's jobs declares (D3-4): its name and line, its picture, its settings as a list of
// ten kinds of controls, the background tasks that can run beside it and its quick actions. The app draws
// exactly this and nothing else, so a job without a payout has no payout on its page, not even greyed
// out. In the app a job's script says all of it; here it's written down.

import { isMade, madeJob, madeTask, madeValues } from "../../d10/shelf";
import type { Made } from "../../d10/types";
import { SPAWNER_STARS } from "../../shared/world/items";
import type { JobId, MadeTaskId } from "../../shared/world/types";
import type { JobSetup } from "../own";

export type TaskId = "payout" | "eat" | "stars";
/** One of ours, or one an admin made (D10). */
export type AnyTaskId = TaskId | MadeTaskId;
export type ActionId = "sell" | "auction" | "payout" | "balance";
/** Whose settings a control sets: a job's or a background task's. */
export type Group = JobId | AnyTaskId;

interface Base {
  /** What the setting is kept under, in its group. */
  key: string;
  label: string;
  hint?: string;
  /** Only while another setting of the group, a choice, is this. */
  while?: { key: string; is: string };
  /**
   * It says when money or items are given away, so only somebody with Manage may change it, whatever its
   * kind is (D3-15). A time that gives nothing away, like when a bot eats, is Control's.
   */
  gives?: true;
}

/** The fixed set (D3-4 and D3-10): a job never brings a control of its own. */
export type Control = Base &
  (
    | { kind: "switch"; about: string; says: string }
    | { kind: "number"; unit: string; min: number; max: number; step?: number; tooLow?: string }
    | { kind: "amount" }
    /**
     * `asks`: the setup's question; the item window's title says the bot's name for its "it". Without
     * `needed` none may be picked.
     */
    | { kind: "item"; asks: string; many: boolean; blocks: boolean; needed: boolean }
    | { kind: "price"; asks: string }
    /** `days`: with the days it comes on, a whole schedule. */
    | { kind: "time"; days: boolean }
    | { kind: "duration"; unit: "minutes" | "seconds" | "ms" }
    /** `says`: the same in the one line about all settings, where the label alone wouldn't do. */
    | { kind: "choice"; options: readonly { value: string; label: string; says?: string }[] }
    | { kind: "player" }
    /** `block`: the block it looks at, and not where it stands. */
    | { kind: "spot"; block: boolean }
  );
export type ControlKind = Control["kind"];
export type ControlOf<K extends ControlKind> = Extract<Control, { kind: K }>;

/** The kinds that decide who gets something, or how much of it (D3-8). */
const GIVES: readonly ControlKind[] = ["player", "amount", "price"];

/** Whether changing `control` needs Manage on a shared bot. */
export const needsManage = (control: Control): boolean =>
  control.gives === true || GIVES.includes(control.kind);

export interface JobDeclaration {
  id: JobId;
  name: string;
  line: string;
  /** What the catalogue says of it, where that's more than what it does. */
  about?: string;
  /** The item its picture shows. */
  picture: (setup: JobSetup, held: string | null) => { item: string; kinds: number };
  settings: readonly Control[];
  tasks: readonly AnyTaskId[];
  actions: readonly ActionId[];
  /** Whether it needs the server's own commands and menus. */
  needsPreset: boolean;
  /** All of it, for one an admin made. */
  made?: Made;
}

const spot = (block = false): Control => ({
  key: "spot",
  label: block ? "The block" : "Its spot",
  kind: "spot",
  block,
});

export const JOBS: readonly JobDeclaration[] = [
  {
    id: "afk",
    name: "AFK",
    line: "Stays online and does nothing else.",
    about: "Stays online; doesn't farm or sell. The jobs below do that.",
    picture: () => ({ item: "Torch", kinds: 1 }),
    settings: [],
    tasks: [],
    actions: [],
    needsPreset: false,
  },
  {
    id: "sell",
    name: "Sell",
    line: "Sells your items at the shop, again and again.",
    picture: ({ sell }) => ({ item: sell.items[0] ?? "Sweet berries", kinds: sell.items.length }),
    settings: [
      {
        key: "items",
        label: "What it sells",
        kind: "item",
        asks: "What should it sell?",
        many: true,
        blocks: false,
        needed: true,
      },
      {
        key: "when",
        label: "When it sells",
        kind: "choice",
        options: [
          { value: "full", label: "When the inventory is full" },
          { value: "every", label: "Every … minutes" },
        ],
      },
      {
        key: "every",
        label: "Every",
        kind: "duration",
        unit: "minutes",
        while: { key: "when", is: "every" },
      },
      {
        key: "meanwhile",
        label: "While waiting",
        hint: "Hold right-click if it stands in a farm: it then harvests between two sales.",
        kind: "choice",
        options: [
          { value: "nothing", label: "Nothing", says: "stands still meanwhile" },
          { value: "right", label: "Hold right-click", says: "holds right-click meanwhile" },
        ],
      },
      spot(),
    ],
    tasks: ["payout", "eat", "stars"],
    actions: ["sell", "payout", "balance"],
    needsPreset: true,
  },
  {
    id: "auction",
    name: "Auction",
    line: "Puts your items up for auction at your prices.",
    picture: ({ auction }) => {
      const names = Object.keys(auction.prices);
      return { item: names[0] ?? "Gold ingot", kinds: names.length };
    },
    settings: [
      {
        key: "prices",
        label: "What it lists, and for how much",
        hint: "A price is for up to 64 together.",
        kind: "price",
        asks: "What goes to auction, and for how much?",
      },
      {
        key: "when",
        label: "When it lists",
        hint: "Each time it lists every item it carries once.",
        kind: "choice",
        options: [
          { value: "every", label: "Every … hours" },
          { value: "daily", label: "Every day at a time" },
        ],
        gives: true,
      },
      {
        key: "every",
        label: "Every",
        kind: "duration",
        unit: "minutes",
        while: { key: "when", is: "every" },
        gives: true,
      },
      {
        key: "at",
        label: "List at",
        kind: "time",
        days: false,
        while: { key: "when", is: "daily" },
        gives: true,
      },
      spot(),
    ],
    tasks: ["payout", "eat"],
    actions: ["auction", "payout", "balance"],
    needsPreset: true,
  },
  {
    id: "click",
    name: "Click-farm",
    line: "Clicks what's in front of it: a farm, a button, mobs.",
    picture: (_setup, held) => ({ item: held ?? "Iron axe", kinds: 1 }),
    settings: [
      {
        key: "button",
        label: "Which button",
        hint: "Right uses what's in front of it, left hits it.",
        kind: "choice",
        options: [
          { value: "right", label: "Right-click" },
          { value: "left", label: "Left-click" },
        ],
      },
      {
        key: "how",
        label: "How it clicks",
        kind: "choice",
        options: [
          { value: "held", label: "Held down", says: "held down" },
          { value: "again", label: "Again and again" },
        ],
      },
      {
        key: "everyMs",
        label: "One click every",
        kind: "duration",
        unit: "ms",
        while: { key: "how", is: "again" },
      },
      spot(),
    ],
    tasks: ["eat"],
    actions: [],
    needsPreset: false,
  },
  {
    id: "mine",
    name: "Mine",
    line: "Mines what's in front of it.",
    picture: () => ({ item: "Diamond pickaxe", kinds: 1 }),
    settings: [
      {
        key: "blocks",
        label: "Which blocks it may mine",
        kind: "item",
        asks: "Which blocks may it mine?",
        many: true,
        blocks: true,
        needed: false,
      },
      {
        key: "sparesTool",
        label: "Stop when the tool is nearly used up",
        kind: "switch",
        about: "It stops at 5 % and tells you.",
        says: "stops before the tool breaks",
      },
      spot(true),
    ],
    tasks: ["eat"],
    actions: [],
    needsPreset: false,
  },
  {
    id: "place",
    name: "Place",
    line: "Places blocks in front of it until it has none left.",
    picture: ({ place }) => ({ item: place.block ?? "Stone", kinds: 1 }),
    settings: [
      {
        key: "block",
        label: "Which block it places",
        kind: "item",
        asks: "Which block does it place?",
        many: false,
        blocks: true,
        needed: true,
      },
      { key: "everyS", label: "One block every", kind: "duration", unit: "seconds" },
      spot(true),
    ],
    tasks: ["eat"],
    actions: [],
    needsPreset: false,
  },
];

export interface TaskDeclaration {
  id: AnyTaskId;
  name: string;
  settings: readonly Control[];
  needsPreset: boolean;
  made?: Made;
}

export const TASKS_BESIDE: Record<TaskId, TaskDeclaration> = {
  payout: {
    id: "payout",
    name: "Pay out",
    settings: [
      { key: "to", label: "To", kind: "player" },
      {
        key: "by",
        label: "When",
        hint: "It sends everything it has.",
        kind: "choice",
        options: [
          { value: "above", label: "From an amount" },
          { value: "schedule", label: "On a schedule" },
        ],
        gives: true,
      },
      {
        key: "above",
        label: "When it has more than",
        kind: "amount",
        while: { key: "by", is: "above" },
      },
      {
        key: "schedule",
        label: "On which days",
        kind: "time",
        days: true,
        while: { key: "by", is: "schedule" },
        gives: true,
      },
    ],
    needsPreset: true,
  },
  eat: {
    id: "eat",
    name: "Eat",
    settings: [
      {
        key: "below",
        label: "When hunger is below",
        kind: "number",
        unit: "of 20",
        min: 2,
        max: 20,
      },
    ],
    needsPreset: false,
  },
  stars: {
    id: "stars",
    name: "Stars to spawners",
    settings: [
      {
        key: "from",
        label: "When it has",
        hint: `One spawner costs ${SPAWNER_STARS} stars.`,
        kind: "number",
        unit: "stars",
        min: SPAWNER_STARS,
        max: 100_000,
        step: SPAWNER_STARS,
        tooLow: `At least ${SPAWNER_STARS}: that's one spawner.`,
      },
    ],
    needsPreset: true,
  },
};

/** What the job `id` declares. */
export function jobInfo(id: JobId): JobDeclaration {
  if (isMade(id)) {
    return madeJob(id);
  }
  const found = JOBS.find((job) => job.id === id);
  if (found === undefined) {
    throw new Error(`no job ${id}`);
  }
  return found;
}

/** The settings `group` declares. */
export function settingsOf(group: Group): readonly Control[] {
  return isTaskId(group) ? taskInfo(group).settings : jobInfo(group).settings;
}

const isTaskId = (group: Group): group is AnyTaskId =>
  group === "payout" || group === "eat" || group === "stars" || group.startsWith("task:");

/** What the background task `id` declares. */
export const taskInfo = (id: AnyTaskId): TaskDeclaration =>
  isMade(id) ? madeTask(id) : TASKS_BESIDE[id];

/** Whether the background task `id` is switched on. */
export const isTaskOn = (setup: JobSetup, id: AnyTaskId): boolean =>
  isMade(id) ? setup.made[id]?.on === true : setup[id].on;
export const withTaskOn = (setup: JobSetup, id: AnyTaskId, on: boolean): JobSetup =>
  isMade(id)
    ? { ...setup, made: { ...setup.made, [id]: { ...setup.made[id], on } } }
    : { ...setup, [id]: { ...setup[id], on } };

type Values = Readonly<Record<string, unknown>>;

/** The value of the setting `key` of `group`, as it's kept: what it may be is its control's kind. */
export function settingOf(setup: JobSetup, group: Group, key: string): unknown {
  return isMade(group) ? (madeValues(setup, group)[key] ?? null) : (setup[group] as Values)[key];
}

/** `setup` with the setting `key` of `group` changed. */
export function withSetting(setup: JobSetup, group: Group, key: string, value: unknown): JobSetup {
  return isMade(group)
    ? { ...setup, made: { ...setup.made, [group]: { ...setup.made[group], [key]: value } } }
    : { ...setup, [group]: { ...(setup[group] as Values), [key]: value } };
}

/** The controls of `group` that say something now: "Every …" only once that's chosen. */
export function shownOf(setup: JobSetup, group: Group): readonly Control[] {
  return settingsOf(group).filter(
    ({ while: only }) => only === undefined || settingOf(setup, group, only.key) === only.is,
  );
}

/** What `control` still needs before anything can begin, as a button says it; null if it's there. */
export function missing(setup: JobSetup, group: Group, control: Control): string | null {
  const value = settingOf(setup, group, control.key);
  switch (control.kind) {
    case "item":
      return control.needed && (value === null || (Array.isArray(value) && value.length === 0))
        ? `Pick ${control.blocks ? "a block" : "an item"} first`
        : null;
    case "price":
      return Object.keys((value ?? {}) as object).length === 0 ? "Pick an item first" : null;
    default:
      return null;
  }
}

/** The same for a background task. */
export const isWholeTask = (setup: JobSetup, id: AnyTaskId): boolean =>
  settingsOf(id).every((control) => missing(setup, id, control) === null);

/** Whether everything the job `id` can't do without is there. */
export const isWhole = (setup: JobSetup, id: JobId): boolean =>
  jobInfo(id).settings.every((control) => missing(setup, id, control) === null);
