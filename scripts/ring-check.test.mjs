// Tests for ring-check.mjs. Run with `just scripts-test`.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { describe, it } from "node:test";

import { checkTree, holders, ringProblems, targetsFor, treeArgs } from "./ring-check.mjs";

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8");

/** A member as `cargo metadata` lists it, with the members it names under each kind. */
function member(name, { normal = [], build = [], dev = [] } = {}) {
  const named = (names, kind) => names.map((dependency) => ({ name: dependency, kind }));
  return {
    id: `path+file:///path/to/afkfleet/crates/${name}#0.1.0`,
    name,
    dependencies: [...named(normal, null), ...named(build, "build"), ...named(dev, "dev")],
  };
}

/** `cargo metadata`'s output for `members`, with a package beside them that is none. */
function metadata(members) {
  return {
    packages: [...members, member("azalea", { normal: ["azalea-auth"] })],
    workspace_members: members.map(({ id }) => id),
  };
}

/** The workspace's shape: the agent links fleet-mc, and one member only tests with it. */
const WORKSPACE = metadata([
  member("fleet-core"),
  member("fleet-mc", { normal: ["fleet-core", "azalea"] }),
  member("fleet-agent", { normal: ["fleet-mc"] }),
  member("fleet-server", { normal: ["fleet-core"] }),
  member("fleet-integration", { dev: ["fleet-agent", "fleet-server"] }),
  member("afkfleet-desktop"),
]);

const line = (name) => `${name} v0.1.0 (/path/to/afkfleet/crates/${name})`;
const CLEAN_TREE = (name) => `${line(name)}\nrustls v0.23.49\naws-lc-rs v1.18.1\n`;
const RING_TREE = (name) => `${CLEAN_TREE(name)}rustls-webpki v0.103.13\nring v0.17.14\n`;

/** A cargo whose trees hold ring for the members `withRing` names, and only for them. */
function cargoOf(workspace, withRing) {
  const asked = [];
  const run = (args) => {
    asked.push(args);
    if (args[0] === "metadata") {
      return JSON.stringify(workspace);
    }
    const name = args[args.indexOf("--package") + 1];
    return (withRing.includes(name) ? RING_TREE : CLEAN_TREE)(name);
  };
  return { asked, run };
}

describe("holders", () => {
  it("are fleet-mc and every member that links it, however far away", () => {
    const workspace = metadata([
      member("fleet-mc"),
      member("fleet-agent", { normal: ["fleet-mc"] }),
      member("fleet-fuzz", { normal: ["fleet-agent"] }),
      member("fleet-server"),
    ]);

    assert.deepEqual(holders(workspace), ["fleet-agent", "fleet-fuzz", "fleet-mc"]);
  });

  it("count a build dependency and leave a dev-dependency out", () => {
    const workspace = metadata([
      member("fleet-mc"),
      member("builds-with-it", { build: ["fleet-mc"] }),
      member("tests-with-it", { dev: ["fleet-mc"] }),
    ]);

    assert.deepEqual(holders(workspace), ["builds-with-it", "fleet-mc"]);
  });
});

describe("treeArgs", () => {
  it("ask for one member alone, with everything it could be built with", () => {
    assert.deepEqual(treeArgs("fleet-server"), [
      "tree",
      "--locked",
      "--color",
      "never",
      "--package",
      "fleet-server",
      "--all-features",
      "--edges",
      "normal,build",
      "--target",
      "x86_64-pc-windows-msvc",
      "--target",
      "x86_64-unknown-linux-gnu",
      "--target",
      "aarch64-unknown-linux-gnu",
      "--prefix",
      "none",
      "--format",
      "{p}",
    ]);
  });

  it("ask for the desktop app on Windows alone, as `tauri build` builds it", () => {
    const args = treeArgs("afkfleet-desktop");

    assert.deepEqual(
      args.filter((_, index) => args[index - 1] === "--target"),
      ["x86_64-pc-windows-msvc"],
    );
    assert.equal(args[args.indexOf("--features") + 1], "tauri/custom-protocol");
  });

  it("cover the targets deny.toml checks", () => {
    const [, listed] = /^targets = (\[.*\])$/m.exec(read("deny.toml"));

    assert.deepEqual(targetsFor("fleet-server"), JSON.parse(listed));
  });
});

describe("checkTree", () => {
  it("passes a member's tree without ring", () => {
    assert.deepEqual(checkTree("fleet-server", CLEAN_TREE("fleet-server")), []);
  });

  it("reports ring", () => {
    assert.deepEqual(checkTree("fleet-server", RING_TREE("fleet-server")), [
      "ring is in what's built for fleet-server",
    ]);
  });

  it("isn't misled by a crate whose name holds the word", () => {
    const tree = `${line("fleet-server")}\nring-compat v0.8.0\nstring v0.3.1\n`;

    assert.deepEqual(checkTree("fleet-server", tree), []);
  });

  it("fails when cargo didn't list the member, for then it proves nothing", () => {
    for (const tree of ["", "rustls v0.23.49\n"]) {
      assert.deepEqual(checkTree("fleet-server", tree), [
        "cargo tree didn't list fleet-server, so the check proves nothing about it",
      ]);
    }
  });

  it("fails on a line it can't read", () => {
    assert.deepEqual(
      checkTree("fleet-server", `${CLEAN_TREE("fleet-server")}├── ring v0.17.14\n`),
      ["fleet-server: line 4 of cargo tree's output can't be read: `├── ring v0.17.14`"],
    );
  });

  it("fails on a line cargo coloured, as CI's CARGO_TERM_COLOR would have it", () => {
    const coloured = "serde v1.0.230 \u001b[33m\u001b[2m(*)\u001b[39m\u001b[22m";

    assert.deepEqual(checkTree("fleet-server", `${CLEAN_TREE("fleet-server")}${coloured}\n`), [
      `fleet-server: line 4 of cargo tree's output can't be read: \`${coloured}\``,
    ]);
  });
});

describe("ringProblems", () => {
  it("finds none while ring is only where fleet-mc is, and asks about every other member", () => {
    const { asked, run } = cargoOf(WORKSPACE, ["fleet-mc", "fleet-agent"]);

    assert.deepEqual(ringProblems(run), []);
    assert.deepEqual(asked, [
      ["metadata", "--locked", "--no-deps", "--format-version", "1"],
      ...["fleet-mc", "afkfleet-desktop", "fleet-core", "fleet-integration", "fleet-server"].map(
        treeArgs,
      ),
    ]);
  });

  it("reports every other member that holds ring", () => {
    const { run } = cargoOf(WORKSPACE, ["fleet-mc", "fleet-agent", "fleet-core", "fleet-server"]);

    assert.deepEqual(ringProblems(run), [
      "ring is in what's built for fleet-core",
      "ring is in what's built for fleet-server",
    ]);
  });

  it("never lets the server or the app link fleet-mc, whose builds may hold ring", () => {
    const workspace = metadata([
      member("fleet-mc"),
      member("fleet-server", { normal: ["fleet-mc"] }),
      member("afkfleet-desktop", { build: ["fleet-server"] }),
    ]);
    const { run } = cargoOf(workspace, ["fleet-mc"]);

    assert.deepEqual(ringProblems(run), [
      "afkfleet-desktop depends on fleet-mc, whose builds hold ring: it must stay without it",
      "fleet-server depends on fleet-mc, whose builds hold ring: it must stay without it",
    ]);
  });

  it("fails when a member it names is gone, renamed perhaps", () => {
    const { run } = cargoOf(metadata([member("fleet-mc")]), ["fleet-mc"]);

    assert.deepEqual(ringProblems(run), [
      "afkfleet-desktop is no workspace member, so the check proves nothing about it",
      "fleet-server is no workspace member, so the check proves nothing about it",
    ]);
  });

  it("fails once fleet-mc's own builds hold no ring, for the exception is then too wide", () => {
    const { run } = cargoOf(WORKSPACE, []);

    assert.deepEqual(ringProblems(run), [
      "ring isn't in what's built for fleet-mc: take its exception out of deny.toml, and this check with it",
    ]);
  });
});

// What the check proves of one member alone is true of what's shipped only while each
// artifact is built alone: a build of the agent and the server together would give the
// server's rustls the agent's `ring` feature.
describe("what's shipped is built one package at a time", () => {
  for (const [dockerfile, name] of [
    ["server", "fleet-server"],
    ["agent", "fleet-agent"],
  ]) {
    it(`the ${dockerfile}'s image`, () => {
      const builds = read(`deploy/docker/${dockerfile}.Dockerfile`)
        .split("\n")
        .filter((text) => /^RUN .*\bcargo (?:build|chef cook)\b/.test(text));

      assert.equal(builds.length, 2);
      for (const build of builds) {
        assert.deepEqual(build.match(/(?:--package|-p)[ =]\S+|--workspace|--all\b/g), [
          `--package ${name}`,
        ]);
      }
    });
  }
});
