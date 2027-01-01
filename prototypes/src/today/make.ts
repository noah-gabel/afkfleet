// What the bar's "Make it happen" can do of all that today's app knew already: to the fleet and this app, and to a bot.
import { isLost } from "../shared/world/facts";
import type { Bot, Hitch, World } from "../shared/world/types";
import type { Action } from "../shared/world/world";
import { HITCH_IDS, HITCHES } from "./hitch";
import { type Now, readNow, setNow } from "./now";

export type MadeToFleet =
  | "lost"
  | "back"
  | "busy"
  | "certificate"
  | "paused"
  | "crowded"
  | "old-server"
  | "update"
  | "update-fails"
  | "silent"
  | "ended"
  | "tries"
  | "codes"
  | "wrong-codes"
  | "few-codes"
  | "broken"
  | "offline"
  | "no-offline";

export const TO_FLEET: readonly { what: MadeToFleet; label: string }[] = [
  { what: "lost", label: "The connection to the fleet drops" },
  { what: "busy", label: "The fleet's server has a lot to do" },
  { what: "certificate", label: "The server shows another certificate" },
  { what: "paused", label: "Nothing new comes by itself" },
  { what: "crowded", label: "The app is open in too many places" },
  { what: "old-server", label: "The fleet's server is older than the app" },
  { what: "back", label: "All of that is over" },
  { what: "update", label: "There's a newer afkfleet" },
  { what: "update-fails", label: "Its download breaks off" },
  { what: "silent", label: "The app starts, and nobody answers" },
  { what: "ended", label: "Your sign-in here ends" },
  { what: "tries", label: "You tried to sign in too often" },
  { what: "codes", label: "Your six digits were wrong three times" },
  { what: "wrong-codes", label: "Somebody has your password" },
  { what: "few-codes", label: "You have 2 recovery codes left" },
  { what: "broken", label: "The app itself breaks" },
  { what: "offline", label: "The host allows bots without a Microsoft account" },
  { what: "no-offline", label: "The host doesn't allow them any more" },
];

export type MadeToAdmin =
  | "admin"
  | "owner"
  | "joins"
  | "no-machine"
  | "ends-soon"
  | "ended"
  | "decided"
  | "clash";
export const TO_ADMIN: readonly { what: MadeToAdmin; label: string }[] = [
  { what: "admin", label: "sam owns the fleet, and you're an Admin" },
  { what: "owner", label: "You own the fleet again" },
  { what: "decided", label: "Somebody else decides what waits for approval" },
  { what: "joins", label: "A new machine joins" },
  { what: "ends-soon", label: "machine-1's certificate doesn't renew itself" },
  { what: "ended", label: "machine-2's certificate ends" },
  { what: "no-machine", label: "The fleet has no machine yet" },
  { what: "clash", label: "Somebody else changes the server you look at" },
];
export function cannotMakeToAdmin(world: World, what: MadeToAdmin, now: Now): string | null {
  switch (what) {
    case "owner":
      return world.setup?.role === "Owner" ? "You do" : null;
    case "admin":
      return world.setup?.role === "Admin" || !world.people.some(({ name }) => name === "sam")
        ? "It is so"
        : null;
    case "decided":
      return world.approvals.length === 0 ? "Nothing waits" : null;
    case "joins":
      return now.joined.length > 0 ? "It did" : null;
    case "no-machine":
      return now.hasNoMachine ? "It is so" : null;
    case "ends-soon":
      return now.endsSoon === null ? null : "It is so";
    case "ended":
      return now.machines["machine-2"] === undefined ? null : "It's over for that one";
    case "clash":
      return now.clash ? "They do" : null;
  }
}
export function makeToAdmin(what: MadeToAdmin, clock: number, act: (action: Action) => void): void {
  const { machines, joined } = readNow();
  switch (what) {
    case "owner":
    case "admin":
      act({ type: "people", step: { do: "own", is: what === "owner", other: "sam" } });
      return;
    case "decided":
      setNow({ isDecided: true });
      return;
    case "joins":
      setNow({ joined: [...joined, { name: "machine-3", since: clock }], hasNoMachine: false });
      return;
    case "no-machine":
      setNow({ hasNoMachine: true, joined: [] });
      return;
    case "ends-soon":
      setNow({ endsSoon: "machine-1" });
      return;
    case "ended":
      setNow({ machines: { ...machines, "machine-2": "expired" } });
      return;
    case "clash":
      setNow({ clash: true });
  }
}

/** Why it can't be made to happen now; null if it can. */
export function cannotMakeToFleet(world: World, what: MadeToFleet, now: Now): string | null {
  const isGone = isLost(world) || now.link !== "ok";
  if (now.isBroken && what !== "broken") {
    return "Open the app again first";
  }
  switch (what) {
    case "back":
      return isGone ? null : "Nothing is wrong";
    case "silent":
      return null;
    case "ended":
    case "tries":
    case "codes":
      return world.setup === null ? "Only with a sign-in" : null;
    case "broken":
      return now.isBroken ? "It did" : null;
    case "offline":
    case "no-offline":
      return now.offline === (what === "offline") ? "It is so" : null;
    default:
      return world.ready ? null : "Only in the app";
  }
}

/** `me`: who uses the app. */
export function makeToFleet(what: MadeToFleet, me: string, act: (action: Action) => void): void {
  const lose = (is: boolean) =>
    act({ type: "make-fact", what: is ? "fleet-lost" : "fleet-back", bot: "" });
  const signOut = () => act({ type: "setup", step: { do: "sign-out" } });
  switch (what) {
    case "lost":
      setNow({ link: "ok" });
      lose(true);
      return;
    case "certificate":
      lose(true);
      setNow({ link: "certificate" });
      return;
    case "busy":
    case "paused":
    case "crowded":
    case "old-server":
      lose(false);
      setNow({ link: what });
      return;
    case "back":
      lose(false);
      setNow({ link: "ok" });
      return;
    case "update":
      setNow({ update: "there" });
      return;
    case "update-fails":
      setNow({ update: "failed", loaded: 0 });
      return;
    case "silent":
      setNow({ atDoor: "silent" });
      return;
    case "ended":
    case "tries":
      signOut();
      act({ type: "setup", step: { do: "door", change: { name: me } } });
      setNow({ atDoor: what });
      return;
    case "codes":
      signOut();
      act({ type: "setup", step: { do: "door", change: { step: "log-in-code", code: "" } } });
      setNow({ atDoor: "codes" });
      return;
    case "wrong-codes":
      setNow({ wrongCodes: true });
      return;
    case "few-codes":
      setNow({ fewCodes: true });
      return;
    case "offline":
    case "no-offline":
      setNow({ offline: what === "offline" });
      return;
    case "broken":
      setNow({ isBroken: true });
  }
}

const SAYS = {
  "say-fast": "fast",
  "say-signed": "signed",
  "say-gone": "gone",
  "say-slow": "slow",
} as const;
type Says = keyof typeof SAYS;
const isSays = (what: string): what is Says => Object.hasOwn(SAYS, what);
export type MadeToBot = Hitch | "fast" | "machine" | Says;

export const TO_BOT: readonly { what: MadeToBot; label: string }[] = [
  ...HITCH_IDS.map((what) => ({ what, label: HITCHES[what].label })),
  { what: "machine", label: "The next Start: its machine doesn't answer" },
  { what: "fast", label: "The next Start or Stop: pressed too often" },
  { what: "say-fast", label: "Your next line in the chat: too many at once" },
  { what: "say-signed", label: "Your next line: the server wants signed chat" },
  { what: "say-gone", label: "Your next line: it has just left" },
  { what: "say-slow", label: "Your next line: no answer whether it was sent" },
];

export function cannotMakeToBot(bot: Bot, what: MadeToBot): string | null {
  const only =
    what === "fast" || what === "machine" || isSays(what) ? undefined : HITCHES[what].only;
  return only !== undefined && only !== bot.edition
    ? `Only to a ${only === "java" ? "Java" : "Bedrock"} bot`
    : bot.hitch === what
      ? "It is so"
      : null;
}

export function makeToBot(bot: Bot, what: MadeToBot, clock: number, act: (a: Action) => void) {
  if (what === "fast" || what === "machine") {
    setNow({ nextPress: what });
    return;
  }
  if (isSays(what)) {
    setNow({ nextSay: SAYS[what] });
    return;
  }
  const { state, phrase } = HITCHES[what];
  act({
    type: "bot-is",
    bot: bot.name,
    change: { hitch: what, state, since: clock },
    ...(phrase === undefined ? {} : { phrase: phrase(bot), byItself: true }),
  });
}

/** Whether it's chosen for the next time. */
export const isNextForBot = (what: MadeToBot): boolean =>
  isSays(what) ? readNow().nextSay === SAYS[what] : readNow().nextPress === what;
