// What the prototype's "Make it happen" does to D6: it fills in a page of the door, lets the wait for an
// admin or for Microsoft end, says what comes of the next game that's waited for, and what others do.
import { type Pasted, pastedText } from "./invitation";
import { type End, isAtLimit, isAwaited, type LinkEnd, pendingOf, type SetupAction } from "./setup";
import type { World } from "./types";

type Paste = Exclude<Pasted, "good">;

export type MadeSetup =
  | "fill"
  | `paste-${Paste}`
  | "other-certificate"
  | "unfinished"
  | "first-time"
  | "closed-on-codes"
  | "own-ca"
  | "no-instances"
  | "signed-in"
  | LinkEnd
  | "approved"
  | "refused"
  | "at-limit"
  | "raised"
  | End
  | "new-version"
  | "held"
  | "held-over"
  | "reopen"
  | "new-pc"
  | "half-way"
  | "last-page";

/** Who plays as somebody else's bot when the bar says so. */
const OTHER = "sam";

const PASTES: Readonly<Record<`paste-${Paste}`, Paste>> = {
  "paste-address": "address",
  "paste-own-ca": "own-ca",
  "paste-refused": "refused",
  "paste-silent": "silent",
  "paste-user": "user",
  "paste-path": "path",
  "paste-two-addresses": "two-addresses",
  "paste-two-codes": "two-codes",
};
const isPaste = (what: MadeSetup): what is `paste-${Paste}` => Object.hasOwn(PASTES, what);

/** Why `what` can't happen now; null if it can. */
export function cannotMakeSetup(world: World, what: MadeSetup): string | null {
  const { setup, ready } = world;
  if (setup === null) {
    return "Only in D6";
  }
  const { step } = setup.door;
  if (isPaste(what)) {
    return ready || step !== "connect" ? "Only on the door's first page" : null;
  }
  const bot = world.bots.find((one) => one.name === world.open);
  switch (what) {
    case "fill":
      return ready || step === "codes" ? "Only at the door, where something is typed" : null;
    case "other-certificate":
      return ready || step !== "connect" ? "Only on the door's first page" : null;
    case "unfinished":
      return ready || (step !== "connect" && step !== "sign-in" && step !== "log-in")
        ? "Only at the door, before you've signed in"
        : setup.signIn.is === "made"
          ? "It is unfinished"
          : null;
    case "first-time":
      return setup.role !== "Owner"
        ? "Only for the Owner, whose sign-in is made on the host"
        : ready
          ? "Only at the door"
          : setup.signIn.is === "made"
            ? "It is their first time"
            : null;
    case "closed-on-codes":
      return ready ? "Only at the door" : null;
    case "own-ca":
      return ready ? null : "Only in the app. At the door, paste its invitation";
    case "no-instances":
      return null;
    case "signed-in":
    case "declined":
    case "expired":
    case "taken":
    case "no-java":
      return setup.codeSince === null ? "Only while Microsoft's code is shown" : null;
    case "at-limit":
      return setup.role !== "Member"
        ? "Only a Member has a limit"
        : !ready
          ? "Only in the app"
          : setup.codeSince !== null
            ? "Not while Microsoft's code is shown"
            : isAtLimit(world)
              ? "You have as many as you may"
              : null;
    case "raised":
      return isAtLimit(world) ? null : "Only when you have as many accounts as you may";
    case "approved":
    case "refused":
      return pendingOf(world) === null ? "No account of yours waits for an admin" : null;
    case "works":
      return isAwaited(setup.game) || setup.end !== "works"
        ? null
        : "It does by itself, the next time you test it or play";
    case "version":
    case "versions":
    case "nothing":
    case "port":
      return ready ? null : "Only in the app";
    case "new-version":
      return !ready
        ? "Only in the app"
        : setup.version === "26.4.1"
          ? null
          : "They've moved already";
    case "held":
      return bot === undefined
        ? "Open a bot's page first"
        : !world.people.some(({ name }) => name === OTHER)
          ? "There's nobody else in this fleet yet"
          : bot.state !== "online"
            ? `${bot.name} has to be online, with nobody playing as it`
            : null;
    case "held-over":
      return bot?.playedBy === undefined ? "Only on the page of a bot somebody else has" : null;
    case "reopen":
      return null;
    case "new-pc":
      return ready ? null : "Only in the app";
    case "half-way":
      return setup.option !== "e"
        ? "Only in option E"
        : ready && setup.guide.at !== "on"
          ? "Only before the setup is over"
          : null;
    case "last-page":
      return setup.option !== "e"
        ? "Only in option E"
        : ready && setup.guide.at === "on" && setup.guide.page === "pictures"
          ? "It's open"
          : null;
  }
}

/** The step that makes `what` happen. */
export function makeSetup(world: World, what: MadeSetup): SetupAction {
  if (isPaste(what)) {
    return {
      do: "door",
      change: { text: pastedText(PASTES[what], world.clock), file: null },
      // Whoever has one that's used closed afkfleet in the middle, the last time.
      wasUsed: what === "paste-refused",
    };
  }
  switch (what) {
    case "fill":
      return { do: "door", change: filledIn(world) };
    case "other-certificate":
      return { do: "door", change: { file: "other" } };
    case "signed-in":
    case "approved":
    case "refused":
    case "at-limit":
    case "raised":
    case "own-ca":
    case "no-instances":
    case "new-version":
    case "unfinished":
    case "first-time":
    case "closed-on-codes":
    case "new-pc":
    case "reopen":
      return { do: what };
    case "declined":
    case "expired":
    case "taken":
    case "no-java":
      return { do: "link-end", is: what };
    case "half-way":
      return { do: "skip-guide", to: "app" };
    case "last-page":
      return { do: "skip-guide", to: "last-page" };
    case "held":
      return { do: "held", bot: world.open ?? "", by: OTHER };
    case "held-over":
      return { do: "held", bot: world.open ?? "", by: null };
    default:
      return { do: "end", is: what };
  }
}

const PASSWORD = "four words in a row";

/** What a person would have typed on the page that's open. */
function filledIn({ setup, clock }: World) {
  switch (setup?.door.step) {
    case "connect": {
      // The Owner has no invitation, and whoever says they have a sign-in types the address alone.
      const isAddress =
        setup.role === "Owner" || setup.door.way === "sign-in" || setup.signIn.is === "finished";
      return {
        text: pastedText(isAddress ? "address" : "good", clock),
        way: isAddress ? ("sign-in" as const) : ("invitation" as const),
      };
    }
    case "sign-in":
      return { name: "robin", password: PASSWORD, again: PASSWORD };
    case "log-in":
      return { name: setup.signIn.name ?? "robin", password: PASSWORD };
    default:
      return { code: "246810" };
  }
}
