// The servers this fleet's people can choose from, as an admin keeps them (today's "Servers" in Admin).
import type { Entry, Now } from "./now";

/** The ones an admin added. */
export const entriesOf = ({ servers, gone }: Now): readonly Entry[] =>
  servers.filter(({ name }) => !gone.includes(name));

/** What the server of a shipped preset says when somebody else joined with the account: only a release changes it. */
export const SHIPPED_KICKS: Readonly<Record<string, readonly string[]>> = {
  HugoSMP: ["Du bist bereits auf dem Netzwerk online!", "You are already connected to this proxy!"],
};
/** Minecraft's own words for it: known for every server. */
export const KNOWN_KICK = "You logged in from another location";
export const MOST_KICKS = 16;
export const MOST_SERVERS = 100;

/** Every message by which a bot on `server` knows that somebody joined with its account. */
export const kicksOf = (server: string, { kicks }: Now): readonly string[] => [
  ...new Set([KNOWN_KICK, ...(SHIPPED_KICKS[server] ?? []), ...(kicks[server] ?? [])]),
];

const ADDRESS = /^[a-z0-9](?:[a-z0-9.-]{0,251}[a-z0-9])?(?::\d{1,5})?$/i;
/** What's wrong with an address somebody typed; null if nothing is. */
export const wrongEntry = (address: string): string | null =>
  ADDRESS.test(address) && address.includes(".")
    ? null
    : "Like play.example.com, with :25570 behind it if it has a port of its own.";
