// What today's app knows and the topics before D10 didn't draw: how the fleet's server and this PC are doing, and
// what an admin set on servers and machines. The prototype keeps it here, for its three people together; the bar's
// "Make it happen" and the screens change it.
import { useSyncExternalStore } from "react";

/** What stands over every screen; the connection that's gone comes from the world's facts. */
export type Link = "ok" | "busy" | "certificate" | "paused" | "crowded" | "old-server";
export type Update = "none" | "there" | "later" | "loading" | "failed";
/** What becomes of the next press of Start, and of the next line somebody has a bot say. */
export type NextPress = "fast" | "machine" | null;
export type NextSay = "fast" | "signed" | "gone" | "slow" | null;
/** What the door, or the app before it, says first. */
export type AtDoor = "tries" | "ended" | "codes" | "silent" | null;

export interface PastInvite {
  role: "Admin" | "Member";
  by: string;
  /** What became of it, and when. */
  how: string;
}

export interface Entry {
  name: string;
  address: string;
}
export interface Now {
  link: Link;
  /** The app that runs here. */
  version: string;
  update: Update;
  /** How much of the newer one is here, in percent. */
  loaded: number;
  /** It's the first start after an update. */
  justUpdated: boolean;
  /** The app itself broke. */
  isBroken: boolean;
  /** Somebody typed wrong 2FA codes for the person's sign-in. */
  wrongCodes: boolean;
  fewCodes: boolean;
  nextPress: NextPress;
  nextSay: NextSay;
  atDoor: AtDoor;
  /** The fleet's host allows bots without a Microsoft account. */
  offline: boolean;
  /** Machines that were switched off for good, or whose certificate ran out. */
  machines: Readonly<Record<string, "off" | "released" | "expired">>;
  /** The ones that joined since, and the one whose certificate doesn't renew itself. */
  joined: readonly { name: string; since: number }[];
  hasNoMachine: boolean;
  endsSoon: string | null;
  /** Invites that were taken back here. */
  takenBack: readonly PastInvite[];
  /** Who was approved or declined by somebody else a moment ago. */
  isDecided: boolean;
  /** What the audit log is to show when it opens. */
  auditOf: { who?: string; bot?: string } | null;
  /** Servers an admin added, by their address, and those that were removed again. */
  servers: readonly Entry[];
  gone: readonly string[];
  /** What a server says when somebody else joined with the account, by the server's name. */
  kicks: Readonly<Record<string, readonly string[]>>;
  /** Somebody else changed what's open here. */
  clash: boolean;
}

const START: Now = {
  link: "ok",
  version: "0.4.1",
  update: "none",
  loaded: 0,
  justUpdated: false,
  isBroken: false,
  wrongCodes: false,
  fewCodes: false,
  nextPress: null,
  nextSay: null,
  atDoor: null,
  offline: false,
  machines: {},
  joined: [],
  hasNoMachine: false,
  endsSoon: null,
  takenBack: [],
  isDecided: false,
  auditOf: null,
  servers: [{ name: "skyblock.example.com", address: "skyblock.example.com" }],
  gone: [],
  kicks: { "Example Survival": ["This account is already playing"] },
  clash: false,
};
let now = START;
const listeners = new Set<() => void>();
export function setNow(change: Partial<Now>): void {
  now = { ...now, ...change };
  for (const tell of listeners) {
    tell();
  }
}
export const resetNow = (): void => setNow(START);
const subscribe = (tell: () => void) => {
  listeners.add(tell);
  return () => listeners.delete(tell);
};
export const readNow = (): Now => now;
export const useNow = (): Now => useSyncExternalStore(subscribe, readNow);

/** How long somebody waits after pressing too often, in seconds. */
export const NEXT_TRY = 12;
export const NEXT_VERSION = "0.5.0";
