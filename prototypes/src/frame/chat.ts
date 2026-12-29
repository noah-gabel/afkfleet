// D5: what the tuning panel sets for the chat, in the URL's hash (`chat=busy:very,edition:bedrock`), and
// only what differs from the start. The four options read the same switches; each says which are its own.
import { createContext, useContext } from "react";
import type { ChatOption } from "./choices";

/** The switches; the first value of each is the start. */
export const CHAT_SWITCHES = {
  /** How much the server says. */
  busy: ["busy", "calm", "very"],
  edition: ["java", "bedrock"],
  /** What the app has of the chat: the pages it loaded, as today, or all of the last hour. */
  has: ["pages", "hour"],
  /** How many colours a class can have. */
  palette: ["6", "4", "8"],
  /** Whether a class may colour its whole line. */
  highlight: ["on", "off"],
  /** Whether the same announcement again folds into the one before, in options C and D. */
  announcements: ["fold", "open"],
  noise: ["fold", "open"],
  sales: ["fold", "open"],
  /** Whether a person's own choice is still there when the app is opened again. */
  keep: ["on", "off"],
  /** Option B: who can say what a line is. */
  who: ["admins", "everyone"],
} as const;
export type ChatSwitchId = keyof typeof CHAT_SWITCHES;
export type ChatSwitches = { [K in ChatSwitchId]: (typeof CHAT_SWITCHES)[K][number] };

const IDS = Object.keys(CHAT_SWITCHES) as ChatSwitchId[];

export const CHAT_START: ChatSwitches = {
  busy: "busy",
  edition: "java",
  has: "pages",
  palette: "6",
  highlight: "on",
  announcements: "fold",
  noise: "fold",
  sales: "fold",
  keep: "on",
  who: "admins",
};

/** Which options a switch is about; the others are about all four. */
export const ONLY_IN: { readonly [K in ChatSwitchId]?: readonly ChatOption[] } = {
  palette: ["a", "b", "d"],
  highlight: ["a", "b"],
  announcements: ["c", "d"],
  noise: ["c", "d"],
  sales: ["c"],
  keep: ["b", "c", "d"],
  who: ["b"],
};

/** What one part of the hash's text sets; null if it isn't understood. */
function read(part: string): Partial<ChatSwitches> | null {
  const [key = "", value = ""] = part.split(":");
  const id = IDS.find((one) => one === key);
  const values: readonly string[] = id === undefined ? [] : CHAT_SWITCHES[id];
  return values.includes(value) ? { [key]: value } : null;
}

const parts = (text: string): readonly string[] => (text === "" ? [] : text.split(","));

/** What of `text` isn't understood. */
export const unreadChat = (text: string): readonly string[] =>
  parts(text).filter((part) => read(part) === null);

/** The switches `text` sets, over the start. */
export const parseChat = (text: string | null): ChatSwitches =>
  Object.assign({ ...CHAT_START }, ...parts(text ?? "").map(read));

/** What differs from the start, for the hash and for the settings' text. */
export const formatChat = (chat: ChatSwitches): string =>
  IDS.filter((id) => chat[id] !== CHAT_START[id])
    .map((id) => `${id}:${chat[id]}`)
    .join(",");

/** The switches inside the app window. */
export const ChatSwitchesContext = createContext<ChatSwitches>(CHAT_START);
export const useChatSwitches = (): ChatSwitches => useContext(ChatSwitchesContext);
