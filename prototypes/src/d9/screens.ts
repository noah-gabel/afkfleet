// The screens under Servers, each as the short name the shell keeps for the way back: a preset that ships,
// one that somebody made, and the form one is made or changed in.
import { DETAIL_KEYS, type DetailKey } from "../shared/world/presets";
import type { ServerId } from "../shared/world/types";

export type Screen =
  | { at: "list" }
  /** `focus`: the value the person came for. */
  | { at: "shipped"; server: ServerId; focus: DetailKey | null }
  | { at: "own"; id: string; focus: DetailKey | null }
  | { at: "new"; server: ServerId | null }
  | { at: "copy"; server: ServerId }
  | { at: "edit"; id: string; focus: DetailKey | null }
  /** "How a player's line looks" on a server (D5-7). */
  | { at: "lines"; server: ServerId };

const SERVER_IDS: readonly ServerId[] = ["hugo", "example", "creative"];

const named = (...parts: readonly (string | undefined)[]) =>
  parts.filter((one) => one !== undefined).join(" ");

export const shippedScreen = (server: ServerId, focus?: DetailKey): string =>
  named("shipped", server, focus);
export const ownScreen = (id: string, focus?: DetailKey): string => named("own", id, focus);
/** The list itself has no name of its own. */
export const LIST = "";
export const newScreen = (server?: ServerId): string => named("new", server);
export const linesScreen = (server: ServerId): string => named("lines", server);
export const copyScreen = (server: ServerId): string => named("copy", server);
export const editScreen = (id: string, focus?: DetailKey): string => named("edit", id, focus);

/** The screen named `name`; the list for none, and for a name nobody gave. */
export function readScreen(name: string | null): Screen {
  const [what = "", which = "", key] = (name ?? "").split(" ");
  const server = SERVER_IDS.find((one) => one === which);
  const focus = DETAIL_KEYS.find((one) => one === key) ?? null;
  switch (what) {
    case "shipped":
      return server === undefined ? { at: "list" } : { at: "shipped", server, focus };
    case "copy":
      return server === undefined ? { at: "list" } : { at: "copy", server };
    case "lines":
      return server === undefined ? { at: "list" } : { at: "lines", server };
    case "new":
      return { at: "new", server: server ?? null };
    case "own":
      return { at: "own", id: which, focus };
    case "edit":
      return { at: "edit", id: which, focus };
    default:
      return { at: "list" };
  }
}
