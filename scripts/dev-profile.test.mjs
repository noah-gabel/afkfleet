// Holds the packages Cargo.toml optimizes in dev builds, which tests inherit. Run with
// `just scripts-test`.
//
// Two kinds of code run in tests at what they cost in the build that ships, because a test
// holds them to a real bound (ADR-0016, ADR-0057):
// - argon2, its blake2 and zxcvbn: every test hashes passwords at the real baseline.
// - rhai and fleet-script: the slow tests and the long run run a script's hooks on the real
//   agent against a hook's real time (5 ms, and 20 ms in a second). Unoptimized, a hook
//   costs five to ten times a release build's, and a starter template's page read reached
//   the 5 ms on CI's runners.
// Dropping one of these tables makes no test fail on a fast machine, so this one does.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { describe, it } from "node:test";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");

/** The packages that are optimized in dev builds. */
const OPTIMIZED = ["argon2", "blake2", "fleet-script", "rhai", "zxcvbn"];

/**
 * The `opt-level` of each `[profile.<profile>.package.<name>]` table in `text`, by name;
 * `undefined` for a table that sets none. Comments and other tables are left out.
 */
function packageLevels(text, profile) {
  const levels = new Map();
  let current = null;
  for (const line of text.split("\n").map((raw) => raw.trim())) {
    const header = /^\[+([^\]]+)\]+$/.exec(line)?.[1];
    if (header !== undefined) {
      const prefix = `profile.${profile}.package.`;
      current = header.startsWith(prefix) ? header.slice(prefix.length).replaceAll('"', "") : null;
      if (current !== null && !levels.has(current)) {
        levels.set(current, undefined);
      }
    } else if (current !== null) {
      const level = /^opt-level\s*=\s*(\S+)$/.exec(line)?.[1];
      if (level !== undefined) {
        levels.set(current, level.replaceAll('"', ""));
      }
    }
  }
  return levels;
}

describe("packageLevels", () => {
  it("reads each package table's level of one profile, apart from comments and other tables", () => {
    const levels = packageLevels(
      [
        "[profile.dev]",
        "opt-level = 0",
        "[profile.dev.package.argon2]",
        "# opt-level = 0",
        "opt-level = 3",
        '[profile.dev.package."fleet-script"]',
        "opt-level = 2",
        "[profile.dev.package.empty]",
        "debug = false",
        "[profile.release.package.rhai]",
        "opt-level = 3",
        "[profile.mutants]",
        'inherits = "test"',
      ].join("\n"),
      "dev",
    );

    assert.deepEqual(
      [...levels],
      [
        ["argon2", "3"],
        ["fleet-script", "2"],
        ["empty", undefined],
      ],
    );
  });
});

describe("Cargo.toml", () => {
  const text = readFileSync(join(root, "Cargo.toml"), "utf8");

  it("optimizes exactly these packages in dev builds, fully", () => {
    const levels = packageLevels(text, "dev");

    assert.deepEqual(
      [...levels].sort(([a], [b]) => a.localeCompare(b)),
      OPTIMIZED.map((name) => [name, "3"]),
    );
  });

  it("leaves them optimized in the profiles that tests and mutants build with", () => {
    // `test` inherits `dev`, and `mutants` inherits `test`: a package table of their own
    // would replace dev's for that package.
    for (const profile of ["test", "mutants"]) {
      assert.deepEqual([...packageLevels(text, profile)], [], profile);
    }
  });
});
