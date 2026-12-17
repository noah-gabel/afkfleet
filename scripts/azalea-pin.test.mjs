// One azalea everywhere (scripts/azalea-pin.mjs; Plan.md P17.4, ADR-0055, Z2).
import assert from "node:assert/strict";
import { describe, it } from "node:test";

import { packages, problems, repository, requirements } from "./azalea-pin.mjs";

const REGISTRY = "registry+https://github.com/rust-lang/crates.io-index";
const GIT = "git+https://github.com/azalea-rs/azalea?rev=abc#abc";

/** A lockfile with these packages: [name, version, source]. */
function lock(...entries) {
  return [
    "version = 4",
    ...entries.map(([name, version, source]) =>
      [
        "[[package]]",
        `name = "${name}"`,
        `version = "${version}"`,
        ...(source === undefined ? [] : [`source = "${source}"`]),
      ].join("\n"),
    ),
  ].join("\n\n");
}

const MANIFEST = [
  "[workspace.dependencies]",
  "# azalea: exact pin",
  'azalea = { version = "=1.2.3", default-features = false }',
  'azalea-language = "=1.2.3"',
  'tokio = "1.0.0"',
].join("\n");
const GOOD = lock(
  ["azalea", "1.2.3+mc9.9", REGISTRY],
  ["azalea-core", "1.2.3+mc9.9", REGISTRY],
  ["ours", "0.1.0", undefined],
  ["tokio", "1.0.0", REGISTRY],
);

describe("the repository's azalea", () => {
  it("is one exact release from crates.io in every manifest and lockfile", () => {
    const [manifests, lockfiles] = repository();
    assert.deepEqual(problems(manifests, lockfiles), []);
  });

  it("is in every one of those files, so the check reads something", () => {
    const [manifests, lockfiles] = repository();
    for (const [path, text] of Object.entries(manifests)) {
      assert.ok(requirements(text).length > 0, path);
    }
    for (const [path, text] of Object.entries(lockfiles)) {
      assert.ok(packages(text).filter(({ name }) => name.startsWith("azalea")).length > 10, path);
    }
  });
});

describe("problems()", () => {
  it("finds none when every file names the same release", () => {
    assert.deepEqual(problems({ "a/Cargo.toml": MANIFEST }, { "a/Cargo.lock": GOOD }), []);
  });

  it("refuses a requirement that isn't exact", () => {
    const loose = MANIFEST.replace('"=1.2.3", default', '"1.2.3", default');
    assert.deepEqual(problems({ "a/Cargo.toml": loose }, { "a/Cargo.lock": GOOD }), [
      'a/Cargo.toml: azalea = "1.2.3" isn\'t an exact pin (=x.y.z)',
    ]);
  });

  it("refuses two pins that differ, in one manifest or across two", () => {
    const other = MANIFEST.replace('azalea-language = "=1.2.3"', 'azalea-language = "=1.2.2"');
    assert.deepEqual(
      problems({ "a/Cargo.toml": MANIFEST, "b/Cargo.toml": other }, { "a/Cargo.lock": GOOD }),
      ['b/Cargo.toml: azalea-language = "=1.2.2" differs from =1.2.3'],
    );
  });

  it("refuses a dependency named by git or by path", () => {
    const git = 'azalea = { git = "https://example.com/azalea", rev = "abc", version = "=1.2.3" }';
    assert.deepEqual(problems({ "a/Cargo.toml": git }, { "a/Cargo.lock": GOOD }), [
      "a/Cargo.toml: azalea comes from somewhere other than crates.io",
    ]);
  });

  it("refuses a manifest without azalea", () => {
    assert.deepEqual(
      problems(
        { "a/Cargo.toml": MANIFEST, "b/Cargo.toml": 'tokio = "1"' },
        { "a/Cargo.lock": GOOD },
      ),
      ["b/Cargo.toml: names no azalea"],
    );
  });

  it("refuses a lockfile with another azalea than the pinned one", () => {
    const stale = lock(["azalea", "1.2.3+mc9.9", REGISTRY], ["azalea-core", "1.2.2", REGISTRY]);
    assert.deepEqual(problems({ "a/Cargo.toml": MANIFEST }, { "a/Cargo.lock": stale }), [
      "a/Cargo.lock: azalea-core 1.2.2 isn't the pinned 1.2.3",
    ]);
  });

  it("refuses a lockfile without azalea", () => {
    assert.deepEqual(problems({ "a/Cargo.toml": MANIFEST }, { "a/Cargo.lock": lock() }), [
      "a/Cargo.lock: holds no azalea",
    ]);
  });

  it("refuses any package from git, azalea's or not", () => {
    const git = lock(
      ["azalea", "1.2.3+mc9.9", GIT],
      ["other", "1.0.0", "git+https://example.com/x#1"],
    );
    assert.deepEqual(problems({ "a/Cargo.toml": MANIFEST }, { "a/Cargo.lock": git }), [
      "a/Cargo.lock: azalea 1.2.3+mc9.9 comes from git",
      "a/Cargo.lock: other 1.0.0 comes from git",
    ]);
  });
});
