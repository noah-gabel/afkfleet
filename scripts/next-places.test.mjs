// A place of the new interface is a folder of its own (ADR-0083), so that several can be built at
// once: it adds one line to one shared file. Run with `just scripts-test`.
import assert from "node:assert/strict";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import path from "node:path";
import { describe, it } from "node:test";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const PLACES = path.join(ROOT, "packages/ui/src/next/places");
const ROWS = path.join(ROOT, "apps/desktop/e2e/specs/next");

/** `places/x-y`'s name in the router: `xY`. */
const nameOf = (folder) => folder.replace(/-([a-z])/g, (_, letter) => letter.toUpperCase());

const places = readdirSync(PLACES, { withFileTypes: true });
const folders = places.filter((entry) => entry.isDirectory()).map((entry) => entry.name);

describe("the new interface's places", () => {
  it("are folders, each with one line in places/index.ts and nothing else beside it", () => {
    assert.deepEqual(
      places.filter((entry) => !entry.isDirectory()).map((entry) => entry.name),
      ["index.ts"],
    );
    const lines = readFileSync(path.join(PLACES, "index.ts"), "utf8")
      .split("\n")
      .filter((line) => line !== "" && !line.startsWith("//"));
    assert.deepEqual(
      lines.sort(),
      folders.map((one) => `export { route as ${nameOf(one)} } from "./${one}/route";`).sort(),
    );
  });

  for (const folder of folders) {
    it(`${folder} brings its route and its rows for the sweep and the screenshots`, () => {
      assert.match(folder, /^[a-z]+(?:-[a-z]+)*$/);
      assert.equal(existsSync(path.join(PLACES, folder, "route.tsx")), true, "no route.tsx");
      const rows = readFileSync(path.join(ROWS, `${folder}.rows.spec.ts`), "utf8");
      assert.match(rows, /^import \{ row \} from "\.\/row";$/m, "its rows don't go through row.ts");
    });
  }

  it("are named nowhere else in the shared files", () => {
    for (const file of ["router.tsx", "App.tsx", "index.ts", "runtime.ts"]) {
      const source = readFileSync(path.join(PLACES, "..", file), "utf8");
      assert.doesNotMatch(source, /from "\.\/places\//, file);
    }
  });
});
