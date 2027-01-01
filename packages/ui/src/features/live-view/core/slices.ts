// Runs a core a slice at a time, so that whatever else its thread does gets its turn: a message
// that comes while much is to do is heard between two slices.
import { Core, type Surroundings } from "./core";
import type { ToCore } from "./protocol";

/** Calls back once the thread has done what else waits. */
export type Later = (run: () => void) => void;

/** What takes the messages for a core that works in slices of `slice` ms. */
export function inSlices(to: Surroundings, slice: number, later: Later): (to: ToCore) => void {
  let core: Core | undefined;
  let planned = false;
  const run = () => {
    planned = false;
    if (core?.work(to.now() + slice) === true) {
      plan();
    }
  };
  const plan = () => {
    if (!planned) {
      planned = true;
      later(run);
    }
  };
  return (message) => {
    if (message.kind === "open") {
      core = new Core(to, message);
    } else {
      core?.handle(message);
    }
    plan();
  };
}
