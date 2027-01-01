// A bot's page (D4): which of the sidebar's values it shows, the rooms it has, and whether the place where the
// bot stands is in sight.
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

/** The ones the page shows (D4-3), and the one a card of the overview has room for (D4-4). */
export const ON_THE_PAGE: readonly ValueId[] = ["balance", "stars", "ping", "played"];
export const ON_A_CARD: readonly ValueId[] = ["balance"];

/** The rooms of the page, which a link can open. */
export const ROOM_IDS = ["job", "inventory", "chat", "view"] as const;
export type RoomId = (typeof ROOM_IDS)[number];

/** The room that's open, which the link names. */
export const RoomContext = createContext<{
  room: RoomId | null;
  setRoom: (room: RoomId) => void;
}>({ room: null, setRoom: () => {} });

/** The open room, the job's at first. It stays open from one bot to the next. */
export function useRoom(): [RoomId, (room: RoomId) => void] {
  const { room, setRoom } = useContext(RoomContext);
  return [room ?? "job", setRoom];
}

/**
 * Whether where the bot stands is in sight on its page, which one press decides for all of it: the line of its
 * own, and the spot on its job's card. Null outside a bot's page, where nothing hides it.
 */
export const PlaceContext = createContext<{
  isShown: boolean;
  setShown: (shown: boolean) => void;
} | null>(null);

/** Whether the coordinates may be in sight here. */
export const usePlaceShown = (): boolean => useContext(PlaceContext)?.isShown ?? true;
