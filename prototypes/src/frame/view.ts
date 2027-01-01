// D7: what the tuning panel sets for the live view and for playing, in the URL's hash
// (`view=pc:slowly,over:hud`), and only what differs from the start. The three options read the same
// switches; each says which are its own.
import { createContext, useContext } from "react";
import type { ViewOption } from "./choices";

/** The switches; the first value of each is the start, and what's proposed. */
export const VIEW_SWITCHES = {
  edition: ["java", "bedrock"],
  /** Whether a Bedrock bot has the live view and can be played as: in the first version it's neither (T-9). */
  offers: ["not", "built"],
  /** What this PC can draw. */
  pc: ["well", "slowly", "not"],
  /** The person's own Minecraft's textures, which only the user's own file has, or flat colours. */
  pictures: ["textures", "flat"],
  /** Option A: hearts, hotbar and chat over the picture, as the game has them (D4-2). */
  over: ["nothing", "hud"],
  /** How many chunks each way from the bot. */
  reach: ["2", "1", "3"],
  /** All of the machine's views are in use. */
  full: ["again", "line"],
  /** Minutes until a view nobody touches asks whether somebody's still there: 60, the user's (D7-3). */
  asks: ["60", "1", "5", "10", "30"],
  /** Players the game itself would hide: invisible ones. */
  hidden: ["out", "shown"],
  /** The view of a window that can't be seen, such as a minimised one. On a second monitor it goes on (D7-3). */
  background: ["pauses", "goes-on"],
  /** Options A and B on a PC that can't draw their picture. */
  cannot: ["says", "map"],
  /** The room of the live view in a small window. */
  opens: ["room", "filled"],
  /** A bot that was given back away from its spot. */
  after: ["waits", "walks"],
  /** Whether its job has a spot at all. */
  spot: ["has", "none"],
  /** Whether what's known of the server names its worlds. */
  worlds: ["named", "plain"],
  /** "Use where it stands now", which gives up the old spot. */
  here: ["undo", "asks"],
  /** A payout that fell due during a game, once the bot is given back in another world. */
  payout: ["waits", "at-once"],
  /** Its owner, when it has stood away from its spot for an hour. */
  reminder: ["no", "hour"],
  /** The person's game ended without them. */
  own: ["as-set", "page"],
  /** The sentence about the game's own notice on chat messages. */
  notice: ["always", "first"],
  /** No Minecraft: Java Edition on this PC. */
  java: ["says", "hides"],
  /** "Play as this bot" on a bot that waits for a free place in the fleet. */
  free: ["says", "hides"],
  /** That it takes Java Edition, for a Bedrock bot. */
  bedrock: ["small", "asks"],
  /** Which right Stop and Restart take while somebody plays. */
  stop: ["control", "manage"],
  restart: ["manage", "control"],
  /** What others with Manage have while somebody plays: the view, and the place. */
  watch: ["no", "yes"],
  place: ["stays", "goes"],
  /** What's read below Manage of the chat of a time somebody played. */
  chat: ["played", "all"],
  /** Whether the owner reads what changed while somebody else played. */
  changes: ["told", "untold"],
  /** Whose bot it is: the bar's "Your right" sets it, for somebody else who has Manage. */
  whose: ["own", "shared"],
} as const;
export type ViewSwitchId = keyof typeof VIEW_SWITCHES;
export type ViewSwitches = { [K in ViewSwitchId]: (typeof VIEW_SWITCHES)[K][number] };

const IDS = Object.keys(VIEW_SWITCHES) as ViewSwitchId[];

export const VIEW_START: ViewSwitches = {
  edition: "java",
  offers: "not",
  pc: "well",
  pictures: "textures",
  over: "nothing",
  reach: "2",
  full: "again",
  asks: "60",
  hidden: "out",
  background: "pauses",
  cannot: "says",
  opens: "room",
  after: "waits",
  spot: "has",
  worlds: "named",
  here: "undo",
  payout: "waits",
  reminder: "no",
  own: "as-set",
  notice: "always",
  java: "says",
  free: "says",
  bedrock: "small",
  stop: "control",
  restart: "manage",
  watch: "no",
  place: "stays",
  chat: "played",
  changes: "told",
  whose: "own",
};

/** Which options a switch is about; the others are about all three. */
export const ONLY_IN: { readonly [K in ViewSwitchId]?: readonly ViewOption[] } = {
  over: ["a"],
  cannot: ["a", "b"],
};

/** The two parts of the tuning panel these are in; whose bot it is has its place in the bar. */
export const VIEW_PARTS: Readonly<Record<"view" | "playing", readonly ViewSwitchId[]>> = {
  view: [
    "edition",
    "offers",
    "pc",
    "pictures",
    "over",
    "reach",
    "full",
    "asks",
    "hidden",
    "background",
    "cannot",
    "opens",
  ],
  playing: [
    "after",
    "spot",
    "worlds",
    "here",
    "payout",
    "reminder",
    "own",
    "notice",
    "java",
    "free",
    "bedrock",
    "stop",
    "restart",
    "watch",
    "place",
    "chat",
    "changes",
  ],
};

/** What the switches make of BerryBot: a Bedrock bot in a version that has neither the view nor playing for it. */
export const isBedrockOut = ({ edition, offers }: ViewSwitches): boolean =>
  edition === "bedrock" && offers === "not";

/** What one part of the hash's text sets; null if it isn't understood. */
function read(part: string): Partial<ViewSwitches> | null {
  const [key = "", value = ""] = part.split(":");
  const id = IDS.find((one) => one === key);
  const values: readonly string[] = id === undefined ? [] : VIEW_SWITCHES[id];
  return values.includes(value) ? { [key]: value } : null;
}

const parts = (text: string): readonly string[] => (text === "" ? [] : text.split(","));

/** What of `text` isn't understood. */
export const unreadView = (text: string): readonly string[] =>
  parts(text).filter((part) => read(part) === null);

/** The switches `text` sets, over the start. */
export const parseView = (text: string | null): ViewSwitches =>
  Object.assign({ ...VIEW_START }, ...parts(text ?? "").map(read));

/** What differs from the start, for the hash and for the settings' text. */
export const formatView = (view: ViewSwitches): string =>
  IDS.filter((id) => view[id] !== VIEW_START[id])
    .map((id) => `${id}:${view[id]}`)
    .join(",");

/** The switches inside the app window. */
export const ViewSwitchesContext = createContext<ViewSwitches>(VIEW_START);
export const useViewSwitches = (): ViewSwitches => useContext(ViewSwitchesContext);

/** Where the app says that somebody plays: on the bot's page, or on a screen in its place. */
export type PlayingWay = "page" | "screen";
export const PlayingContext = createContext<PlayingWay>("page");
export const usePlayingWay = (): PlayingWay => useContext(PlayingContext);
