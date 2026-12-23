// Builds the page with the repository's own vite: node scripts/build.mjs [entry.html]
import { createRequire } from "node:module";
import { pathToFileURL } from "node:url";

const desktop = createRequire(new URL("../../../apps/desktop/package.json", import.meta.url));
if (process.argv[2] !== undefined) {
  process.env.S3_ENTRY = new URL(`../page/${process.argv[2]}`, import.meta.url).pathname.replace(
    /^\/(?=[A-Z]:)/,
    "",
  );
}
const { build } = await import(pathToFileURL(desktop.resolve("vite")).href);
await build({
  configFile: new URL("../page/vite.config.mjs", import.meta.url).pathname.replace(
    /^\/(?=[A-Z]:)/,
    "",
  ),
  logLevel: "info",
});
