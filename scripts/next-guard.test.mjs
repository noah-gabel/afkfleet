// Tests for next-guard.mjs (ADR-0083). Run with `just scripts-test`. Each kind of leak is planted in
// the real build of the page the installer embeds, by a plugin, never in a file.
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import path from "node:path";
import { describe, it } from "node:test";

import { isNext, NEXT_FOLDERS, NEXT_MARK, nextInFiles, nextModules } from "./next-guard.mjs";
import { buildPage, ROOT } from "./notices.mjs";

/** A plugin that gives Vite `change(text)` in place of the file `name`, from the repository's root. */
function plant(name, change) {
  const file = path.join(ROOT, name).replaceAll("\\", "/");
  return {
    name: "planted",
    enforce: "pre",
    load(id) {
      if (id.replaceAll("\\", "/").replace(/\?.*$/, "") !== file) {
        return null;
      }
      const text = readFileSync(file, "utf8");
      const changed = change(text);
      assert.notEqual(changed, text, `nothing was planted in ${name}`);
      return changed;
    },
  };
}

/** What `buildPage` says with `plugin` in the build; fails when it says nothing. */
async function refusal(plugin) {
  let said;
  await assert.rejects(buildPage(ROOT, { logLevel: "silent", plugins: [plugin] }), (error) => {
    said = error.message;
    return true;
  });
  return said;
}

const MAIN = "apps/desktop/src/main.tsx";
const STYLES = "packages/ui/src/styles.css";

describe("the page that ships", () => {
  it("is refused with the new interface in it, by its modules and its files", async () => {
    const said = await refusal(
      plant(
        MAIN,
        (text) =>
          `${text}\nimport { App as Next } from "@afkfleet/ui/next";\nwindow.next = Next;\n`,
      ),
    );

    assert.match(said, /^the page that ships holds the new interface/);
    assert.match(said, /built from packages\/ui\/src\/next\/frame\/rootRoute\.tsx/);
    assert.match(said, /its file assets\/index-[\w-]+\.js holds "afkfleet-next-interface"/);
  });

  it("is refused for an import the bundler threw away, which no file shows", async () => {
    const said = await refusal(
      plant(
        MAIN,
        (text) =>
          `${text}\nimport { Start } from "../../../packages/ui/src/next/places/start/Start";\n`,
      ),
    );

    assert.match(said, /built from packages\/ui\/src\/next\/places\/start\/Start\.tsx/);
    assert.doesNotMatch(said, /its file/);
  });

  it("is refused once today's styles read the new interface's folder, with no import at all", async () => {
    const said = await refusal(plant(STYLES, (text) => text.replace('@source not "./next";', "")));

    assert.match(said, /its file assets\/index-[\w-]+\.css holds "afkfleet-next-interface"/);
    assert.doesNotMatch(said, /built from/);
  });

  it("is refused once today's styles import the new interface's", async () => {
    const said = await refusal(
      plant(STYLES, (text) =>
        text.replace('@import "sonner', '@import "./next/styles.css";\n@import "sonner'),
      ),
    );

    assert.match(said, /its file assets\/index-[\w-]+\.css holds "afkfleet-next-interface"/);
  });
});

describe("the new interface's files", () => {
  it("are those of its folders, which all exist and hold some", () => {
    for (const folder of NEXT_FOLDERS) {
      assert.ok(readdirSync(path.join(ROOT, folder)).length > 0, folder);
      assert.equal(isNext(`${folder}/x.ts`), true);
    }
    assert.equal(isNext("packages/ui/src/nextdoor.ts"), false);
    assert.equal(isNext("packages/ui/src/app/runtime.ts"), false);
  });

  it("are found among modules however a bundler spells them", () => {
    const root = path.resolve("/repo");
    const inNext = path.join(root, "packages", "ui", "src", "next", "App.tsx");
    assert.deepEqual(
      nextModules(root, [
        inNext,
        `${inNext}?v=1`,
        `\0${inNext}`,
        inNext.replaceAll("\\", "/"),
        path.join(root, "packages", "ui", "src", "App.tsx"),
        "\0vite/preload-helper.js",
      ]),
      ["packages/ui/src/next/App.tsx"],
    );
  });

  it("carry the mark in the code and in the styles, each once", () => {
    for (const file of ["frame/rootRoute.tsx", "styles.css"]) {
      const text = readFileSync(path.join(ROOT, "packages/ui/src/next", file), "utf8");
      assert.equal(text.split(`--${NEXT_MARK}:`).length, 2, file);
    }
    assert.deepEqual(
      nextInFiles([
        { path: "a.js", text: `"${NEXT_MARK}"` },
        { path: "b.js", text: "" },
      ]),
      ["a.js"],
    );
  });
});
