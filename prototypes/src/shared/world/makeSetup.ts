// What the prototype's "Make it happen" does to D6: it fills in a page of the door, lets the wait for an
// admin or for Microsoft end, and says what comes of the next game that's waited for.
import { botThatWants, type End, isAwaited, pastedText, type SetupAction } from "./setup";
import type { World } from "./types";

export type MadeSetup =
  | "fill"
  | "paste-address"
  | "paste-refused"
  | "paste-silent"
  | "signed-in"
  | "approved"
  | End
  | "reopen";

/** Why `what` can't happen now; null if it can. */
export function cannotMakeSetup(world: World, what: MadeSetup): string | null {
  const { setup, ready } = world;
  if (setup === null) {
    return "Only in D6";
  }
  const { step } = setup.door;
  switch (what) {
    case "fill":
      return ready || step === "codes" ? "Only at the door, before its last page" : null;
    case "paste-address":
    case "paste-refused":
    case "paste-silent":
      return ready || step !== "connect" ? "Only on the door's first page" : null;
    case "signed-in":
      return setup.codeSince === null ? "Only while Microsoft's code is shown" : null;
    case "approved":
      return botThatWants(world, "approval") === null ? "No bot of yours waits for an admin" : null;
    case "works":
      return isAwaited(setup.game) || setup.end !== "works"
        ? null
        : "It does by itself, the next time you test it or play";
    case "version":
    case "nothing":
    case "port":
      return ready ? null : "Only in the app";
    case "reopen":
      return ready ? null : "Only in the app";
  }
}

/** The step that makes `what` happen. */
export function makeSetup(world: World, what: MadeSetup): SetupAction {
  switch (what) {
    case "fill":
      return { do: "door", change: filledIn(world) };
    case "paste-address":
      return { do: "door", change: { text: pastedText("address") } };
    case "paste-refused":
      return { do: "door", change: { text: pastedText("refused") } };
    case "paste-silent":
      return { do: "door", change: { text: pastedText("silent") } };
    case "signed-in":
    case "approved":
    case "reopen":
      return { do: what };
    default:
      return { do: "end", is: what };
  }
}

/** What a person would have typed on the page that's open. */
function filledIn({ setup }: World) {
  switch (setup?.door.step) {
    case "connect":
      return { text: pastedText("good") };
    case "sign-in":
      return { name: "robin", password: "four words in a row" };
    default:
      return { code: "246810", step: "codes" as const };
  }
}
