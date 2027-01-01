// Tests for dev-app.mjs (ADR-0083). Run with `just scripts-test`. They start nothing: only a person
// runs `just dev-app`.
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import path from "node:path";
import { describe, it } from "node:test";
import { fileURLToPath } from "node:url";

import { command, devApp, NEXT_CONFIG } from "./dev-app.mjs";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const read = (file) => readFileSync(path.join(ROOT, file), "utf8");
const json = (file) => JSON.parse(read(file));

/** What `devApp` runs and says for `words`, and how it exits. */
async function started(words, status = 0) {
  const ran = [];
  const said = [];
  const exit = await devApp(words, {
    root: ROOT,
    run: async (line) => {
      ran.push(line);
      return status;
    },
    error: (message) => said.push(message),
  });
  return { exit, ran, said };
}

describe("just dev-app", () => {
  it("starts today's app with exactly the line it always ran", async () => {
    assert.deepEqual(await started(["today"]), {
      exit: 0,
      ran: ["pnpm --filter @afkfleet/desktop tauri dev"],
      said: [],
    });
  });

  it("starts the new interface with one more configuration, by its absolute path", async () => {
    const { exit, ran, said } = await started(["next"]);

    assert.equal(exit, 0);
    assert.deepEqual(said, []);
    assert.equal(ran.length, 1);
    const config = /^pnpm --filter @afkfleet\/desktop tauri dev --config "([^"]+)"$/.exec(ran[0]);
    assert.ok(config !== null, ran[0]);
    assert.equal(path.isAbsolute(config[1]), true);
    assert.equal(path.relative(ROOT, config[1]).replaceAll("\\", "/"), NEXT_CONFIG);
    assert.equal(existsSync(config[1]), true);
  });

  it("exits as the app does", async () => {
    assert.equal((await started(["next"], 3)).exit, 3);
  });

  for (const words of [["new"], ["Next"], [""], [], ["next", "today"], ["next; calc"]]) {
    it(`starts nothing for ${JSON.stringify(words)}, and says how it's used`, async () => {
      assert.deepEqual(await started(words), {
        exit: 2,
        ran: [],
        said: ["usage: just dev-app [next]"],
      });
      assert.equal(command(ROOT, words), null);
    });
  }

  it("is one line in the justfile, which starts today's app without a word", () => {
    assert.match(
      read("justfile"),
      /\ndev-app interface="today":\n {4}node scripts\/dev-app\.mjs "\{\{ interface \}\}"\n\n/,
    );
  });
});

describe("the new interface's configuration", () => {
  const app = json("apps/desktop/src-tauri/tauri.conf.json");
  const next = json(NEXT_CONFIG);

  it("changes the page's dev command and nothing else: CSP, rights, identifier and window stay", () => {
    assert.deepEqual(next, { build: { beforeDevCommand: "pnpm dev:next" } });
    assert.equal(app.build.beforeDevCommand, "pnpm dev");
  });

  it("starts the new page where the app looks for it, and nothing that ships names it", () => {
    const { scripts } = json("apps/desktop/package.json");
    assert.equal(scripts["dev:next"], "vite --config vite.next.config.ts");
    assert.equal(scripts.dev, "vite");
    assert.equal(scripts.build, "vite build");
    const config = read("apps/desktop/vite.next.config.ts");
    assert.match(config, /^ {2}root: "next",$/m);
    assert.match(config, new RegExp(`^ {4}port: ${new URL(app.build.devUrl).port},$`, "m"));
    assert.match(config, /^ {4}strictPort: true,$/m);
    for (const shipped of [
      "apps/desktop/vite.config.ts",
      "apps/desktop/index.html",
      "apps/desktop/src/main.tsx",
      "packages/ui/vite.config.ts",
      "packages/ui/src/main.tsx",
      "scripts/app-installer.mjs",
    ]) {
      assert.doesNotMatch(read(shipped), /next/i, shipped);
    }
  });
});
