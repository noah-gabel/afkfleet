// The prototype bar's choices, kept in the URL's hash (`#topic=d3&o=c&look=2&m=2&who=user&w=800&t=dark`),
// so a link or a reload keeps them, also from `file://`. A value the hash doesn't know falls back to the
// default: look 2 and motion 2 in the dark, as the user decided (D2-1, D2-3).
import { useCallback, useEffect, useState } from "react";
import type { MovesId } from "../shared/motion/styles";
import { STYLES } from "../shared/motion/styles";
import type { PcId } from "../shared/world/setup";
import type { Persona } from "../shared/world/types";
import { type AlternativeId, inOrder, isAlternative } from "./alternatives";
import { LOOK_NAMES, type LookId, PC_REDUCES } from "./looks";
import { formatTuning, parseTuning, type Tuning, unreadTuning } from "./tuning";

/**
 * What's shown: D1's structures, D3's ways to say what a bot does and D6's first run, each to be chosen
 * between, or D9's server presets, which are decided and have no options.
 */
export type Topic = "d1" | "d3" | "d6" | "d9";
/** The structures of D1: the first three, D, the mix their reviews pointed to, and E, the user's. */
export type OptionId = "a" | "b" | "c" | "d" | "e";
/** D3's three options, all inside D1's option E. */
export type ActivityOption = "a" | "b" | "c";
/** D6's three, D, the one their reviews led to, and E, the user's; each around D9 as it was decided. */
export type SetupOption = "a" | "b" | "c" | "d" | "e";
/** D6: the pages before anybody is signed in, as they were or new. It goes with every option. */
export type FirstScreens = "old" | "new";
/** D6: what a new friend is on the server. Only the Owner's accounts need nobody's approval. */
export type NewRole = "member" | "admin" | "owner";
/** D6: how Prism's instance is told: by a shortcut, by its folder's name, or by either. */
export type InstanceWay = "shortcut" | "name" | "both";
/** The app window's size. */
export type WindowSize = "800" | "1100" | "fill";
/** The app's theme. */
export type Theme = "light" | "dark";
/** Whether the person switched the HugoSMP preset on in their app (D1-3). */
export type PresetSwitch = "on" | "off";

/** What the signed-in person may do with the bots others shared with them: D3-8 splits it here. */
export type Right = "view" | "control" | "manage";

/** How fast the fake world's clock runs. */
export type Pace = "fast" | "real";

/** What the bar holds. */
export interface Choices {
  topic: Topic;
  /** One of the topic's options; D9 has none. */
  option: OptionId;
  /** Which of D2's looks is on, over every topic and option. */
  look: LookId;
  /** The style everything moves in, whatever the look. */
  moves: MovesId;
  /** Whether the motion lab is open in the app's place. */
  lab: boolean;
  who: Persona;
  size: WindowSize;
  theme: Theme;
  /** D3's alone: D1 looks as if it were on, and D9 has no switch. */
  preset: PresetSwitch;
  /** Not in D1. */
  right: Right;
  /** Not in D1, which always goes at the real pace. */
  time: Pace;
  /** D6's alone: who the new friend is, what their PC has, and how an instance is told. */
  role: NewRole;
  pc: PcId;
  instance: InstanceWay;
  first: FirstScreens;
  /** How the app moves and looks, as the tuning panel sets it over the look's own values. */
  tuning: Tuning;
  /** Which of the panel's alternatives to the user's own version are on, in its order. */
  alternatives: readonly AlternativeId[];
  /** Whether the tuning panel is open. */
  panel: boolean;
  /** Whether a click on a part of the app copies its name. */
  names: boolean;
  /** With `only=a` the bar hides the topic and the option: a friend tests one and sees no other. */
  only: OptionId | null;
}

/** One choice's values with their names, in the bar's order. */
export type Values<T extends string> = readonly { value: T; label: string }[];

export const TOPICS: Values<Topic> = [
  { value: "d1", label: "D1 · Structure" },
  { value: "d3", label: "D3 · What a bot does" },
  { value: "d6", label: "D6 · First run" },
  { value: "d9", label: "D9 · Presets" },
];
/** What a bare link opens. */
const FIRST_TOPIC: Topic = "d9";
export const OPTIONS: Values<OptionId> = [
  { value: "a", label: "A · Bots home" },
  { value: "b", label: "B · Bot rail" },
  { value: "c", label: "C · Server board" },
  { value: "d", label: "D · Bots list" },
  { value: "e", label: "E · Rail and list" },
];
export const ACTIVITY_OPTIONS: Values<ActivityOption> = [
  { value: "a", label: "A · Jobs" },
  { value: "b", label: "B · Templates" },
  { value: "c", label: "C · Routine" },
];
export const SETUP_OPTIONS: Values<SetupOption> = [
  { value: "a", label: "A · One guide" },
  { value: "b", label: "B · A list" },
  { value: "c", label: "C · When needed" },
  { value: "d", label: "D · One card" },
  { value: "e", label: "E · Guide, then a card" },
];
export const FIRST_SCREENS: Values<FirstScreens> = [
  { value: "old", label: "As they were" },
  { value: "new", label: "New" },
];
export const ROLES: Values<NewRole> = [
  { value: "member", label: "Member" },
  { value: "admin", label: "Admin" },
  { value: "owner", label: "Owner" },
];
export const PCS: Values<PcId> = [
  { value: "prism", label: "Prism and the official launcher" },
  { value: "official", label: "Only the official launcher" },
  { value: "modrinth", label: "Modrinth" },
  { value: "lunar", label: "Lunar" },
  { value: "norisk", label: "NoRisk" },
  { value: "atlauncher", label: "ATLauncher" },
  { value: "multimc", label: "MultiMC, without an installer" },
  { value: "nothing", label: "Nothing found" },
];
export const INSTANCE_WAYS: Values<InstanceWay> = [
  { value: "shortcut", label: "A shortcut" },
  { value: "name", label: "A typed name" },
  { value: "both", label: "Both" },
];
export const PEOPLE: Values<Persona> = [
  { value: "new", label: "New friend" },
  { value: "user", label: "Normal user" },
  { value: "admin", label: "Admin and script author" },
];
export const SIZES: Values<WindowSize> = [
  { value: "800", label: "800×600" },
  { value: "1100", label: "1100×720" },
  { value: "fill", label: "Fill" },
];
export const MOVES: Values<MovesId> = (["1", "2", "3"] as const).map((value) => ({
  value,
  label: `${value} · ${STYLES[value].name}`,
}));
export const THEMES: Values<Theme> = [
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
];
export const PRESETS: Values<PresetSwitch> = [
  { value: "on", label: "On" },
  { value: "off", label: "Off" },
];

const RIGHTS: Values<Right> = [
  { value: "control", label: "Control" },
  { value: "manage", label: "Manage" },
];
const RIGHTS_IN_D9: Values<Right> = [{ value: "view", label: "View" }, ...RIGHTS];

/** Whether `topic` has D9's presets in it, and with them every right on a shared bot: D6 is built on it. */
export const hasPresets = (topic: Topic): boolean => topic === "d9" || topic === "d6";

/** The rights `topic` has screens for. */
export const rightsOf = (topic: Topic): Values<Right> =>
  hasPresets(topic) ? RIGHTS_IN_D9 : RIGHTS;

export const PACES: Values<Pace> = [
  { value: "fast", label: "Fast" },
  { value: "real", label: "Real" },
];
/** How many of the clock's seconds pass in a real one: fast, five minutes pass in twenty seconds. */
export const SPEEDS: Record<Pace, number> = { fast: 15, real: 1 };

/** `raw` as one of `values`, or null. */
export function known<T extends string>(values: Values<T>, raw: unknown): T | null {
  return values.find((one) => one.value === raw)?.value ?? null;
}

/** The options `topic` offers; none where it's decided. */
export function optionsOf(topic: Topic): Values<OptionId> {
  return { d1: OPTIONS, d3: ACTIVITY_OPTIONS, d6: SETUP_OPTIONS, d9: [] }[topic];
}

/** `option` as one of D3's, the first where it's only D1's. */
export function activityOption(option: OptionId): ActivityOption {
  return known(ACTIVITY_OPTIONS, option) ?? "a";
}

/** `option` as one of D6's. */
export function setupOption(option: OptionId): SetupOption {
  return known(SETUP_OPTIONS, option) ?? "a";
}

/** Who `topic` opens for where nobody is named: the first run is a new friend's. */
const firstPersonOf = (topic: Topic): Persona => (topic === "d6" ? "new" : "user");

/** What a link without a hash opens, and what Reset goes back to. */
export const DECIDED = { look: "2", moves: "2", theme: "dark" } as const;

/** The choices `hash` names. */
export function parseChoices(hash: string): Choices {
  const given = new URLSearchParams(hash.replace(/^#/, ""));
  const topic = known(TOPICS, given.get("topic")) ?? FIRST_TOPIC;
  const only = known(optionsOf(topic), given.get("only"));
  const look = known(LOOK_NAMES, given.get("look")) ?? DECIDED.look;
  const moves = known(MOVES, given.get("m")) ?? DECIDED.moves;
  return {
    topic,
    option: only ?? known(optionsOf(topic), given.get("o")) ?? "a",
    look,
    moves,
    lab: given.get("lab") === "open",
    who: known(PEOPLE, given.get("who")) ?? firstPersonOf(topic),
    size: known(SIZES, given.get("w")) ?? "1100",
    theme: known(THEMES, given.get("t")) ?? DECIDED.theme,
    preset: known(PRESETS, given.get("p")) ?? "on",
    right: known(rightsOf(topic), given.get("right")) ?? "control",
    time: known(PACES, given.get("time")) ?? "fast",
    role: known(ROLES, given.get("role")) ?? "member",
    pc: known(PCS, given.get("pc")) ?? "prism",
    instance: known(INSTANCE_WAYS, given.get("inst")) ?? "both",
    first: known(FIRST_SCREENS, given.get("first")) ?? "old",
    tuning: parseTuning(given.get("tune"), look),
    alternatives: inOrder((given.get("alt") ?? "").split(",").filter(isAlternative)),
    panel: given.get("panel") === "open",
    names: given.get("names") === "on",
    only,
  };
}

const PARAMETERS: Readonly<Record<string, (value: string, topic: Topic) => boolean>> = {
  topic: (value) => known(TOPICS, value) !== null,
  o: (value, topic) => known(optionsOf(topic), value) !== null,
  only: (value, topic) => known(optionsOf(topic), value) !== null,
  look: (value) => known(LOOK_NAMES, value) !== null,
  m: (value) => known(MOVES, value) !== null,
  who: (value) => known(PEOPLE, value) !== null,
  w: (value) => known(SIZES, value) !== null,
  t: (value) => known(THEMES, value) !== null,
  p: (value, topic) => !hasPresets(topic) && known(PRESETS, value) !== null,
  right: (value, topic) => known(rightsOf(topic), value) !== null,
  time: (value) => known(PACES, value) !== null,
  role: (value, topic) => topic === "d6" && known(ROLES, value) !== null,
  pc: (value, topic) => topic === "d6" && known(PCS, value) !== null,
  inst: (value, topic) => topic === "d6" && known(INSTANCE_WAYS, value) !== null,
  first: (value, topic) => topic === "d6" && known(FIRST_SCREENS, value) !== null,
  tune: (value) => unreadTuning(value).length === 0,
  alt: (value) => value.split(",").every(isAlternative),
  lab: (value) => value === "open",
  panel: (value) => value === "open",
  names: (value) => value === "on",
};

/**
 * What `hash` says that isn't understood. A person's old link still opens, without it; a script that
 * measures or takes pictures must stop, or it would show something else than it says.
 */
export function unreadOf(hash: string): readonly string[] {
  const given = new URLSearchParams(hash.replace(/^#/, ""));
  const topic = known(TOPICS, given.get("topic")) ?? FIRST_TOPIC;
  return [...given]
    .filter(([key, value]) => PARAMETERS[key]?.(value, topic) !== true)
    .map(([key, value]) => `${key}=${value}`);
}

/** `choices` as the URL's hash. */
export function formatChoices(choices: Choices): string {
  const { topic, option, only, look, moves, lab, who, size, theme, preset, time } = choices;
  const { panel, names, right, alternatives, role, pc, instance } = choices;
  const screens = topic === "d6" ? `&first=${choices.first}` : "";
  const first = topic === "d9" ? "" : only === null ? `&o=${option}` : `&only=${only}`;
  const last =
    topic === "d1"
      ? ""
      : `${hasPresets(topic) ? "" : `&p=${preset}`}&right=${right}&time=${time}${
          topic === "d6" ? `&role=${role}&pc=${pc}&inst=${instance}` : ""
        }`;
  const tune = formatTuning(look, choices.tuning);
  const alt = alternatives.length === 0 ? "" : `&alt=${alternatives.join(",")}`;
  const frame = `${lab ? "&lab=open" : ""}${panel ? "&panel=open" : ""}${names ? "&names=on" : ""}`;
  return `#topic=${topic}${first}${screens}&look=${look}&m=${moves}&who=${who}&w=${size}&t=${theme}${last}${
    tune === "" ? "" : `&tune=${tune}`
  }${alt}${frame}`;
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
  const change = useCallback((some: Partial<Choices>) => {
    setChoices((now) => {
      const next = { ...now, ...some };
      const isNew = next.topic !== now.topic;
      // Another topic starts on its first option, unless it has the one that was open.
      return {
        ...next,
        // D6 is about somebody new, whoever was looking at the topic before.
        who: isNew && next.topic === "d6" ? "new" : next.who,
        option: known(optionsOf(next.topic), next.option) ?? "a",
        right: known(rightsOf(next.topic), next.right) ?? "control",
      };
    });
  }, []);
  return [choices, change];
}
