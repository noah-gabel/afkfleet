// D4: what the tuning panel sets for the bot's page, the same in all three options: which of the sidebar's
// values show, who may move an item and who wins against the job, and the live view's start. It's in the
// URL's hash (`page=values:balance.ping,view:on`), and only what differs from the start.
import { createContext, useContext } from "react";

/** The nine lines of HugoSMP's sidebar, in its order. */
export const VALUE_IDS = [
  "balance",
  "gems",
  "stars",
  "kills",
  "deaths",
  "clan",
  "ping",
  "keyall",
  "played",
] as const;
export type ValueId = (typeof VALUE_IDS)[number];

/** What each is called here: the server's own name for it is its label. */
export const VALUE_NAMES: Readonly<Record<ValueId, string>> = {
  balance: "Balance",
  gems: "Gems",
  stars: "Stars",
  kills: "Kills",
  deaths: "Deaths",
  clan: "Clan",
  ping: "Ping",
  keyall: "Keyall",
  played: "Play time",
};

/** The switches with a few values each; the first is the start. */
export const SWITCHES = {
  /** The edition's badge: always, or only where the fleet has both. */
  editions: ["always", "both"],
  /** Which right moves an item. */
  moving: ["control", "manage"],
  /** The job uses the inventory just then: the move waits, the job wins, or it's paused for the move. */
  busy: ["wait", "refuse", "pause"],
  /** Where the bot stands: in sight, or behind a press. */
  place: ["sight", "asked"],
  /** A bot that has left its server: only that it isn't online, or what it had then. */
  stopped: ["gone", "last"],
  /** Who gets the live view of a bot somebody shared: it shows where the bot stands. */
  viewers: ["manage", "everyone"],
  /** Whether the live view is on when the page opens. */
  view: ["off", "on"],
  ground: ["moving", "dark", "bright"],
  /** Health and hunger on the overview's cards. */
  vitals: ["on", "off"],
} as const;
export type SwitchId = keyof typeof SWITCHES;

type Switches = { [K in SwitchId]: (typeof SWITCHES)[K][number] };
export interface PageSwitches extends Switches {
  /** The values the page shows. */
  values: readonly ValueId[];
  /** The values a card of the overview shows. */
  cards: readonly ValueId[];
}
export type JobRule = PageSwitches["busy"];
export type Ground = PageSwitches["ground"];

export const PAGE_START: PageSwitches = {
  values: ["balance", "stars"],
  cards: ["balance"],
  editions: "always",
  moving: "control",
  busy: "wait",
  place: "sight",
  stopped: "gone",
  viewers: "manage",
  view: "off",
  ground: "moving",
  vitals: "on",
};

/** What the user decided for D4 on 2026-12-28, where another topic shows that page. */
export const PAGE_DECIDED: PageSwitches = {
  ...PAGE_START,
  values: ["balance", "stars", "ping", "played"],
  place: "asked",
};

const LISTS = ["values", "cards"] as const;
type ListId = (typeof LISTS)[number];
const NONE = "none";

const isList = (key: string): key is ListId => LISTS.some((one) => one === key);
const isSwitch = (key: string): key is SwitchId => Object.hasOwn(SWITCHES, key);
const isValue = (value: string): value is ValueId => VALUE_IDS.some((one) => one === value);
/** `ids` in the sidebar's own order. */
export const inSidebar = (ids: readonly ValueId[]): readonly ValueId[] =>
  VALUE_IDS.filter((id) => ids.includes(id));

/** What one part of the hash's text sets; null if it isn't understood. */
function read(part: string): Partial<PageSwitches> | null {
  const [key = "", raw = ""] = part.split(":");
  if (isList(key)) {
    const given = raw === NONE ? [] : raw.split(".");
    return given.every(isValue) ? { [key]: inSidebar(given.filter(isValue)) } : null;
  }
  const values: readonly string[] = isSwitch(key) ? SWITCHES[key] : [];
  return values.includes(raw) ? { [key]: raw } : null;
}

const parts = (text: string): readonly string[] => (text === "" ? [] : text.split(","));

/** What of `text` isn't understood. */
export const unreadPage = (text: string): readonly string[] =>
  parts(text).filter((part) => read(part) === null);

/** The switches `text` sets, over the start. */
export const parsePage = (text: string | null): PageSwitches =>
  Object.assign({ ...PAGE_START }, ...parts(text ?? "").map(read));

const listed = (ids: readonly ValueId[]) => (ids.length === 0 ? NONE : ids.join("."));

/** What differs from the start, for the hash and for the settings' text. */
export function formatPage(page: PageSwitches): string {
  const lists = LISTS.filter((key) => listed(page[key]) !== listed(PAGE_START[key])).map(
    (key) => `${key}:${listed(page[key])}`,
  );
  const switches = (Object.keys(SWITCHES) as SwitchId[])
    .filter((key) => page[key] !== PAGE_START[key])
    .map((key) => `${key}:${page[key]}`);
  return [...lists, ...switches].join(",");
}

/** Option C's rooms, which a link can open. */
export const ROOM_IDS = ["job", "inventory", "chat", "view"] as const;
export type RoomId = (typeof ROOM_IDS)[number];

/** The switches inside the app window, and the room that's open, which the link names; null in the other topics. */
export const BotPageContext = createContext<{
  page: PageSwitches;
  room: RoomId | null;
  setRoom: (room: RoomId) => void;
} | null>(null);

/** The switches of D4's page, which D5 has as they start; null in the other topics. */
export const usePageSwitches = (): PageSwitches | null => useContext(BotPageContext)?.page ?? null;

/** Option C's open room, the job's at first. It stays open from one bot to the next. */
export function useRoom(): [RoomId, (room: RoomId) => void] {
  const held = useContext(BotPageContext);
  return [held?.room ?? "job", held?.setRoom ?? (() => {})];
}

/**
 * Whether where the bot stands is in sight on its page, which one press decides for all of it: the line of
 * its own, and the spot on its job's card. Null outside D4's page, where nothing hides it.
 */
export const PlaceContext = createContext<{
  isShown: boolean;
  setShown: (shown: boolean) => void;
} | null>(null);

/** Whether the coordinates may be in sight here. */
export const usePlaceShown = (): boolean => useContext(PlaceContext)?.isShown ?? true;
