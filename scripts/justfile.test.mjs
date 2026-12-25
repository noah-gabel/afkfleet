// Tests for justfile.mjs. Run with `just scripts-test`.
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { describe, it } from "node:test";

import { readJustfile, recipeBody, recipeDependencies, recipeParameters } from "./justfile.mjs";

const TEXT = `set windows-shell := ["pwsh", "-NoLogo", "-NoProfile", "-Command"]

# A recipe with no parameters.
plain:
    echo one
    echo two

plain-two:
    echo three

[no-exit-message]
paths dir=(justfile_directory() / "target" / "dod-run" / "agent") $AFKFLEET_A__FILE=(dir / "agent.crt") $AFKFLEET_A__LOG__FILTER="info" username:
    node scripts/x.mjs "{{ dir }}"

after: plain _helper-two
    echo four
`;

describe("recipeBody", () => {
  it("gives a recipe's lines without their indentation, up to the first that isn't indented", () => {
    assert.deepEqual(recipeBody("plain", TEXT), ["echo one", "echo two"]);
  });

  it("finds a recipe by its whole name, with or without parameters or dependencies", () => {
    assert.deepEqual(recipeBody("plain-two", TEXT), ["echo three"]);
    assert.deepEqual(recipeBody("paths", TEXT), ['node scripts/x.mjs "{{ dir }}"']);
    assert.deepEqual(recipeBody("after", TEXT), ["echo four"]);
  });

  it("throws for a recipe the justfile doesn't have", () => {
    assert.throws(() => recipeBody("plai", TEXT), /the justfile has no recipe plai/);
  });
});

describe("recipeParameters", () => {
  it("gives every parameter with its default as written, and null for none", () => {
    assert.deepEqual(recipeParameters("paths", TEXT), {
      dir: '(justfile_directory() / "target" / "dod-run" / "agent")',
      $AFKFLEET_A__FILE: '(dir / "agent.crt")',
      $AFKFLEET_A__LOG__FILTER: '"info"',
      username: null,
    });
  });

  it("gives no parameters for a recipe without any", () => {
    assert.deepEqual(recipeParameters("plain", TEXT), {});
    assert.deepEqual(recipeParameters("after", TEXT), {});
  });
});

describe("recipeDependencies", () => {
  it("gives the recipes after the header's colon, in order", () => {
    assert.deepEqual(recipeDependencies("after", TEXT), ["plain", "_helper-two"]);
    assert.deepEqual(recipeDependencies("paths", TEXT), []);
  });
});

describe("readJustfile", () => {
  it("reads the repository's justfile", () => {
    assert.deepEqual(recipeBody("scripts-test", readJustfile()), [
      'node --test "scripts/*.test.mjs"',
    ]);
  });
});

describe("the deny recipe", () => {
  // A pass without --locked rewrites a lockfile that isn't up to date and checks the rewritten
  // one: fuzz/Cargo.lock still named the version before a bump, unseen (ADR-0035).
  it("runs every pass with --locked, so a stale lockfile fails instead of being rewritten", () => {
    const passes = recipeBody("deny", readJustfile()).filter((line) => line.startsWith("cargo "));

    assert.equal(passes.length, 4);
    for (const pass of passes) {
      assert.match(pass, /^cargo deny --locked /);
    }
  });

  // deny.toml's exception for ring holds for every member, and this check, whose own calls of
  // cargo are --locked too, holds it to the builds that contain fleet-mc (ADR-0064).
  it("ends with the check of where ring is, and runs nothing else", () => {
    const others = recipeBody("deny", readJustfile()).filter((line) => !line.startsWith("cargo "));

    assert.deepEqual(others, ["node scripts/ring-check.mjs"]);
  });

  // A job that only installs Rust would run that script on whatever Node its runner's image
  // ships, or none: the weekly audit's job did.
  it("is run only by CI jobs that set up Node, which its last step needs", () => {
    const workflows = new URL("../.github/workflows/", import.meta.url);
    const jobs = readdirSync(workflows)
      .filter((file) => file.endsWith(".yml"))
      .flatMap((file) =>
        readFileSync(new URL(file, workflows), "utf8")
          .split(/^(?= {2}[\w-]+:\r?$)/m)
          .filter((job) => /^ +- run: just deny\r?$/m.test(job))
          .map((job) => ({ file, name: job.slice(0, job.indexOf(":")).trim(), job })),
      );

    assert.deepEqual(jobs.map(({ file, name }) => `${file}: ${name}`).sort(), [
      "audit.yml: cargo-deny",
      "ci.yml: deny",
    ]);
    for (const { file, name, job } of jobs) {
      assert.match(job, /^ +- uses: actions\/setup-node@[0-9a-f]{40} /m, `${file}: ${name}`);
    }
  });
});
