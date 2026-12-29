// For the rig's case "adapter" alone (run.mjs): the user's own run from its first line to its last, with the same
// address, the same kind and no argument. Only the report's folder is another one: under the rig's own, and never
// target/s7-claims/. The command line has no word for a folder. The listener refuses the rig's login as in every
// real run, so the one that comes here names another key.
import { join, resolve, sep } from "node:path";
import { main } from "../run.mjs";

const folder = resolve(process.argv[2] ?? "");
if (
  !folder.startsWith(
    join(resolve(import.meta.dirname, "../../../.."), "target", "s7-claims-tests") + sep,
  )
)
  throw new Error("that isn't a folder of the rig's");
await main([], process.env, { folder });
