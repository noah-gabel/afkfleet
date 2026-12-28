// Option A's screen under Servers, by the name the shell keeps for the way back.
import type { ServerId } from "../../shared/world/types";

const NAMED = "chat";
const SERVERS: readonly ServerId[] = ["hugo", "example", "creative"];

export const rulesScreen = (server: ServerId): string => `${NAMED} ${server}`;

/** The server whose chat rules the screen `name` shows; null if it's another one. */
export function rulesOf(name: string | null): ServerId | null {
  const [what, server] = (name ?? "").split(" ");
  return what === NAMED ? (SERVERS.find((one) => one === server) ?? null) : null;
}
