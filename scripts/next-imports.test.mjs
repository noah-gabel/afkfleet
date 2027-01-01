// Tests for next-imports.mjs (ADR-0083). Run with `just scripts-test`.
import assert from "node:assert/strict";
import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { describe, it } from "node:test";
import { fileURLToPath } from "node:url";

import { isTodays, problems, SHARED, sources, specifiers } from "./next-imports.mjs";

const ROOT = fileURLToPath(new URL("..", import.meta.url));

/** A small repository: today's interface, the layer both share, and the new one. */
const FILES = {
  "packages/ui/package.json": JSON.stringify({
    exports: {
      ".": "./src/index.ts",
      "./api": "./src/api/index.ts",
      "./generated/*": "./src/generated/*.ts",
      "./next": "./src/next/index.ts",
      "./next/styles.css": "./src/next/styles.css",
      "./styles.css": "./src/styles.css",
    },
    imports: { "#components/*": "./src/components/*.tsx" },
  }),
  "packages/ui/src/index.ts": 'export { App } from "./App";',
  "packages/ui/src/App.tsx": 'import "./app/theme";',
  "packages/ui/src/app/theme.ts": 'import { z } from "zod";',
  "packages/ui/src/api/index.ts": "export const api = 1;",
  "packages/ui/src/generated/Bot.ts": "export type Bot = string;",
  "packages/ui/src/styles.css": '@import "tailwindcss";',
  "packages/ui/src/components/ui/button.tsx": "export const Button = 1;",
  "packages/ui/src/features/bots/recall.ts": "export const recall = 1;",
  "packages/ui/src/features/bots/Card.tsx":
    'import type { Bot } from "@afkfleet/ui/generated/Bot";\nimport { Button } from "#components/ui/button";',
  "packages/ui/src/next/index.ts": 'export { App } from "./App";',
  "packages/ui/src/next/App.tsx": 'import "../app/theme";\nimport "../features/bots/recall";',
  "packages/ui/src/next/styles.css": '@import "tailwindcss";',
  "apps/desktop/src/main.tsx": 'import { App } from "@afkfleet/ui";\nimport "./client";',
  "apps/desktop/src/client.ts": 'import { api } from "@afkfleet/ui/api";',
  "apps/desktop/next/main.tsx":
    'import { App } from "@afkfleet/ui/next";\nimport "@afkfleet/ui/next/styles.css";\nimport "../src/client";',
  "apps/desktop/e2e/app/main.tsx": 'import { App } from "@afkfleet/ui";',
};

/** The problems of that repository with `changes` in it. */
function found(changes = {}) {
  const root = mkdtempSync(path.join(tmpdir(), "afkfleet-next-"));
  try {
    for (const [file, text] of Object.entries({ ...FILES, ...changes })) {
      mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
      writeFileSync(path.join(root, file), text);
    }
    return problems(root);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
}

const takes = (file, target) =>
  `${file} imports ${target}: today's interface never takes from the new one`;
const shows = (...way) => `${way.join(" → ")}: the new interface never shows a screen of today's`;

describe("the two interfaces", () => {
  it("may share the layer under the screens", () => {
    assert.deepEqual(found(), []);
  });

  for (const [how, line] of [
    ["an import", 'import { App } from "../../next/App";'],
    ["a type's import", 'import type { App } from "../../next/App";'],
    ["a re-export", 'export * from "../../next";'],
    ["a late import", 'const late = () => import("../../next/index");'],
    ["the package's own name", 'import { App } from "@afkfleet/ui/next";'],
  ]) {
    it(`refuses ${how} of the new interface in today's`, () => {
      const file = "packages/ui/src/features/bots/Card.tsx";
      const problem = found({ [file]: line });
      assert.equal(problem.length, 1);
      assert.match(
        problem[0],
        /^packages\/ui\/src\/features\/bots\/Card\.tsx imports packages\/ui\/src\/next\//,
      );
    });
  }

  it("refuses the new interface's styles in today's, and the shared layer reaching into it", () => {
    assert.deepEqual(
      found({
        "packages/ui/src/styles.css": '@import "./next/styles.css";',
        "packages/ui/src/app/theme.ts": 'import "../next/App";',
      }),
      [
        takes("packages/ui/src/app/theme.ts", "packages/ui/src/next/App.tsx"),
        takes("packages/ui/src/styles.css", "packages/ui/src/next/styles.css"),
      ],
    );
  });

  it("refuses a screen of today's in the new interface, through a package's alias too", () => {
    const app = "packages/ui/src/next/App.tsx";
    for (const [line, target] of [
      ['import "../features/bots/Card";', "packages/ui/src/features/bots/Card.tsx"],
      ['import "#components/ui/button";', "packages/ui/src/components/ui/button.tsx"],
      ['import "@afkfleet/ui";', "packages/ui/src/index.ts"],
      ['import "../App";', "packages/ui/src/App.tsx"],
    ]) {
      assert.deepEqual(found({ [app]: line }), [shows(app, target)], line);
    }
  });

  it("refuses one that only the shared layer brings along, and shows the way there", () => {
    assert.deepEqual(found({ "packages/ui/src/features/bots/recall.ts": 'import "./Card";' }), [
      shows(
        "packages/ui/src/next/App.tsx",
        "packages/ui/src/features/bots/recall.ts",
        "packages/ui/src/features/bots/Card.tsx",
      ),
    ]);
  });

  it("refuses today's styles in the new interface's", () => {
    const styles = "packages/ui/src/next/styles.css";
    assert.deepEqual(found({ [styles]: '@import "../styles.css";' }), [
      shows(styles, "packages/ui/src/styles.css"),
    ]);
  });

  it("doesn't take an import it can't find for none", () => {
    assert.throws(
      () => found({ "packages/ui/src/next/App.tsx": 'import "./gone";' }),
      /next\/App\.tsx imports \.\/gone, which isn't there/,
    );
  });
});

describe("what's shared on purpose", () => {
  it("is the live view, file by file, so a new screen there is refused until somebody adds it", () => {
    assert.deepEqual(SHARED, [
      "packages/ui/src/features/live-view/LiveView.tsx",
      "packages/ui/src/features/live-view/MapSigns.tsx",
    ]);
    for (const file of SHARED) {
      assert.equal(existsSync(path.join(ROOT, file)), true, file);
      assert.equal(isTodays(file), false, file);
    }
    assert.equal(isTodays("packages/ui/src/features/live-view/Another.tsx"), true);
    assert.equal(isTodays("packages/ui/src/features/bots/Another.tsx"), true);
    assert.equal(isTodays("packages/ui/src/features/bots/recall.ts"), false);
  });
});

describe("the imports of a source", () => {
  it("are read in every form, and never from a comment", () => {
    assert.deepEqual(
      specifiers(
        "a.ts",
        [
          'import a from "./a";',
          "// import b from './b';",
          'export * from "./c";',
          'import "./d.css";',
          'const e = () => import("./e");',
          'new Worker(new URL("./f.ts", import.meta.url), { type: "module" });',
          'const folder = new URL("../build", import.meta.url);',
        ].join("\n"),
      ),
      ["./a", "./c", "./d.css", "./e", "./f.ts"],
    );
    assert.deepEqual(
      specifiers("a.css", '@import "tailwindcss" source(".");\n/* @import "x"; */'),
      ["tailwindcss"],
    );
  });
});

describe("the repository", () => {
  it("keeps its two interfaces apart", () => {
    const files = sources(ROOT);
    for (const file of [
      "packages/ui/src/next/App.tsx",
      "packages/ui/src/next/styles.css",
      "packages/ui/src/features/home/components/Home.tsx",
      "apps/desktop/next/main.tsx",
      "apps/desktop/src/main.tsx",
    ]) {
      assert.ok(files.includes(file), file);
    }
    assert.deepEqual(problems(ROOT), []);
  });
});
