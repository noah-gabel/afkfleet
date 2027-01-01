// The prototype bar's choices, kept in the URL's hash (`#who=user&w=800&t=dark`), so a link or a reload keeps
// them, also from `file://`. A value the hash doesn't know falls back to the default.
import { useCallback, useEffect, useState } from "react";
import type { Making } from "../d10/making";
import { HAS_TEXTURES } from "../shared/pictures/Pixels";
import type { PcId } from "../shared/world/setup";
import type { Persona, Right } from "../shared/world/types";
import { PC_REDUCES } from "./looks";
import { ROOM_IDS, type RoomId } from "./page";
import { isTask, TASKS, type TaskId } from "./tasks";
import { formatTuning, parseTuning, type Tuning, unreadTuning } from "./tuning";

/** What a new friend is on the server. Only the Owner's accounts need nobody's approval (D6-5). */
export type NewRole = "member" | "admin" | "owner";
/** The app window's size. */
export type WindowSize = "800" | "1100" | "fill";
/** The app's theme, as it's drawn. */
export type Theme = "light" | "dark";
/** What the person chose for it. `system`: as Windows has it, which every new PC begins with. */
export type ThemeChoice = Theme | "system";
/** How fast the fake world's clock runs. */
export type Pace = "fast" | "real";
/** Whether what a screen shows has come from the fleet's server. */
export type Loading = "here" | "loading" | "failed";
/** What this PC can draw of a live view. */
export type Draws = "well" | "slowly" | "not";

/** What the bar holds. */
export interface Choices {
  who: Persona;
  /** What a new friend is. */
  role: NewRole;
  /** What the person may do with what others share with them. */
  right: Right;
  size: WindowSize;
  theme: ThemeChoice;
  time: Pace;
  data: Loading;
  /** Which launchers the person's PC has, and what it can draw. */
  pc: PcId;
  draws: Draws;
  /** The room of a bot's page that's open. */
  room: RoomId | null;
  /** The task that's being tried. */
  task: TaskId | null;
  /** D10: which option a job is made in. */
  make: Making;
  /** How the app moves and looks, as the tuning panel sets it. */
  tuning: Tuning;
  /** Whether the bar's second row is open, which it is in the user's own file at first, and the tuning panel. */
  tools: boolean;
  panel: boolean;
  /** Whether a click on a part of the app copies its name. */
  names: boolean;
}

/** One choice's values with their names, in the bar's order. */
export type Values<T extends string> = readonly { value: T; label: string }[];

export const PEOPLE: Values<Persona> = [
  { value: "new", label: "A new friend" },
  { value: "user", label: "A Member" },
  { value: "admin", label: "The Owner" },
];
export const ROLES: Values<NewRole> = [
  { value: "member", label: "Member" },
  { value: "admin", label: "Admin" },
  { value: "owner", label: "Owner" },
];
export const RIGHTS: Values<Right> = [
  { value: "view", label: "View" },
  { value: "control", label: "Control" },
  { value: "manage", label: "Manage" },
];
export const PCS: Values<PcId> = [
  { value: "prism", label: "Prism and the official launcher" },
  { value: "official", label: "Only the official launcher" },
  { value: "modrinth", label: "Modrinth" },
  { value: "curseforge", label: "CurseForge" },
  { value: "lunar", label: "Lunar" },
  { value: "norisk", label: "NoRisk" },
  { value: "atlauncher", label: "ATLauncher" },
  { value: "multimc", label: "MultiMC, without an installer" },
  { value: "nothing", label: "Nothing found" },
];
export const SIZES: Values<WindowSize> = [
  { value: "800", label: "800×600" },
  { value: "1100", label: "1100×720" },
  { value: "fill", label: "Fill" },
];
export const THEMES: Values<ThemeChoice> = [
  { value: "system", label: "Like Windows" },
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
];
export const PACES: Values<Pace> = [
  { value: "real", label: "Real" },
  { value: "fast", label: "Fast" },
];
/** How many of the clock's seconds pass in a real one: fast, five minutes pass in twenty seconds. */
export const SPEEDS: Record<Pace, number> = { fast: 15, real: 1 };
export const DATA: Values<Loading> = [
  { value: "here", label: "Here" },
  { value: "loading", label: "Still loading" },
  { value: "failed", label: "Doesn't come" },
];
export const DRAWS: Values<Draws> = [
  { value: "well", label: "Well" },
  { value: "slowly", label: "Slowly" },
  { value: "not", label: "Not at all" },
];

export const MAKINGS: Values<Making> = [
  { value: "list", label: "A: a list" },
  { value: "page", label: "B: on the page" },
];

/** `raw` as one of `values`, or null. */
export function known<T extends string>(values: Values<T>, raw: unknown): T | null {
  return values.find((one) => one.value === raw)?.value ?? null;
}

/** The theme a link without a hash opens in, and Reset goes back to. */
export const DECIDED = { theme: "system" } as const;

const asRoom = (raw: string | null): RoomId | null => ROOM_IDS.find((one) => one === raw) ?? null;

/** The choices `hash` names. */
export function parseChoices(hash: string): Choices {
  const given = new URLSearchParams(hash.replace(/^#/, ""));
  const raw = given.get("task");
  // A friend's file begins with the first task, and says so; the user's own with the whole fleet.
  const isPlain = [...given].length === 0 && !HAS_TEXTURES;
  const task = isTask(raw) ? raw : isPlain ? "1" : null;
  return {
    who: task === null ? (known(PEOPLE, given.get("who")) ?? "admin") : TASKS[task].who,
    role: known(ROLES, given.get("role")) ?? "member",
    right: known(RIGHTS, given.get("right")) ?? "manage",
    size: known(SIZES, given.get("w")) ?? "1100",
    theme: known(THEMES, given.get("t")) ?? DECIDED.theme,
    time: known(PACES, given.get("time")) ?? "real",
    data: known(DATA, given.get("data")) ?? "here",
    pc: known(PCS, given.get("pc")) ?? "prism",
    draws: known(DRAWS, given.get("draws")) ?? "well",
    room: asRoom(given.get("room")),
    task,
    make: known(MAKINGS, given.get("make")) ?? "list",
    tuning: parseTuning(given.get("tune")),
    tools: HAS_TEXTURES ? given.get("tools") !== "closed" : given.get("tools") === "open",
    panel: given.get("panel") === "open",
    names: given.get("names") === "on",
  };
}

const PARAMETERS: Readonly<Record<string, (value: string) => boolean>> = {
  who: (value) => known(PEOPLE, value) !== null,
  role: (value) => known(ROLES, value) !== null,
  right: (value) => known(RIGHTS, value) !== null,
  w: (value) => known(SIZES, value) !== null,
  t: (value) => known(THEMES, value) !== null,
  time: (value) => known(PACES, value) !== null,
  data: (value) => known(DATA, value) !== null,
  pc: (value) => known(PCS, value) !== null,
  draws: (value) => known(DRAWS, value) !== null,
  room: (value) => asRoom(value) !== null,
  task: isTask,
  make: (value) => known(MAKINGS, value) !== null,
  tune: (value) => unreadTuning(value).length === 0,
  tools: (value) => value === "open" || value === "closed",
  panel: (value) => value === "open",
  names: (value) => value === "on",
};

/**
 * What `hash` says that isn't understood. A person's old link still opens, without it; a script that takes
 * pictures must stop, or it would show something else than it says.
 */
export function unreadOf(hash: string): readonly string[] {
  return [...new URLSearchParams(hash.replace(/^#/, ""))]
    .filter(([key, value]) => PARAMETERS[key]?.(value) !== true)
    .map(([key, value]) => `${key}=${value}`);
}

/** `choices` as the URL's hash: what everybody sees of it always, and the rest where it isn't as at first. */
export function formatChoices(choices: Choices): string {
  const { who, role, right, size, theme, time, data, pc, draws, room, task } = choices;
  const tune = formatTuning(choices.tuning);
  const given: readonly [string, string, boolean][] = [
    ["who", who, true],
    ["role", role, who === "new"],
    ["right", right, who !== "new" && right !== "manage"],
    ["w", size, true],
    ["t", theme, true],
    ["time", time, time !== "real"],
    ["data", data, data !== "here"],
    ["pc", pc, pc !== "prism"],
    ["draws", draws, draws !== "well"],
    ["room", room ?? "", room !== null],
    ["task", task ?? "", task !== null],
    ["make", choices.make, choices.make !== "list"],
    ["tune", tune, tune !== ""],
    ["tools", choices.tools ? "open" : "closed", choices.tools !== HAS_TEXTURES],
    ["panel", "open", choices.panel],
    ["names", "on", choices.names],
  ];
  return `#${given
    .filter(([, , isThere]) => isThere)
    .map(([key, value]) => `${key}=${value}`)
    .join("&")}`;
}

/** The URL's choices, and how to change some of them. */
export function useChoices(): [Choices, (change: Partial<Choices>) => void] {
  const [choices, setChoices] = useState(() => parseChoices(window.location.hash));
  useEffect(() => {
    const read = () => setChoices(parseChoices(window.location.hash));
    window.addEventListener("hashchange", read);
    return () => window.removeEventListener("hashchange", read);
  }, []);
  // The PC's own setting for less motion counts from the moment it changes.
  useEffect(() => {
    const follow = ({ matches }: MediaQueryListEvent) =>
      setChoices((now) => ({ ...now, tuning: { ...now.tuning, reduceMotion: matches } }));
    PC_REDUCES.addEventListener("change", follow);
    return () => PC_REDUCES.removeEventListener("change", follow);
  }, []);
  // For the scripts (scripts/edge.mjs), before the address is written anew.
  useEffect(() => {
    document.documentElement.dataset.unread = unreadOf(window.location.hash).join(" ");
  }, []);
  // Replaced, not pushed: the browser's Back leaves the prototype instead of undoing the bar.
  useEffect(() => {
    window.history.replaceState(null, "", formatChoices(choices));
  }, [choices]);
  const change = useCallback(
    (some: Partial<Choices>) => setChoices((now) => ({ ...now, ...some })),
    [],
  );
  return [choices, change];
}
