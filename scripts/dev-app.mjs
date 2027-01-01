// Starts the desktop app for development, with one of its two interfaces (ADR-0083).
//
//   node scripts/dev-app.mjs today     (just dev-app)
//   node scripts/dev-app.mjs next      (just dev-app next)
//
// `today` runs exactly what `just dev-app` always ran. `next` adds apps/desktop/next/
// tauri.next.conf.json, which changes one thing: the command that starts the page's dev server. So
// the window, its rights, the CSP and the identifier are the app's own, and it's the same installed
// app's data. That file isn't in src-tauri, where `just tauri-check` allows none beside the app's own.
//
// Exits as the app's start does, or with 2 on any other word. Only a person runs it.
// Tests: scripts/dev-app.test.mjs, which never starts anything.
import { spawn } from "node:child_process";
import path from "node:path";
import process from "node:process";
import { fileURLToPath, pathToFileURL } from "node:url";

/** The configuration that the new interface adds, from the repository's root. */
export const NEXT_CONFIG = "apps/desktop/next/tauri.next.conf.json";

const TODAY = "pnpm --filter @afkfleet/desktop tauri dev";

const USAGE = "usage: just dev-app [next]";

/** The line that starts the app of the repository at `root` with `words`' interface, or null. */
export function command(root, words) {
  if (words.length !== 1) {
    return null;
  }
  switch (words[0]) {
    case "today":
      return TODAY;
    case "next":
      // Absolute, as the CLI may change folders.
      return `${TODAY} --config "${path.join(root, NEXT_CONFIG)}"`;
    default:
      return null;
  }
}

/** Starts it for `words` through `host`'s `run`, and answers the exit status. */
export async function devApp(words, { root, run, error }) {
  const line = command(root, words);
  if (line === null) {
    error(USAGE);
    return 2;
  }
  return run(line);
}

/** Runs `line` in the shell, as just runs a recipe's, until it ends; Ctrl+C reaches it itself. */
function inShell(line, root) {
  return new Promise((resolve, reject) => {
    const child = spawn(line, { cwd: root, shell: true, stdio: "inherit" });
    // The terminal sends Ctrl+C to the app too: this waits for the app's own end.
    process.on("SIGINT", () => {});
    child.on("error", reject);
    child.on("close", (status) => resolve(status ?? 1));
  });
}

if (process.argv[1] !== undefined && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
  process.exitCode = await devApp(process.argv.slice(2), {
    root,
    run: (line) => inShell(line, root),
    error: (message) => console.error(message),
  });
}
