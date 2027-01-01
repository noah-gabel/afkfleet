// The parts of a job in the Workshop, how each is added and taken away, and what's still missing in it.
import { type Control, needsManage } from "../d3/a/declared";
import type { Action, Counts, Made, Says } from "./types";
import { gapsOf, type Kind, keyOf, newSetting } from "./words";

/** What a form is open for. */
export type Part =
  | { is: "basics" }
  | { is: "setting" | "action" | "says" | "counts"; key: string }
  | { is: "tasks" };
export const isSamePart = (one: Part | null, other: Part): boolean =>
  one !== null &&
  one.is === other.is &&
  ("key" in one ? one.key : null) === ("key" in other ? other.key : null);

/** The settings beside the spot, which belongs to the basics. */
export const settingsIn = (made: Made): readonly Control[] =>
  made.settings.filter(({ kind }) => kind !== "spot");

const LISTS = { setting: "settings", action: "actions", says: "says", counts: "counts" } as const;
type Listed = keyof typeof LISTS;

export function orderPart(made: Made, is: Listed, keys: readonly string[]): Made {
  const list = LISTS[is];
  const at = ({ key }: { key: string }) => (key === "spot" ? keys.length : keys.indexOf(key));
  const all = made[list] as readonly { key: string }[];
  return { ...made, [list]: all.toSorted((one, other) => at(one) - at(other)) };
}

export function withoutPart(made: Made, { is, key }: { is: Listed; key: string }): Made {
  const list = LISTS[is];
  const all = made[list] as readonly { key: string }[];
  const rest = { ...made, [list]: all.filter((one) => one.key !== key) };
  return is === "setting"
    ? {
        ...rest,
        settings: rest.settings.map((one) => (one.while?.key === key ? withoutWhile(one) : one)),
        actions: rest.actions.map((one) => ({
          ...one,
          off: one.off.filter((each) => !("setting" in each) || each.setting !== key),
        })),
      }
    : rest;
}
export function withoutWhile(control: Control): Control {
  const { while: _, ...rest } = control;
  return rest as Control;
}

const keysOf = (all: readonly { key: string }[]) => all.map(({ key }) => key);

export function addSetting(made: Made, kind: Kind): { made: Made; part: Part } {
  const { control, start } = newSetting(kind, keysOf(made.settings));
  const spot = made.settings.filter((one) => one.kind === "spot");
  return {
    made: {
      ...made,
      settings: [...settingsIn(made), control, ...spot],
      starts: { ...made.starts, [control.key]: start },
    },
    part: { is: "setting", key: control.key },
  };
}
export function addAction(made: Made): { made: Made; part: Part } {
  const key = keyOf("action", keysOf(made.actions));
  const action: Action = {
    key,
    label: "",
    icon: "play",
    runs: { do: "part" },
    off: [],
    gives: false,
  };
  return { made: { ...made, actions: [...made.actions, action] }, part: { is: "action", key } };
}
export function addSays(made: Made): { made: Made; part: Part } {
  const key = keyOf("line", keysOf(made.says));
  const one: Says = { key, text: "", gaps: {} };
  return { made: { ...made, says: [...made.says, one] }, part: { is: "says", key } };
}
export function addCounts(made: Made): { made: Made; part: Part } {
  const key = keyOf("number", keysOf(made.counts));
  const one: Counts = { key, label: "", is: "count" };
  return { made: { ...made, counts: [...made.counts, one] }, part: { is: "counts", key } };
}

/** How often the script names `what`, its comments left out. */
export const usesOf = (made: Made, what: string): number =>
  made.does === "steps" ? 0 : made.script.replace(/\/\/[^\n]*/g, "").split(what).length - 1;

/** What a setting still wants before anybody can understand it. */
export function settingWants(control: Control): string | null {
  if (control.label.trim() === "") {
    return "Give it a name";
  }
  if (control.kind === "choice" && control.options.some(({ label }) => label.trim() === "")) {
    return "A choice has no name";
  }
  if (control.kind === "number" && control.min >= control.max) {
    return "Its limits don't fit together";
  }
  return null;
}
export function actionWants(made: Made, { label, runs }: Action): string | null {
  if (label.trim() === "") {
    return "Give it a name";
  }
  if (runs.do === "message" && !made.messages.some(({ key }) => key === runs.key)) {
    return "Say which message";
  }
  return runs.do === "task" && runs.id === "" ? "Say which task" : null;
}

/** What's missing before it can be saved, the first thing; null when it's all there. */
export function wantsOf(made: Made, mistakes: number): string | null {
  if (made.name.trim() === "") {
    return "Give it a name first";
  }
  if (made.line.trim() === "") {
    return "Say what it does first";
  }
  if (
    made.settings.some((one) => settingWants(one) !== null) ||
    made.actions.some((one) => actionWants(made, one) !== null) ||
    made.says.some(({ text }) => text.trim() === "") ||
    made.counts.some(({ label }) => label.trim() === "")
  ) {
    return "Finish its parts first";
  }
  return made.does === "script" && mistakes > 0
    ? `Mend ${mistakes === 1 ? "a mistake" : `${mistakes} mistakes`} first`
    : null;
}

/** `one` with the gaps its text has now. */
export const withGaps = (one: Says, text: string): Says => ({
  ...one,
  text,
  gaps: Object.fromEntries(
    gapsOf(text).map((gap) => [
      gap,
      one.gaps[gap] ?? (/time|next|left/.test(gap) ? "down" : "number"),
    ]),
  ),
});

/** What `action` runs sends money or items away, whatever its maker says of it (D3-15). */
export function surelyGives(made: Made, { runs }: Action): boolean {
  if (runs.do === "task") {
    return runs.id === "payout";
  }
  const sent =
    runs.do === "message" ? made.messages.find(({ key }) => key === runs.key) : undefined;
  return (
    sent?.values.some(
      ({ is, setting }) =>
        is === "setting" && made.settings.some((one) => one.key === setting && needsManage(one)),
    ) ?? false
  );
}
export const gives = (made: Made, action: Action): boolean =>
  action.gives || surelyGives(made, action);
