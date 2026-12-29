// D7: what the tuning panel sets for the live view and for playing, in the URL's hash
// (`view=pc:slowly,over:hud`), and only what differs from the start. The three options read the same
// switches; each says which are its own.
import { createContext, useContext } from "react";
import type { ViewOption } from "./choices";

/** The switches; the first value of each is the start. */
export const VIEW_SWITCHES = {
  edition: ["java", "bedrock"],
  /** What this PC can draw. */
  pc: ["well", "slowly", "not"],
  /** The person's own Minecraft's textures, which only the user's own file has, or flat colours. */
  pictures: ["textures", "flat"],
  /** Option A: hearts, hotbar and chat over the picture, as the game has them (D4-2). */
  over: ["nothing", "hud"],
  /** How many chunks each way from the bot. */
  reach: ["2", "1", "3"],
  /** A bot that was given back away from its spot. */
  after: ["waits", "walks"],
  /** All of the machine's views are in use. */
  full: ["again", "line"],
  /** Whether others with Manage can watch while somebody plays. */
  watch: ["no", "yes"],
} as const;
export type ViewSwitchId = keyof typeof VIEW_SWITCHES;
export type ViewSwitches = { [K in ViewSwitchId]: (typeof VIEW_SWITCHES)[K][number] };

const IDS = Object.keys(VIEW_SWITCHES) as ViewSwitchId[];

export const VIEW_START: ViewSwitches = {
  edition: "java",
  pc: "well",
  pictures: "textures",
  over: "nothing",
  reach: "2",
  after: "waits",
  full: "again",
  watch: "no",
};

/** Which options a switch is about; the others are about all three. */
export const ONLY_IN: { readonly [K in ViewSwitchId]?: readonly ViewOption[] } = { over: ["a"] };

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
