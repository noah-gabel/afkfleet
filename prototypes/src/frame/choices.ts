// The prototype bar's choices, kept in the URL's hash (`#topic=d3&o=c&look=2&m=2&who=user&w=800&t=dark`),
// so a link or a reload keeps them, also from `file://`. A value the hash doesn't know falls back to the
// default: look 2 and motion 2 in the dark, as the user decided (D2-1, D2-3).
import { useCallback, useEffect, useState } from "react";
import type { MovesId } from "../shared/motion/styles";
import { STYLES } from "../shared/motion/styles";
import type { PcId } from "../shared/world/setup";
import type { Persona } from "../shared/world/types";
import { type AlternativeId, inOrder, isAlternative } from "./alternatives";
import { CHAT_START, type ChatSwitches, formatChat, parseChat, unreadChat } from "./chat";
import { LOOK_NAMES, type LookId, PC_REDUCES } from "./looks";
import {
  formatPage,
  PAGE_START,
  type PageSwitches,
  parsePage,
  ROOM_IDS,
  type RoomId,
  unreadPage,
} from "./page";
import { formatTuning, parseTuning, type Tuning, unreadTuning } from "./tuning";
import {
  formatView,
  type PlayingWay,
  parseView,
  unreadView,
  VIEW_START,
  type ViewSwitches,
} from "./view";

/**
 * What's shown: D1's structures, D3's ways to say what a bot does, D4's bot page, D5's chat and D7's live
 * view, each to be chosen between, or D6's first run and D9's server presets, which are decided and have no
 * options.
 */
export type Topic = "d1" | "d3" | "d4" | "d5" | "d6" | "d7" | "d8" | "d9";
/** The structures of D1: the first three, D, the mix their reviews pointed to, and E, the user's. */
export type OptionId = "a" | "b" | "c" | "d" | "e";
/** D3's three options, all inside D1's option E. */
export type ActivityOption = "a" | "b" | "c";
/** D4's three, all inside D1's option E and with D3's option A. */
export type PageOption = "a" | "b" | "c";
/** D5's three, all in the chat's room of D4's option C. */
export type ChatOption = "a" | "b" | "c" | "d";
/** D7's three, all in the live view's room there. */
export type ViewOption = "a" | "b" | "c";
/** D6: what a new friend is on the server. Only the Owner's accounts need nobody's approval. */
export type NewRole = "member" | "admin" | "owner";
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
  /** One of the topic's options; D6 and D9 have none. */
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
  /** D6's alone: who the new friend is, and what their PC has. */
  role: NewRole;
  pc: PcId;
  /** D4's alone: the switches of the bot's page, and the room of option C a link opens. */
  page: PageSwitches;
  room: RoomId | null;
  /** D5's alone: the switches of the chat. */
  chat: ChatSwitches;
  /** D7's alone: the switches of the live view, and where the app says that somebody plays. */
  view: ViewSwitches;
  playing: PlayingWay;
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
  { value: "d4", label: "D4 · The bot's page" },
  { value: "d5", label: "D5 · Chat" },
  { value: "d6", label: "D6 · First run" },
  { value: "d7", label: "D7 · Live view and playing" },
  { value: "d8", label: "D8 · Bedrock accounts" },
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
export const PAGE_OPTIONS: Values<PageOption> = [
  { value: "a", label: "A · The board" },
  { value: "b", label: "B · The game's screen" },
  { value: "c", label: "C · One glance, then rooms" },
];
/** D5-10: the user chose B, the channels. The other three were tried and aren't offered any more. */
export const CHAT_OPTIONS: Values<ChatOption> = [{ value: "b", label: "The chat, as decided" }];
/**
 * D7-1: the user chose C, with the bot's eyes large. A and B were tried and aren't offered any more; a link
 * with `o=a` or `o=b` still opens them, for the pictures and checks of the rounds before.
 */
export const VIEW_OPTIONS: Values<ViewOption> = [
  { value: "a", label: "A · Through its eyes" },
  { value: "b", label: "B · From outside" },
  { value: "c", label: "C · A map and a window" },
];
/** D8: what a person is told about a Bedrock account, and when. Option B was left out (D8-2). */
export type BedrockOption = "a" | "c";
export const BEDROCK_OPTIONS: Values<BedrockOption> = [
  { value: "a", label: "A · Told once, before linking" },
  { value: "c", label: "C · What works here" },
];
export const PLAYING: Values<PlayingWay> = [
  { value: "page", label: "On the page" },
  { value: "screen", label: "A screen of its own" },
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
  { value: "curseforge", label: "CurseForge" },
  { value: "lunar", label: "Lunar" },
  { value: "norisk", label: "NoRisk" },
  { value: "atlauncher", label: "ATLauncher" },
  { value: "multimc", label: "MultiMC, without an installer" },
  { value: "nothing", label: "Nothing found" },
];
const PEOPLE: Values<Persona> = [
  { value: "new", label: "New friend" },
  { value: "user", label: "Normal user" },
  { value: "admin", label: "Admin and script author" },
];
/** In D5 the person is the fleet's Owner, or a Member who looks at the same bots. */
const IN_THE_CHAT: Values<Persona> = [
  { value: "admin", label: "Owner" },
  { value: "user", label: "Member" },
];
/** In D7 too, and there what they may do is a choice of its own. */
const THE_OWNER: Values<Persona> = [{ value: "admin", label: "Owner" }];
/** Who `topic` can be seen by. */
export const peopleOf = (topic: Topic): Values<Persona> =>
  topic === "d5" ? IN_THE_CHAT : topic === "d7" ? THE_OWNER : PEOPLE;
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
/** In D7 it's about the page's own bot: the Owner's, or shared with that much. */
const RIGHTS_IN_D7: Values<Right> = [
  { value: "manage", label: "Manage" },
  { value: "control", label: "Control" },
  { value: "view", label: "View" },
];
/** Who sees D7's page: with Manage it may be the Owner, or a friend the bot is shared with. */
export type Viewer = "owner" | "friend" | "control" | "view";
export const VIEWERS: Values<Viewer> = [
  { value: "owner", label: "Manage (the Owner)" },
  { value: "friend", label: "Manage (a friend)" },
  { value: "control", label: "Control" },
  { value: "view", label: "View" },
];
export const viewerOf = ({ right, view }: Pick<Choices, "right" | "view">): Viewer =>
  right !== "manage" ? right : view.whose === "own" ? "owner" : "friend";
/** What the bar changes for `viewer`. */
export const asViewer = (viewer: Viewer, view: ViewSwitches): Pick<Choices, "right" | "view"> => ({
  right: viewer === "owner" || viewer === "friend" ? "manage" : viewer,
  view: { ...view, whose: viewer === "friend" ? "shared" : "own" },
});

/**
 * Whether `topic` has D9's presets in it, and with them every right on a shared bot: D6, D4, D5 and D7 are
 * built on it.
 */
export const hasPresets = (topic: Topic): boolean => ["d9", "d7", "d6", "d5", "d4"].includes(topic);

/** The rights `topic` has screens for. */
export const rightsOf = (topic: Topic): Values<Right> =>
  topic === "d7" ? RIGHTS_IN_D7 : hasPresets(topic) ? RIGHTS_IN_D9 : RIGHTS;
/** The one `topic` opens with. */
const firstRightOf = (topic: Topic): Right => (topic === "d7" ? "manage" : "control");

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
  return {
    d1: OPTIONS,
    d3: ACTIVITY_OPTIONS,
    d4: PAGE_OPTIONS,
    d5: [],
    d6: [],
    d7: [],
    d8: BEDROCK_OPTIONS,
    d9: [],
  }[topic];
}

/** `option` as one of D3's, the first where it's only D1's. */
export function activityOption(option: OptionId): ActivityOption {
  return known(ACTIVITY_OPTIONS, option) ?? "a";
}

/** `option` as one of D4's. */
export function pageOption(option: OptionId): PageOption {
  return known(PAGE_OPTIONS, option) ?? "a";
}

/** `option` as one of D5's. */
export function chatOption(option: OptionId): ChatOption {
  return known(CHAT_OPTIONS, option) ?? "b";
}

/** `option` as one of D8's. */
export function bedrockOption(option: OptionId): BedrockOption {
  return known(BEDROCK_OPTIONS, option) ?? "a";
}

/** `option` as one of D7's. */
export function viewOption(option: OptionId): ViewOption {
  return known(VIEW_OPTIONS, option) ?? "c";
}

/** The option `topic` opens with where the bar offers none: D7's decided room. */
const decidedOf = (topic: Topic): OptionId => (topic === "d7" ? "c" : "a");
/** What `raw` is as an option of `topic`, with D7's two that only a link opens. */
const optionOf = (topic: Topic, raw: unknown): OptionId | null =>
  known(optionsOf(topic), raw) ?? (topic === "d7" ? known(VIEW_OPTIONS, raw) : null);

/** Who `topic` opens for where nobody is named: the first run is a new friend's, the chat the Owner's. */
const firstPersonOf = (topic: Topic): Persona =>
  topic === "d6" ? "new" : topic === "d5" || topic === "d7" ? "admin" : "user";

/** Whether `topic` is about how fast something goes: a chat's lines, or somebody who walks. */
const isAsItIs = (topic: Topic): boolean => topic === "d5" || topic === "d7";
/** How fast `topic`'s clock goes at first. */
const firstPaceOf = (topic: Topic): Pace => (isAsItIs(topic) ? "real" : "fast");

/** The room `topic` opens; null for the first one. */
const firstRoomOf = (topic: Topic): RoomId | null =>
  topic === "d5" ? "chat" : topic === "d7" ? "view" : null;

/** Whether `topic` shows a bot's page with rooms. */
const hasRooms = (topic: Topic): boolean => ["d4", "d5", "d7"].includes(topic);

/** What a link without a hash opens, and what Reset goes back to. */
export const DECIDED = { look: "2", moves: "2", theme: "dark" } as const;

const asRoom = (raw: string | null): RoomId | null => ROOM_IDS.find((one) => one === raw) ?? null;

/** The choices `hash` names. */
export function parseChoices(hash: string): Choices {
  const given = new URLSearchParams(hash.replace(/^#/, ""));
  const topic = known(TOPICS, given.get("topic")) ?? FIRST_TOPIC;
  const only = known(optionsOf(topic), given.get("only"));
  const look = known(LOOK_NAMES, given.get("look")) ?? DECIDED.look;
  const moves = known(MOVES, given.get("m")) ?? DECIDED.moves;
  return {
    topic,
    option:
      only ?? optionOf(topic, given.get("o")) ?? optionsOf(topic)[0]?.value ?? decidedOf(topic),
    look,
    moves,
    lab: given.get("lab") === "open",
    who: known(peopleOf(topic), given.get("who")) ?? firstPersonOf(topic),
    size: known(SIZES, given.get("w")) ?? "1100",
    theme: known(THEMES, given.get("t")) ?? DECIDED.theme,
    preset: known(PRESETS, given.get("p")) ?? "on",
    right: known(rightsOf(topic), given.get("right")) ?? firstRightOf(topic),
    time: known(PACES, given.get("time")) ?? firstPaceOf(topic),
    role: known(ROLES, given.get("role")) ?? "member",
    pc: known(PCS, given.get("pc")) ?? "prism",
    page: topic === "d4" ? parsePage(given.get("page")) : PAGE_START,
    room: (hasRooms(topic) ? asRoom(given.get("room")) : null) ?? firstRoomOf(topic),
    chat: topic === "d5" ? parseChat(given.get("chat")) : CHAT_START,
    view: topic === "d7" ? parseView(given.get("view")) : VIEW_START,
    playing: (topic === "d7" ? known(PLAYING, given.get("playing")) : null) ?? "page",
    tuning: parseTuning(given.get("tune"), look),
    alternatives: inOrder((given.get("alt") ?? "").split(",").filter(isAlternative)),
    panel: given.get("panel") === "open",
    names: given.get("names") === "on",
    only,
  };
}

/** Whether what the person's PC has is part of `topic`: which Minecraft there is to play with. */
const hasPc = (topic: Topic): boolean => topic === "d6" || topic === "d7";

const PARAMETERS: Readonly<Record<string, (value: string, topic: Topic) => boolean>> = {
  topic: (value) => known(TOPICS, value) !== null,
  o: (value, topic) => optionOf(topic, value) !== null,
  only: (value, topic) => known(optionsOf(topic), value) !== null,
  look: (value) => known(LOOK_NAMES, value) !== null,
  m: (value) => known(MOVES, value) !== null,
  who: (value, topic) => known(peopleOf(topic), value) !== null,
  w: (value) => known(SIZES, value) !== null,
  t: (value) => known(THEMES, value) !== null,
  p: (value, topic) => !hasPresets(topic) && known(PRESETS, value) !== null,
  right: (value, topic) => known(rightsOf(topic), value) !== null,
  time: (value) => known(PACES, value) !== null,
  role: (value, topic) => topic === "d6" && known(ROLES, value) !== null,
  pc: (value, topic) => hasPc(topic) && known(PCS, value) !== null,
  page: (value, topic) => topic === "d4" && unreadPage(value).length === 0,
  room: (value, topic) => hasRooms(topic) && asRoom(value) !== null,
  chat: (value, topic) => topic === "d5" && unreadChat(value).length === 0,
  view: (value, topic) => topic === "d7" && unreadView(value).length === 0,
  playing: (value, topic) => topic === "d7" && known(PLAYING, value) !== null,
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
  const { panel, names, right, alternatives, role, pc, room } = choices;
  const first =
    optionsOf(topic).length === 0
      ? option === decidedOf(topic) || optionOf(topic, option) === null
        ? ""
        : `&o=${option}`
      : only === null
        ? `&o=${option}`
        : `&only=${only}`;
  const last =
    topic === "d1"
      ? ""
      : `${hasPresets(topic) ? "" : `&p=${preset}`}&right=${right}&time=${time}${
          topic === "d6" ? `&role=${role}&pc=${pc}` : topic === "d7" ? `&pc=${pc}` : ""
        }`;
  const switched = topic === "d4" ? formatPage(choices.page) : "";
  const inChat = topic === "d5" ? formatChat(choices.chat) : "";
  const inView = topic === "d7" ? formatView(choices.view) : "";
  const page = `${switched === "" ? "" : `&page=${switched}`}${
    hasRooms(topic) && room !== null ? `&room=${room}` : ""
  }${inChat === "" ? "" : `&chat=${inChat}`}${inView === "" ? "" : `&view=${inView}`}${
    topic === "d7" ? `&playing=${choices.playing}` : ""
  }`;
  const tune = formatTuning(look, choices.tuning);
  const alt = alternatives.length === 0 ? "" : `&alt=${alternatives.join(",")}`;
  const frame = `${lab ? "&lab=open" : ""}${panel ? "&panel=open" : ""}${names ? "&names=on" : ""}`;
  return `#topic=${topic}${first}&look=${look}&m=${moves}&who=${who}&w=${size}&t=${theme}${last}${page}${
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
        // D6 is about somebody new, whoever was looking at the topic before, and D4 about a bot that's there.
        who:
          isNew && next.topic === "d6"
            ? "new"
            : isNew && (next.topic === "d5" || next.topic === "d7")
              ? "admin"
              : isNew && next.topic === "d4" && next.who === "new"
                ? "user"
                : next.who,
        // These are about how fast something goes: their clocks go at the real pace, unless one says so.
        time:
          isNew && (isAsItIs(next.topic) || isAsItIs(now.topic))
            ? firstPaceOf(next.topic)
            : next.time,
        // Another option starts the task again, on the first room.
        room:
          !isNew && hasRooms(next.topic) && next.option === now.option
            ? (next.room ?? firstRoomOf(next.topic))
            : firstRoomOf(next.topic),
        option:
          (isNew ? null : optionOf(next.topic, next.option)) ??
          known(optionsOf(next.topic), next.option) ??
          decidedOf(next.topic),
        // A right on what others shared is another thing than the right on the page's own bot.
        right:
          isNew && (next.topic === "d7" || now.topic === "d7")
            ? firstRightOf(next.topic)
            : (known(rightsOf(next.topic), next.right) ?? firstRightOf(next.topic)),
      };
    });
  }, []);
  return [choices, change];
}
