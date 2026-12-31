// Holds when the Slow tests workflow runs (.github/workflows/slow-tests.yml). Run with
// `just scripts-test`.
//
// `just quick` leaves the container tests to GitHub: weekly, on demand, and on the pull requests
// that touch fleet-mc or the container files. A pull request that changes a Dockerfile, a compose
// file or the Paper harness and starts no run would merge with its container tests never run, so
// this file holds the triggers word for word, tries the paths on the files they are there for,
// and checks that every path still names a file of the repository and that every container file
// the workflow's recipes name starts a run.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import path from "node:path";
import { describe, it } from "node:test";
import { fileURLToPath } from "node:url";

import { readJustfile, recipeBody, recipeDependencies } from "./justfile.mjs";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const FILE = ".github/workflows/slow-tests.yml";
const workflow = readFileSync(path.join(ROOT, FILE), "utf8").replaceAll("\r\n", "\n");

/** The workflow's `on:` block, comment lines left out. */
function triggers(text) {
  const lines = text.split("\n");
  const start = lines.indexOf("on:");
  assert.ok(start >= 0, "no on:");
  const rest = lines.slice(start + 1);
  const end = rest.findIndex((line) => line !== "" && !line.startsWith(" "));
  return rest.slice(0, end).filter((line) => line.trim() !== "" && !/^\s*#/.test(line));
}

/** The pull-request trigger's path patterns, in order. */
function patterns(text) {
  return triggers(text)
    .map((line) => /^ {6}- "(.+)"$/.exec(line)?.[1])
    .filter((pattern) => pattern !== undefined);
}

/** A path pattern as GitHub reads it: `*` stays inside a folder, `**` crosses folders. */
function matcher(pattern) {
  const source = pattern
    .split(/(\*\*|\*)/)
    .map((part) =>
      part === "**" ? ".*" : part === "*" ? "[^/]*" : part.replace(/[.+?^${}()|[\]\\]/g, "\\$&"),
    )
    .join("");
  return new RegExp(`^${source}$`);
}

/** Whether a pull request that changes `file` alone starts a run: the last pattern that matches decides. */
function starts(file, all) {
  let included = false;
  for (const pattern of all) {
    const negated = pattern.startsWith("!");
    if (matcher(negated ? pattern.slice(1) : pattern).test(file)) {
      included = !negated;
    }
  }
  return included;
}

/** Every file of the repository, as git names them. */
function tracked() {
  const ran = spawnSync("git", ["ls-files", "-z"], {
    cwd: ROOT,
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
  });
  assert.equal(ran.status, 0, ran.stderr);
  return ran.stdout.split("\0").filter((name) => name !== "");
}

const PATHS = patterns(workflow);

describe("starts", () => {
  it("reads a pattern as GitHub does, and lets the last match decide", () => {
    const all = ["deploy/**", "!deploy/docker/shots.Dockerfile*", "crates/x/tests/slow_*/**"];

    assert.equal(starts("deploy/docker/a.Dockerfile", all), true);
    assert.equal(starts("deploy/docker/shots.Dockerfile", all), false);
    assert.equal(starts("deploy/docker/shots.Dockerfile.dockerignore", all), false);
    assert.equal(starts("deploy/docker/shots.Dockerfile/x", all), true, "* stays in a folder");
    assert.equal(starts("crates/x/tests/slow_a/b/c.rs", all), true);
    assert.equal(starts("crates/x/tests/fast/slow_a.rs", all), false);
    assert.equal(starts("deployx/a", all), false);
    assert.equal(starts("a.dockerignore", [".dockerignore"]), false, "a dot is a dot");
  });
});

describe("the Slow tests workflow's triggers", () => {
  it("are the weekly run, the run on demand and the pull requests on these paths, and no other", () => {
    assert.deepEqual(triggers(workflow), [
      "  schedule:",
      '    - cron: "17 7 * * 1" # Mondays, 07:17 UTC, an hour after audit.yml',
      "  workflow_dispatch:",
      "  pull_request:",
      "    paths:",
      '      - "crates/fleet-mc/**"',
      '      - "spikes/toolchain-check/Cargo.toml"',
      '      - "rust-toolchain.toml"',
      '      - "deploy/**"',
      '      - "!deploy/docker/shots.Dockerfile*"',
      '      - ".dockerignore"',
      '      - "translator/**"',
      '      - "harness/**"',
      '      - "scripts/harness-pins.mjs"',
      '      - "crates/fleet-agent/tests/slow_compose/**"',
      '      - "crates/fleet-integration/tests/integration/slow_*/**"',
      '      - "crates/fleet-integration/tests/integration/smoke/**"',
      '      - "crates/fleet-integration/tests/integration/sftp/**"',
      '      - "crates/fleet-integration/tests/integration/long_run/**"',
      '      - ".github/workflows/slow-tests.yml"',
    ]);
  });

  it("start a run for fleet-mc, the container files, the harness and the workflow itself", () => {
    for (const file of [
      "crates/fleet-mc/src/lib.rs",
      "crates/fleet-mc/Cargo.toml",
      "crates/fleet-mc/tests/slow_join.rs",
      "spikes/toolchain-check/Cargo.toml",
      "rust-toolchain.toml",
      "deploy/docker/server.Dockerfile",
      "deploy/docker/agent.Dockerfile",
      "deploy/docker/paper.Dockerfile",
      "deploy/compose.yaml",
      "deploy/compose.dev.yaml",
      "deploy/Caddyfile",
      "deploy/setup.sh",
      "deploy/dev/agent.compose.toml",
      ".dockerignore",
      "translator/keeper/src/main.rs",
      "translator/plugin/viaproxy.yml",
      "harness/paper/plugin/plugin.yml",
      "harness/paper/server/start.sh",
      "scripts/harness-pins.mjs",
      "crates/fleet-agent/tests/slow_compose/main.rs",
      "crates/fleet-integration/tests/integration/slow_trading/examples.rs",
      "crates/fleet-integration/tests/integration/smoke/ops/mod.rs",
      "crates/fleet-integration/tests/integration/sftp/mod.rs",
      "crates/fleet-integration/tests/integration/long_run/mod.rs",
      FILE,
    ]) {
      assert.equal(starts(file, PATHS), true, file);
    }
  });

  it("start none for the other crates, the docs, the frontend or the screenshots' image", () => {
    for (const file of [
      "crates/fleet-core/src/lib.rs",
      "crates/fleet-server/src/lib.rs",
      "crates/fleet-agent/src/lib.rs",
      "crates/fleet-integration/tests/integration/loopback/outage.rs",
      "crates/fleet-integration/tests/integration/main.rs",
      "apps/desktop/src-tauri/src/lib.rs",
      "packages/ui/src/App.tsx",
      "docs/development.md",
      "Plan.md",
      "Cargo.toml",
      "Cargo.lock",
      "justfile",
      "scripts/quick.mjs",
      ".github/workflows/ci.yml",
      ".github/workflows/stack.yml",
      "deploy/docker/shots.Dockerfile",
      "deploy/docker/shots.Dockerfile.dockerignore",
      "spikes/toolchain-check/src/lib.rs",
    ]) {
      assert.equal(starts(file, PATHS), false, file);
    }
  });

  it("name with every path a file the repository has", () => {
    const files = tracked();

    for (const pattern of PATHS) {
      const own = matcher(pattern.replace(/^!/, ""));
      assert.ok(
        files.some((file) => own.test(file)),
        `${pattern} matches no file`,
      );
    }
  });

  it("start a run for every Dockerfile and compose file but the screenshots' image", () => {
    const container = tracked().filter(
      (file) => /(^|\/)[^/]*Dockerfile[^/]*$/.test(file) || /(^|\/)compose[^/]*\.ya?ml$/.test(file),
    );
    const left = container.filter((file) => !starts(file, PATHS));

    assert.ok(container.includes("deploy/docker/paper.Dockerfile"), "the list reads no file");
    assert.deepEqual(
      left.filter((file) => !file.startsWith("spikes/")),
      ["deploy/docker/shots.Dockerfile", "deploy/docker/shots.Dockerfile.dockerignore"],
    );
  });
});

describe("the Slow tests workflow's job", () => {
  /** A recipe's lines with those of every recipe it depends on, itself last. */
  function withDependencies(recipe, justfile) {
    return [
      ...recipeDependencies(recipe, justfile).flatMap((needed) =>
        withDependencies(needed, justfile),
      ),
      ...recipeBody(recipe, justfile),
    ];
  }

  it("runs the slow tests, then the long run, and nothing else of the repository", () => {
    const runs = workflow
      .split("\n")
      .map((line) => /^ {6}- run: (.+)$/.exec(line)?.[1])
      .filter((run) => run !== undefined);

    assert.deepEqual(runs, ["just test-slow", "just long-run"]);
  });

  it("is started by every file its recipes hand to Docker by name", () => {
    const justfile = readJustfile();
    const lines = ["test-slow", "long-run"].flatMap((recipe) => withDependencies(recipe, justfile));
    const named = lines.flatMap((line) =>
      [...line.matchAll(/--file (\S+)/g)].map((match) => match[1]),
    );
    const scripts = lines.flatMap((line) =>
      [...line.matchAll(/^node (scripts\/\S+)/g)].map((match) => match[1]),
    );

    assert.deepEqual([...new Set(named)].sort(), [
      "deploy/compose.dev.yaml",
      "deploy/docker/agent.Dockerfile",
      "deploy/docker/paper.Dockerfile",
      "deploy/docker/server.Dockerfile",
      "deploy/docker/translator.Dockerfile",
    ]);
    assert.deepEqual([...new Set(scripts)], ["scripts/harness-pins.mjs"]);
    for (const file of [...named, ...scripts]) {
      assert.equal(starts(file, PATHS), true, file);
    }
    // The Paper image's build context is the harness's folder, the other two images' is the
    // root, cut down by .dockerignore to the manifests, the toolchain file and the crates.
    assert.ok(lines.some((line) => line.endsWith("--tag afkfleet-paper:test harness/paper")));
    assert.equal(starts("harness/paper/server/server.properties", PATHS), true);
    // The translator's image is built from its own folder.
    assert.ok(
      lines.some(
        (line) => line.includes("--tag afkfleet-translator:dev ") && line.endsWith(" translator"),
      ),
    );
    assert.equal(starts("translator/keeper/Cargo.toml", PATHS), true);
  });
});
