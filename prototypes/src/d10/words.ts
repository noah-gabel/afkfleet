// What the ten controls and a job's other parts are called for the admin who makes one, and what a new one is
// like at first.
import type { Control, ControlKind } from "../d3/a/declared";
import { amount, listed } from "../shared/format";
import { clockWords } from "../shared/world/schedule";
import type { Action, Capture, Made, Message, Off, Step, StepKind, Value, Wants } from "./types";

/** The kinds somebody picks from; the spot is the job's, with its basics. */
export type Kind = Exclude<ControlKind, "spot">;
export const KINDS: readonly { kind: Kind; name: string; like: string }[] = [
  { kind: "item", name: "Items", like: "What it sells" },
  { kind: "price", name: "Items with prices", like: "What it lists, for how much" },
  { kind: "choice", name: "One of a few", like: "Left-click or right-click" },
  { kind: "switch", name: "On or off", like: "Stop before the tool breaks" },
  { kind: "duration", name: "How often, or how long", like: "Every 30 minutes" },
  { kind: "time", name: "Time of day", like: "Every day at 18:00" },
  { kind: "number", name: "Number", like: "When hunger is below 14" },
  { kind: "amount", name: "Amount of money", like: "From 10M on" },
  { kind: "player", name: "Player", like: "Who gets the money" },
];

/** What `control` takes, in the middle of a line. */
export function kindWords(control: Control): string {
  switch (control.kind) {
    case "item":
      return `${control.many ? "one or more" : "one"} ${control.blocks ? "blocks" : "items"}`;
    case "price":
      return "items with a price each";
    case "choice":
      return listed(
        control.options.map(({ label }) => `“${label}”`),
        "choices",
      );
    case "switch":
      return "on or off";
    case "duration":
      return `a time in ${control.unit === "ms" ? "milliseconds" : control.unit}`;
    case "time":
      return control.days ? "a time and its days" : "a time of day";
    case "number":
      return `a number from ${control.min} to ${control.max}`;
    case "amount":
      return "an amount of money";
    case "player":
      return "a player's name";
    case "spot":
      return control.block ? "the block it looks at" : "where it stands";
  }
}

/** A setting's value, short, for a row. */
export function valueWords(control: Control, value: unknown): string {
  switch (control.kind) {
    case "item": {
      const names = Array.isArray(value) ? (value as string[]) : value === null ? [] : [`${value}`];
      return names.length === 0 ? "Nothing yet" : listed(names);
    }
    case "price": {
      const names = Object.keys((value ?? {}) as object);
      return names.length === 0 ? "Nothing yet" : listed(names);
    }
    case "choice":
      return control.options.find((one) => one.value === value)?.label ?? "Nothing chosen";
    case "switch":
      return value === true ? "On" : "Off";
    case "duration": {
      const unit =
        control.unit === "ms"
          ? "ms"
          : Number(value) === 1
            ? control.unit.slice(0, -1)
            : control.unit;
      return `${value} ${unit}`;
    }
    case "time": {
      const at = (value as { at?: { hour: number; minute: number } }).at ?? value;
      return clockWords(at as { hour: number; minute: number });
    }
    case "number":
      return `${value} ${control.unit}`.trim();
    case "amount":
      return amount(Number(value));
    case "player":
      return value === "" ? "Nobody yet" : `${value}`;
    case "spot":
      return control.block ? "The block it looks at" : "Where it stands";
  }
}

/** A name for the script, from what people read: "How often" is how_often. */
export function keyOf(label: string, taken: readonly string[]): string {
  const plain =
    label
      .toLowerCase()
      .replace(/…/g, "")
      .replace(/[^a-z0-9]+/g, "_")
      .replace(/^_+|_+$/g, "")
      .slice(0, 24) || "value";
  const key = /^\d/.test(plain) ? `n${plain}` : plain;
  let free = key;
  for (let n = 2; taken.includes(free); n += 1) {
    free = `${key}_${n}`;
  }
  return free;
}

const NOW = { hour: 18, minute: 0, zone: "Europe/Berlin" } as const;

/** A new setting of `kind`, and what it is at first. */
export function newSetting(
  kind: Kind,
  taken: readonly string[],
): { control: Control; start: unknown } {
  const base = (label: string) => ({ key: keyOf(label, taken), label });
  switch (kind) {
    case "item":
      return {
        control: {
          ...base("Which items"),
          kind,
          asks: "Which items?",
          many: true,
          blocks: false,
          needed: true,
        },
        start: [],
      };
    case "price":
      return {
        control: { ...base("For how much"), kind, asks: "What, and for how much?" },
        start: {},
      };
    case "choice":
      return {
        control: {
          ...base("Which one"),
          kind,
          options: [
            { value: "first", label: "First" },
            { value: "second", label: "Second" },
          ],
        },
        start: "first",
      };
    case "switch":
      return {
        control: { ...base("Do this too"), kind, about: "", says: "does this too" },
        start: false,
      };
    case "duration":
      return { control: { ...base("How often"), kind, unit: "minutes" }, start: 30 };
    case "time":
      return { control: { ...base("At"), kind, days: false }, start: NOW };
    case "number":
      return { control: { ...base("How many"), kind, unit: "", min: 1, max: 64 }, start: 10 };
    case "amount":
      return { control: { ...base("From"), kind }, start: 1_000_000 };
    case "player":
      return { control: { ...base("Who gets it"), kind }, start: "" };
  }
}

export const newValue = (name: string): Value => ({
  name,
  is: "whole",
  from: 1,
  to: 64,
  places: 2,
  words: [],
  setting: "",
});
export const newCapture = (name: string): Capture => ({
  name,
  is: "whole",
  mark: ".",
  from: 0,
  to: 1_000_000,
  words: [],
});

/** The `{gaps}` of `text`, each once. */
export const gapsOf = (text: string): readonly string[] => [
  ...new Set([...text.matchAll(/\{([a-z]\w*)\}/gi)].map(([, name]) => name ?? "")),
];

/** `message` with exactly the values its text names. */
export const withText = (message: Message, text: string): Message => ({
  ...message,
  text,
  values: gapsOf(text).map(
    (name) => message.values.find((one) => one.name === name) ?? newValue(name),
  ),
});

/** What a quick action does, in a row. */
export function runsWords({ runs }: Action, made: Made, taskName: (id: string) => string): string {
  switch (runs.do) {
    case "part":
      return "Runs a part of the script";
    case "message":
      return `Sends ${made.messages.find((one) => one.key === runs.key)?.text ?? "a message"}`;
    case "task":
      return `Runs ${taskName(runs.id)} now`;
  }
}

/** Why it can't be pressed, as its button says it. */
export function offWords(off: Off, made: Made): string {
  const label = (key: string) => made.settings.find((one) => one.key === key)?.label ?? key;
  switch (off.when) {
    case "without":
      return `It carries nothing of “${label(off.setting)}”`;
    case "unset":
      return `“${label(off.setting)}” isn't set yet`;
    case "off-spot":
      return "It isn't on its spot";
    case "soon":
      return `Once every ${off.seconds} s`;
  }
}

export const WANTS: readonly { value: Wants; label: string; about: string }[] = [
  { value: "every", label: "Again and again", about: "Whoever has the bot sets how often." },
  { value: "time", label: "At a time of day", about: "Whoever has the bot sets the time." },
  { value: "full", label: "When the inventory is full", about: "It then has the next turn." },
  {
    value: "asked",
    label: "Only when a quick action asks for it",
    about: "It never begins by itself.",
  },
];

export const STEP_NAMES: Readonly<Record<StepKind, string>> = {
  look: "Look in a direction",
  "look-around": "Look around a little",
  jump: "Jump",
  sneak: "Sneak",
  swing: "Swing its arm",
  use: "Use what it holds",
  hold: "Hold right-click",
  attack: "Attack what's in front of it",
  slot: "Select a hotbar slot",
  say: "Write in the chat",
};

/** A step in a line of its list. */
export function stepWords(step: Step): string {
  switch (step.does) {
    case "look":
      return `Look at ${step.yaw}°, ${step.pitch}°`;
    case "look-around":
      return `Look around, up to ${step.yaw}° aside and ${step.pitch}° up or down`;
    case "sneak":
      return step.on ? "Begin to sneak" : "Stop sneaking";
    case "hold":
      return step.on ? "Hold right-click" : "Let go of right-click";
    case "slot":
      return `Select hotbar slot ${step.slot}`;
    case "say":
      return step.text === "" ? "Write in the chat: nothing yet" : `Write “${step.text}”`;
    default:
      return STEP_NAMES[step.does];
  }
}
