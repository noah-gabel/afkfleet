// Tests for quick.mjs. Run with `just scripts-test`.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import path from "node:path";
import { describe, it } from "node:test";
import { fileURLToPath } from "node:url";

import { readJustfile, recipeBody, recipeParameters } from "./justfile.mjs";
import {
  dependents,
  EVERY_CRATE,
  METADATA_ARGS,
  members,
  names,
  owner,
  parseArgs,
  plan,
  selection,
  steps,
  took,
  describe as words,
} from "./quick.mjs";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

/**
 * `cargo metadata --no-deps`'s answer for a workspace at `root`, in cargo's own shape, with
 * `separator` in its paths: `table` names each member's folder and the members it depends on,
 * `dev:` and `build:` before a name for those kinds. Every member also depends on a registry
 * crate, which has no path.
 */
function metadata(root, separator, table) {
  const at = (dir) => [root, ...dir.split("/")].join(separator);
  const packages = Object.entries(table).map(([name, [dir, ...needs]]) => ({
    name,
    id: `path+file:///${dir}#0.1.0`,
    manifest_path: `${at(dir)}${separator}Cargo.toml`,
    dependencies: [
      {
        name: "serde",
        kind: null,
        source: "registry+https://github.com/rust-lang/crates.io-index",
      },
      ...needs.map((need) => {
        const [kind, other] = need.includes(":") ? need.split(":") : [null, need];
        return { name: other, kind, path: at(table[other][0]), source: null };
      }),
    ],
  }));
  return {
    packages,
    workspace_members: packages.map((one) => one.id),
    workspace_root: root,
  };
}

/** A workspace of the repository's kind: a core, crates on it, leaves, and an app elsewhere. */
const TABLE = {
  "fleet-agent": [
    "crates/fleet-agent",
    "fleet-core",
    "fleet-mc",
    "fleet-proto",
    "dev:fleet-testkit",
  ],
  "fleet-core": ["crates/fleet-core"],
  "fleet-mc": ["crates/fleet-mc", "fleet-core", "dev:fleet-testkit"],
  "fleet-testkit": ["crates/fleet-testkit", "fleet-core"],
  "fleet-proto": ["crates/fleet-proto", "fleet-core", "build:fleet-build"],
  "fleet-build": ["crates/fleet-build"],
  "fleet-api-types": ["crates/fleet-api-types", "fleet-core"],
  "fleet-client": [
    "crates/fleet-client",
    "fleet-api-types",
    "dev:fleet-server",
    "dev:fleet-testkit",
  ],
  "fleet-server": [
    "crates/fleet-server",
    "fleet-api-types",
    "fleet-core",
    "fleet-proto",
    "dev:fleet-testkit",
  ],
  "fleet-fuzz": ["crates/fleet-fuzz", "fleet-agent", "fleet-server"],
  "afkfleet-desktop": ["apps/desktop/src-tauri", "fleet-client", "dev:fleet-server"],
};

const CRATES = members(metadata("C:\\path\\to\\afkfleet", "\\", TABLE));
const ALL = Object.keys(TABLE);

describe("members", () => {
  it("reads each member's name, its folder from the root and the members it depends on", () => {
    assert.deepEqual(
      CRATES.find((crate) => crate.name === "fleet-client"),
      {
        name: "fleet-client",
        dir: "crates/fleet-client",
        needs: [
          { name: "fleet-api-types", dev: false },
          { name: "fleet-server", dev: true },
          { name: "fleet-testkit", dev: true },
        ],
      },
    );
    assert.deepEqual(
      CRATES.find((crate) => crate.name === "fleet-proto").needs,
      [
        { name: "fleet-core", dev: false },
        { name: "fleet-build", dev: false },
      ],
      "a build dependency counts as a normal one",
    );
    assert.equal(
      CRATES.find((crate) => crate.name === "afkfleet-desktop").dir,
      "apps/desktop/src-tauri",
    );
  });

  it("reads cargo's paths with either separator", () => {
    assert.deepEqual(members(metadata("/path/to/afkfleet", "/", TABLE)), CRATES);
  });

  it("keeps the workspace's members alone, and no dependency from outside it", () => {
    const answer = metadata("/path/to/afkfleet", "/", TABLE);
    answer.packages.push({
      name: "serde",
      id: "registry+serde",
      manifest_path: "/home/user/.cargo/registry/src/serde/Cargo.toml",
      dependencies: [],
    });
    answer.packages[0].dependencies.push({
      name: "fleet-core",
      kind: null,
      path: "/somewhere/else/fleet-core",
    });

    assert.deepEqual(members(answer), CRATES);
  });

  it("refuses a member outside the root, the root as a member, and a name no command should hold", () => {
    const outside = metadata("/path/to/afkfleet", "/", TABLE);
    outside.packages[0].manifest_path = "/path/to/other/Cargo.toml";
    assert.throws(() => members(outside), /fleet-agent lies outside the workspace's root/);

    const root = metadata("/path/to/afkfleet", "/", TABLE);
    root.packages[0].manifest_path = "/path/to/afkfleet/Cargo.toml";
    assert.throws(() => members(root), /or is the root itself/);

    const named = metadata("/path/to/afkfleet", "/", TABLE);
    named.packages[0].name = "x; echo";
    assert.throws(() => members(named), /a member's name can't go into a command/);
  });
});

describe("owner", () => {
  it("names the crate a file lies in, and null outside every crate", () => {
    assert.equal(owner("crates/fleet-core/src/bot/transition.rs", CRATES), "fleet-core");
    assert.equal(owner("crates/fleet-server/migrations/0001_users.sql", CRATES), "fleet-server");
    assert.equal(owner("apps/desktop/src-tauri/tauri.conf.json", CRATES), "afkfleet-desktop");
    for (const file of [
      "apps/desktop/src/main.tsx",
      "docs/development.md",
      "Cargo.lock",
      "crates/fleet-core-notes.md",
      "crates/fleet-corex/src/lib.rs",
      "fuzz/fuzz_targets/chat_sender.rs",
      "spikes/toolchain-check/Cargo.toml",
    ]) {
      assert.equal(owner(file, CRATES), null, file);
    }
  });

  it("takes the deepest crate when one lies inside another's folder", () => {
    const nested = members(
      metadata("/path/to/afkfleet", "/", {
        outer: ["crates/outer"],
        inner: ["crates/outer/inner"],
      }),
    );

    assert.equal(owner("crates/outer/inner/src/lib.rs", nested), "inner");
    assert.equal(owner("crates/outer/src/lib.rs", nested), "outer");
  });
});

describe("dependents", () => {
  it("of a leaf crate are none", () => {
    assert.deepEqual(dependents(CRATES, ["fleet-fuzz"]), []);
    assert.deepEqual(dependents(CRATES, ["afkfleet-desktop"]), []);
  });

  it("of the core crate are every other crate", () => {
    assert.deepEqual(
      dependents(CRATES, ["fleet-core"]),
      ALL.filter((name) => name !== "fleet-core" && name !== "fleet-build"),
    );
  });

  it("are reached through others, and through a build dependency", () => {
    assert.deepEqual(dependents(CRATES, ["fleet-mc"]), ["fleet-agent", "fleet-fuzz"]);
    assert.deepEqual(dependents(CRATES, ["fleet-build"]), [
      "fleet-agent",
      "fleet-proto",
      "fleet-client",
      "fleet-server",
      "fleet-fuzz",
      "afkfleet-desktop",
    ]);
  });

  // fleet-client's tests use fleet-server, so they are checked; the desktop crate builds on
  // fleet-client's library, which a change to fleet-server doesn't reach, but its own tests
  // use fleet-server too.
  it("reach a crate whose tests alone depend on one of them", () => {
    assert.deepEqual(dependents(CRATES, ["fleet-server"]), [
      "fleet-client",
      "fleet-fuzz",
      "afkfleet-desktop",
    ]);
  });

  it("stop at a crate whose tests alone depend on one: what builds on it isn't reached", () => {
    const chain = members(
      metadata("/path/to/afkfleet", "/", {
        kit: ["crates/kit"],
        user: ["crates/user", "dev:kit"],
        app: ["crates/app", "user"],
        "app-tests": ["crates/app-tests", "dev:app"],
      }),
    );

    assert.deepEqual(dependents(chain, ["kit"]), ["user"]);
    assert.deepEqual(dependents(chain, ["user"]), ["app", "app-tests"]);
  });

  it("of several crates leave those crates out", () => {
    assert.deepEqual(dependents(CRATES, ["fleet-agent", "fleet-mc"]), ["fleet-fuzz"]);
  });
});

describe("plan", () => {
  it("for a changed leaf crate checks that crate alone", () => {
    const planned = plan(["crates/fleet-fuzz/src/lib.rs"], CRATES);

    assert.deepEqual(planned, {
      files: 1,
      changed: ["fleet-fuzz"],
      reached: [],
      every: [],
      crates: ["fleet-fuzz"],
      excluded: [],
      outside: 0,
      frontend: false,
      keeper: false,
    });
    assert.equal(selection(planned), "-p fleet-fuzz");
  });

  it("for a changed core crate checks every crate that builds or tests on it", () => {
    const planned = plan(["crates/fleet-core/src/lib.rs", "crates/fleet-core/Cargo.toml"], CRATES);

    assert.deepEqual(planned.changed, ["fleet-core"]);
    assert.deepEqual(planned.every, [], "a crate's own manifest is that crate's file");
    assert.deepEqual(
      planned.crates,
      ALL.filter((name) => name !== "fleet-build"),
    );
    assert.equal(
      selection(planned),
      "-p fleet-agent -p fleet-core -p fleet-mc -p fleet-testkit -p fleet-proto -p fleet-api-types -p fleet-client -p fleet-server -p fleet-fuzz -p afkfleet-desktop",
    );
  });

  it("for a changed file outside every crate checks no crate", () => {
    for (const file of [
      "docs/development.md",
      "scripts/quick.mjs",
      ".github/workflows/ci.yml",
      "justfile",
      "deploy/compose.yaml",
      "fuzz/Cargo.lock",
      "spikes/toolchain-check/Cargo.toml",
    ]) {
      const planned = plan([file], CRATES);

      assert.deepEqual(planned.crates, [], file);
      assert.deepEqual(
        [planned.files, planned.outside, planned.frontend, planned.every],
        [1, 1, false, []],
        file,
      );
      assert.equal(selection(planned), "", file);
    }
  });

  it("for a changed file of the frontend checks no crate and asks for the frontend's check", () => {
    for (const file of [
      "packages/ui/src/App.tsx",
      "apps/desktop/src/main.tsx",
      "apps/desktop/package.json",
      "package.json",
      "pnpm-lock.yaml",
      "pnpm-workspace.yaml",
      "tsconfig.base.json",
      "biome.json",
      "patches/some-package.patch",
    ]) {
      const planned = plan([file], CRATES);

      assert.deepEqual([planned.crates, planned.frontend], [[], true], file);
    }
    const crate = plan(["apps/desktop/src-tauri/src/lib.rs"], CRATES);
    assert.deepEqual([crate.crates, crate.frontend], [["afkfleet-desktop"], false]);
  });

  it("for a changed manifest, lockfile, toolchain or lint, deny or nextest file checks every crate", () => {
    assert.deepEqual(EVERY_CRATE, [
      "Cargo.toml",
      "Cargo.lock",
      "rust-toolchain.toml",
      "clippy.toml",
      "deny.toml",
      ".config/nextest.toml",
      ".cargo/config.toml",
    ]);
    for (const file of EVERY_CRATE) {
      const planned = plan([file, "docs/development.md"], CRATES);

      assert.deepEqual(planned.every, [file]);
      assert.deepEqual(planned.crates, ALL, file);
      assert.deepEqual(planned.changed, [], file);
      assert.deepEqual(planned.reached, ALL, file);
      assert.equal(selection(planned), "--workspace", file);
    }
  });

  it("for nothing changed checks nothing", () => {
    const planned = plan([], CRATES);

    assert.deepEqual(planned, {
      files: 0,
      changed: [],
      reached: [],
      every: [],
      crates: [],
      excluded: [],
      outside: 0,
      frontend: false,
      keeper: false,
    });
    assert.deepEqual(steps(planned), []);
  });

  it("leaves an excluded crate out, as the workspace-wide recipes do on Linux", () => {
    const exclude = ["afkfleet-desktop"];
    const reached = plan(["crates/fleet-client/src/lib.rs"], CRATES, { exclude });
    assert.deepEqual(reached.crates, ["fleet-client"]);
    assert.deepEqual(reached.excluded, ["afkfleet-desktop"]);
    assert.equal(selection(reached, exclude), "-p fleet-client");

    const own = plan(["apps/desktop/src-tauri/src/lib.rs"], CRATES, { exclude });
    assert.deepEqual([own.crates, own.excluded], [[], ["afkfleet-desktop"]]);

    const every = plan(["Cargo.lock"], CRATES, { exclude });
    assert.deepEqual(
      every.crates,
      ALL.filter((name) => name !== "afkfleet-desktop"),
    );
    assert.equal(selection(every, exclude), "--workspace --exclude afkfleet-desktop");
  });

  it("counts a deleted, a moved and an untracked file as any other", () => {
    // main() asks git for names without rename detection, so a move names both paths.
    const planned = plan(
      ["crates/fleet-mc/src/gone.rs", "crates/fleet-proto/src/arrived.rs", "notes.txt"],
      CRATES,
    );

    assert.deepEqual(planned.changed, ["fleet-mc", "fleet-proto"]);
    assert.equal(planned.outside, 1);
  });
});

describe("steps", () => {
  const lines = (planned, options) => steps(planned, options).map((step) => step.line);

  it("format with fmt's own lines, then biome, the scripts' tests, clippy and the tests", () => {
    const planned = plan(["crates/fleet-mc/src/lib.rs"], CRATES);

    assert.deepEqual(lines(planned), [
      ...recipeBody("fmt"),
      "pnpm exec biome ci .",
      "just scripts-test",
      "cargo clippy -p fleet-agent -p fleet-mc -p fleet-fuzz --all-targets --all-features -- -D warnings",
      "cargo nextest run -p fleet-agent -p fleet-mc -p fleet-fuzz",
    ]);
    assert.deepEqual(recipeBody("fmt"), [
      "cargo fmt --all",
      "cargo fmt --manifest-path translator/keeper/Cargo.toml",
      "pnpm exec biome format --write .",
    ]);
  });

  it("run no cargo check when no crate changed, and the frontend's check for the frontend", () => {
    assert.deepEqual(lines(plan(["scripts/quick.mjs"], CRATES)), [
      ...recipeBody("fmt"),
      "pnpm exec biome ci .",
      "just scripts-test",
    ]);
    assert.deepEqual(lines(plan(["packages/ui/src/App.tsx"], CRATES)), [
      ...recipeBody("fmt"),
      "just ui-check",
      "just scripts-test",
    ]);
    assert.equal(recipeBody("ui-check")[0], "pnpm exec biome ci .", "ui-check runs biome itself");
  });

  // The keeper is a crate beside the workspace: no `-p` reaches it, its own recipe does.
  it("run the keeper's own check when the translator's keeper changed, and only then", () => {
    const keeper = plan(["translator/keeper/src/main.rs"], CRATES);

    assert.deepEqual([keeper.crates, keeper.keeper, keeper.outside], [[], true, 1]);
    assert.deepEqual(lines(keeper), [
      ...recipeBody("fmt"),
      "pnpm exec biome ci .",
      "just scripts-test",
      "just translator-check",
    ]);
    assert.equal(
      lines(plan(["crates/fleet-mc/src/lib.rs"], CRATES))
        .at(-1)
        .startsWith("cargo"),
      true,
    );
    for (const file of [
      "translator/plugin/viaproxy.yml",
      "translator/README.md",
      "translatorx/keeper/a",
    ]) {
      assert.equal(plan([file], CRATES).keeper, false, file);
    }
    assert.ok(
      recipeBody("translator-check").every((line) => line.includes("translator/keeper/Cargo.toml")),
    );
    const other = {
      justfile: readJustfile().replace("translator-check:", "translator-check:\n    just x"),
    };
    assert.throws(() => steps(keeper, other), /the translator-check recipe changed its shape/);
  });

  // What `just check` runs for the whole workspace, quick runs for the crates it picked: the
  // same flags and the same nextest profile, the default one, with no flag of its own.
  it("check every crate with the very lines of `just clippy` and `just test`", () => {
    for (const exclude of [[], ["afkfleet-desktop"]]) {
      const filled = exclude.length === 0 ? "" : "--exclude afkfleet-desktop";
      const whole = lines(plan(["Cargo.lock"], CRATES, { exclude }), { exclude });
      const spaces = (line) => line.replaceAll(/ +/g, " ");

      assert.deepEqual(whole.slice(-2), [
        spaces(recipeBody("clippy")[0].replace("{{ linux_exclude }}", filled)),
        spaces(`cargo nextest run --workspace ${filled}`).trim(),
      ]);
    }
    assert.deepEqual(recipeBody("test"), [
      'cargo nextest run {{ if crate == "" { "--workspace " + linux_exclude } else { "-p " + crate } }}',
    ]);
  });

  it("stop with the recipe's name when a recipe they read changed its shape", () => {
    const planned = plan(["crates/fleet-mc/src/lib.rs"], CRATES);
    const justfile = readJustfile();
    const changed = (from, to) => {
      assert.ok(justfile.includes(from), from);
      return { justfile: justfile.replace(from, to) };
    };

    assert.throws(
      () => steps(planned, changed("cargo clippy --workspace {{ linux_exclude }}", "cargo clippy")),
      /the clippy recipe changed its shape/,
    );
    assert.throws(
      () =>
        steps(
          planned,
          changed(
            "    cargo nextest run {{ if crate",
            "    cargo nextest run --retries 2 {{ if crate",
          ),
        ),
      /the test recipe changed its shape/,
    );
    assert.throws(
      () => steps(planned, changed("    pnpm exec biome ci .", "    pnpm exec biome lint .")),
      /the ui-check recipe changed its shape/,
    );
    assert.throws(
      () => steps(planned, changed("    cargo fmt --all\n", "    cargo fmt {{ all }}\n")),
      /the fmt recipe changed its shape/,
    );
  });
});

describe("the quick recipe", () => {
  it("is the script alone, given the crate Linux leaves out and the caller's arguments", () => {
    assert.deepEqual(recipeBody("quick"), [
      "node scripts/quick.mjs {{ linux_exclude }} {{ args }}",
    ]);
    assert.deepEqual(recipeParameters("quick"), { args: null });
    assert.match(
      readJustfile(),
      /^linux_exclude := if os\(\) == "linux" \{ "--exclude " \+ desktop \} else \{ "" \}$/m,
    );
  });
});

describe("parseArgs", () => {
  it("reads any number of excluded crates and --plan", () => {
    assert.deepEqual(parseArgs([]), { exclude: [], plan: false });
    assert.deepEqual(parseArgs(["--exclude", "afkfleet-desktop", "--plan"]), {
      exclude: ["afkfleet-desktop"],
      plan: true,
    });
    assert.deepEqual(parseArgs(["--exclude", "a", "--exclude", "b_c"]).exclude, ["a", "b_c"]);
  });

  it("refuses anything else, and an exclude without a crate's name", () => {
    for (const argv of [["--dry-run"], ["fleet-core"], ["--exclude"], ["--exclude", "a b"]]) {
      assert.throws(() => parseArgs(argv), /usage: node scripts\/quick\.mjs/, argv.join(" "));
    }
  });
});

describe("names", () => {
  it("reads git's NUL-separated names, spaces and all", () => {
    assert.deepEqual(names("docs/a b.md\0crates/fleet-core/src/lib.rs\0"), [
      "docs/a b.md",
      "crates/fleet-core/src/lib.rs",
    ]);
    assert.deepEqual(names(""), []);
  });
});

describe("describe", () => {
  it("says what changed, which crates that reaches and which are checked", () => {
    assert.deepEqual(words(plan([], CRATES), "0123abcd"), [
      "nothing changed against origin/main (since 0123abcd): nothing to check",
    ]);
    assert.deepEqual(words(plan(["docs/a.md"], CRATES), "0123abcd"), [
      "1 file changed against origin/main (since 0123abcd), 1 outside every crate",
      "no crate changed: no clippy, no Rust tests",
    ]);
    assert.deepEqual(words(plan(["crates/fleet-mc/src/lib.rs", "docs/a.md"], CRATES), "0123abcd"), [
      "2 files changed against origin/main (since 0123abcd), 1 outside every crate",
      "crates that changed: fleet-mc",
      "crates that depend on them: fleet-agent, fleet-fuzz",
      "crates: fleet-agent fleet-mc fleet-fuzz",
    ]);
    assert.deepEqual(words(plan(["crates/fleet-fuzz/src/lib.rs"], CRATES), "0123abcd").slice(1), [
      "crates that changed: fleet-fuzz",
      "no other crate depends on them",
      "crates: fleet-fuzz",
    ]);
    const every = plan(["Cargo.lock"], CRATES, { exclude: ["afkfleet-desktop"] });
    assert.deepEqual(words(every, "0123abcd").slice(1, 3), [
      "every crate, because of Cargo.lock",
      "left out on this platform: afkfleet-desktop",
    ]);
  });
});

describe("took", () => {
  it("writes seconds, and minutes from one on", () => {
    assert.deepEqual([400, 59_400, 60_000, 185_300].map(took), [
      "0 s",
      "59 s",
      "1 min 0 s",
      "3 min 5 s",
    ]);
  });
});

// CI's frontend job, which runs these tests, installs no Rust toolchain: there the graph's
// reading is held by the made-up answers above alone.
describe("this workspace", {
  skip: process.env.CI !== undefined && "needs the Rust toolchain",
}, () => {
  it("is read from cargo's own answer: the core reaches the binaries, and a leaf none", () => {
    const ran = spawnSync("cargo", METADATA_ARGS, {
      cwd: ROOT,
      encoding: "utf8",
      maxBuffer: 64 * 1024 * 1024,
    });
    assert.equal(ran.status, 0, ran.stderr);
    const crates = members(JSON.parse(ran.stdout));
    const all = crates.map((crate) => crate.name);

    assert.ok(all.length >= 14, `only ${all.length} members`);
    assert.equal(owner("apps/desktop/src-tauri/src/lib.rs", crates), "afkfleet-desktop");
    assert.equal(owner("crates/fleet-core/src/lib.rs", crates), "fleet-core");
    const core = plan(["crates/fleet-core/src/lib.rs"], crates).crates;
    for (const name of ["fleet-core", "fleet-server", "fleet-agent", "afkfleet-desktop"]) {
      assert.ok(core.includes(name), `a change to fleet-core doesn't reach ${name}`);
    }
    // fleet-integration holds tests alone: nothing builds on it.
    assert.deepEqual(plan(["crates/fleet-integration/tests/integration/main.rs"], crates).crates, [
      "fleet-integration",
    ]);
  });
});
