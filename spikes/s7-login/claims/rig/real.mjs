// For the rig's case "adapter" alone (run.mjs): the user's own run from its first line to its last, with the same
// address, the same kind and no argument. Only the report's folder is another one: under the rig's own, and never
// target/s7-claims/. The command line has no word for a folder. The listener refuses the rig's login as in every
// real run, so the one that comes here names another key.
import { join, resolve, sep } from "node:path";
import { main } from "../run.mjs";

const OURS = join(resolve(import.meta.dirname, "../../../.."), "target", "s7-claims-tests");

/** The folder as a whole path, if it's one inside the rig's own. */
export function inside(folder) {
  const whole = resolve(folder ?? "");
  if (!whole.startsWith(OURS + sep)) throw new Error("that isn't a folder of the rig's");
  return whole;
}

if (import.meta.main) await main([], process.env, inside(process.argv[2]));
