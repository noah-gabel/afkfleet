// The servers this fleet's people can choose from, as an admin keeps them (today's "Servers" in Admin).
import { SERVERS } from "../shared/world/jobs";
import type { Server } from "../shared/world/types";
import type { Entry, Now } from "./now";

/** The ones an admin added. */
export const entriesOf = ({ servers, changed, gone }: Now): readonly Entry[] =>
  servers.map((one) => changed[one.name] ?? one).filter(({ name }) => !gone.includes(name));

/** `server` as an admin calls it now. */
export const asCalled = (server: Server, { changed }: Now): Server => {
  const is = changed[server.name];
  return is === undefined ? server : { ...server, name: is.name, address: is.address };
};

/** What the server of a shipped preset says when somebody else joined with the account: only a release changes it. */
export const SHIPPED_KICKS: Readonly<Record<string, readonly string[]>> = {
  HugoSMP: ["Du bist bereits auf dem Netzwerk online!", "You are already connected to this proxy!"],
};
/** Minecraft's own words for it: known for every server. */
export const KNOWN_KICK = "You logged in from another location";
export const MOST_KICKS = 16;
export const KNOWN_SERVERS = SERVERS;

const ADDRESS = /^[a-z0-9](?:[a-z0-9.-]{0,251}[a-z0-9])?(?::\d{1,5})?$/i;
/** What's wrong with an address somebody typed; null if nothing is. */
export const wrongEntry = (address: string): string | null =>
  ADDRESS.test(address) && address.includes(".")
    ? null
    : "Like play.example.com, with :25570 behind it if it has a port of its own.";
