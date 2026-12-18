// One azalea everywhere (scripts/azalea-pin.mjs; Plan.md P17.3, P17.4, ADR-0055, Z2).
import assert from "node:assert/strict";
import { describe, it } from "node:test";

import { AZALEA_GIT, packages, problems, repository, requirements } from "./azalea-pin.mjs";

const REGISTRY = "registry+https://github.com/rust-lang/crates.io-index";
const REV = "0123456789abcdef0123456789abcdef01234567";
const OTHER_REV = "89abcdef0123456789abcdef0123456789abcdef";
/** The source cargo locks for a dependency named by `git` and `rev`. */
const PINNED = `git+${AZALEA_GIT}?rev=${REV}#${REV}`;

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

/** A manifest whose azalea and azalea-language are these inline tables' insides. */
function manifest(azalea, language = azalea) {
  return [
    "[workspace.dependencies]",
    "# azalea: exact pin",
    `azalea = { ${azalea}, default-features = false }`,
    `azalea-language = { ${language} }`,
    'tokio = "1.0.0"',
  ].join("\n");
}

const SPEC = `git = "${AZALEA_GIT}", rev = "${REV}", version = "=1.2.3"`;
const MANIFEST = manifest(SPEC);
const GOOD = lock(
  ["azalea", "1.2.3+mc9.9", PINNED],
  ["azalea-core", "1.2.3+mc9.9", PINNED],
  ["ours", "0.1.0", undefined],
  ["tokio", "1.0.0", REGISTRY],
);

/** The problems of MANIFEST beside this lockfile. */
function inLock(text) {
  return problems({ "a/Cargo.toml": MANIFEST }, { "a/Cargo.lock": text });
}

/** The problems of a manifest whose azalea alone is `azalea`, beside GOOD. */
function inManifest(azalea) {
  return problems({ "a/Cargo.toml": manifest(azalea, SPEC) }, { "a/Cargo.lock": GOOD });
}

describe("the repository's azalea", () => {
  it("is one exact commit of azalea's repository in every manifest and lockfile", () => {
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

describe("requirements()", () => {
  it("reads a dependency's source and version from its inline table", () => {
    assert.deepEqual(requirements(MANIFEST), [
      { name: "azalea", git: AZALEA_GIT, rev: REV, version: "=1.2.3", spec: [], elsewhere: false },
      {
        name: "azalea-language",
        git: AZALEA_GIT,
        rev: REV,
        version: "=1.2.3",
        spec: [],
        elsewhere: false,
      },
    ]);
  });

  it("reads a bare version as a dependency from crates.io", () => {
    assert.deepEqual(requirements('azalea = "=1.2.3"'), [
      {
        name: "azalea",
        git: undefined,
        rev: undefined,
        version: "=1.2.3",
        spec: [],
        elsewhere: false,
      },
    ]);
  });
});

describe("problems() in a manifest", () => {
  it("finds none when every file names the same commit", () => {
    assert.deepEqual(inLock(GOOD), []);
  });

  it("refuses a version requirement that isn't exact", () => {
    assert.deepEqual(inManifest(SPEC.replace('"=1.2.3"', '"1.2.3"')), [
      'a/Cargo.toml: azalea version = "1.2.3" isn\'t an exact pin (=x.y.z)',
    ]);
  });

  it("refuses a git dependency without a version", () => {
    assert.deepEqual(inManifest(SPEC.replace(', version = "=1.2.3"', "")), [
      "a/Cargo.toml: azalea names no version",
    ]);
  });

  it("refuses two versions that differ, in one manifest or across two", () => {
    const other = manifest(SPEC, SPEC.replace("=1.2.3", "=1.2.2"));
    assert.deepEqual(
      problems({ "a/Cargo.toml": MANIFEST, "b/Cargo.toml": other }, { "a/Cargo.lock": GOOD }),
      ['b/Cargo.toml: azalea-language version = "=1.2.2" differs from =1.2.3'],
    );
  });

  it("refuses azalea from crates.io", () => {
    assert.deepEqual(inManifest('version = "=1.2.3"'), [
      `a/Cargo.toml: azalea isn't named by git from ${AZALEA_GIT}`,
    ]);
    assert.deepEqual(
      problems(
        { "a/Cargo.toml": MANIFEST.replace(/^azalea = .*$/m, 'azalea = "=1.2.3"') },
        { "a/Cargo.lock": GOOD },
      ),
      [`a/Cargo.toml: azalea isn't named by git from ${AZALEA_GIT}`],
    );
  });

  it("refuses another repository, a fork among them", () => {
    assert.deepEqual(inManifest(SPEC.replace(AZALEA_GIT, "https://github.com/someone/azalea")), [
      `a/Cargo.toml: azalea isn't named by git from ${AZALEA_GIT}`,
    ]);
  });

  it("refuses a path or another registry beside the git source", () => {
    assert.deepEqual(inManifest(`${SPEC}, path = "../azalea"`), [
      "a/Cargo.toml: azalea names a path or a registry",
    ]);
    assert.deepEqual(inManifest(`${SPEC}, registry = "other"`), [
      "a/Cargo.toml: azalea names a path or a registry",
    ]);
  });

  it("refuses a branch or a tag, with a rev or instead of one", () => {
    assert.deepEqual(inManifest(`${SPEC}, branch = "main"`), [
      "a/Cargo.toml: azalea names a branch: only rev may pin it",
    ]);
    const tagged = SPEC.replace(`rev = "${REV}"`, 'tag = "v1.2.3"');
    assert.deepEqual(inManifest(tagged), [
      "a/Cargo.toml: azalea names a tag: only rev may pin it",
      "a/Cargo.toml: azalea names no rev",
    ]);
  });

  it("refuses a rev that isn't a full commit", () => {
    assert.deepEqual(inManifest(SPEC.replace(REV, REV.slice(0, 10))), [
      `a/Cargo.toml: azalea rev = "${REV.slice(0, 10)}" isn't a full commit (40 hex digits)`,
    ]);
    assert.deepEqual(inManifest(SPEC.replace(REV, REV.toUpperCase())), [
      `a/Cargo.toml: azalea rev = "${REV.toUpperCase()}" isn't a full commit (40 hex digits)`,
    ]);
  });

  it("refuses two revs that differ, in one manifest or across two", () => {
    const other = manifest(SPEC, SPEC.replace(REV, OTHER_REV));
    assert.deepEqual(
      problems({ "a/Cargo.toml": MANIFEST, "b/Cargo.toml": other }, { "a/Cargo.lock": GOOD }),
      [`b/Cargo.toml: azalea-language rev = "${OTHER_REV}" differs from ${REV}`],
    );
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
});

describe("problems() in a lockfile", () => {
  it("refuses another azalea version than the pinned one", () => {
    assert.deepEqual(
      inLock(lock(["azalea", "1.2.3+mc9.9", PINNED], ["azalea-core", "1.2.2", PINNED])),
      ["a/Cargo.lock: azalea-core 1.2.2 isn't the pinned 1.2.3"],
    );
  });

  it("refuses an azalea crate from crates.io", () => {
    assert.deepEqual(
      inLock(lock(["azalea", "1.2.3+mc9.9", PINNED], ["azalea-core", "1.2.3+mc9.9", REGISTRY])),
      [`a/Cargo.lock: azalea-core 1.2.3+mc9.9 comes from ${REGISTRY}, not ${PINNED}`],
    );
  });

  it("refuses an azalea crate at another commit, or by a branch at the same one", () => {
    const other = `git+${AZALEA_GIT}?rev=${OTHER_REV}#${OTHER_REV}`;
    const branch = `git+${AZALEA_GIT}?branch=main#${REV}`;
    assert.deepEqual(
      inLock(
        lock(
          ["azalea", "1.2.3+mc9.9", PINNED],
          ["azalea-core", "1.2.3+mc9.9", other],
          ["azalea-buf", "1.2.3+mc9.9", branch],
        ),
      ),
      [
        `a/Cargo.lock: azalea-core 1.2.3+mc9.9 comes from ${other}, not ${PINNED}`,
        `a/Cargo.lock: azalea-buf 1.2.3+mc9.9 comes from ${branch}, not ${PINNED}`,
      ],
    );
  });

  it("refuses an azalea crate from a path", () => {
    assert.deepEqual(
      inLock(lock(["azalea", "1.2.3+mc9.9", PINNED], ["azalea-core", "1.2.3+mc9.9", undefined])),
      [`a/Cargo.lock: azalea-core 1.2.3+mc9.9 comes from a path, not ${PINNED}`],
    );
  });

  it("refuses a lockfile without azalea", () => {
    assert.deepEqual(inLock(lock()), ["a/Cargo.lock: holds no azalea"]);
  });

  it("refuses any other package from git, from azalea's own organisation too", () => {
    const git = lock(
      ["azalea", "1.2.3+mc9.9", PINNED],
      ["simdnbt", "0.1.0", `git+https://github.com/azalea-rs/simdnbt#${OTHER_REV}`],
      ["other", "1.0.0", `git+https://example.com/x?rev=${REV}#${REV}`],
    );
    assert.deepEqual(inLock(git), [
      "a/Cargo.lock: simdnbt 0.1.0 comes from git",
      "a/Cargo.lock: other 1.0.0 comes from git",
    ]);
  });

  it("holds every lockfile to the one revision", () => {
    const other = `git+${AZALEA_GIT}?rev=${OTHER_REV}#${OTHER_REV}`;
    assert.deepEqual(
      problems(
        { "a/Cargo.toml": MANIFEST },
        { "a/Cargo.lock": GOOD, "b/Cargo.lock": lock(["azalea", "1.2.3+mc9.9", other]) },
      ),
      [`b/Cargo.lock: azalea 1.2.3+mc9.9 comes from ${other}, not ${PINNED}`],
    );
  });
});
