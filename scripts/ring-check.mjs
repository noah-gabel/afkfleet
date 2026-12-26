// Checks that `ring` is only in the builds that contain fleet-mc.
//
//   node scripts/ring-check.mjs
//
// aws-lc-rs is the only rustls provider we install, and `deny.toml` bans `ring`. azalea
// brings `ring` all the same, as a feature of the rustls everything shares, so the ban
// has an exception (ADR-0064). cargo-deny can only name the crates that depend on `ring`
// directly, which are rustls and rustls-webpki, so its exception holds for every member.
// This check says what the exception can't: a member that doesn't link fleet-mc is built
// without `ring`, and neither the server nor the desktop app ever links fleet-mc.
//
// Cargo answers it, one member at a time, as each is built: `cargo tree --package` puts
// together the features that member's own build turns on, on every platform deny.toml
// names, through normal and build dependencies. A build of the whole workspace, as the
// tests are, does give the server's rustls the `ring` feature; what's shipped is built
// one package at a time (the tests hold the Dockerfiles to it).
//
// Exits with 1 at a member that holds `ring`, at a line of cargo's it can't read, and
// when `ring` is gone from fleet-mc's own builds: the exception is then too wide. Run by
// `just deny`, which needs Rust; the frontend CI job that runs `just scripts-test` has
// none, so the tests hand the check a cargo of their own.
// Tests: scripts/ring-check.test.mjs.
import { spawnSync } from "node:child_process";
import process from "node:process";
import { pathToFileURL } from "node:url";

import { parseTree } from "./testkit-check.mjs";

/** The provider that must stay out. */
const RING = "ring";

/** The one member azalea comes in through, and `ring` with it. */
const HOLDER = "fleet-mc";

const DESKTOP = "afkfleet-desktop";

/** The members that must never hold `ring`, not even by linking fleet-mc. */
const NEVER = [DESKTOP, "fleet-server"];

const WINDOWS = "x86_64-pc-windows-msvc";

/** deny.toml's targets. The desktop app ships for Windows alone (ADR-0017). */
const TARGETS = [WINDOWS, "x86_64-unknown-linux-gnu", "aarch64-unknown-linux-gnu"];

/** The `cargo metadata` arguments: the members, and what each one names. */
const METADATA_ARGS = ["metadata", "--locked", "--no-deps", "--format-version", "1"];

/** The platforms `member` is built for. */
export function targetsFor(member) {
  return member === DESKTOP ? [WINDOWS] : TARGETS;
}

/**
 * The `cargo tree` arguments: everything `member`'s own build contains, with every
 * feature it has. `tauri build` adds one of tauri's to the desktop app. Never coloured:
 * CI sets `CARGO_TERM_COLOR=always`, and a coloured line is one the check can't read.
 */
export function treeArgs(member) {
  return [
    "tree",
    "--locked",
    "--color",
    "never",
    "--package",
    member,
    "--all-features",
    ...(member === DESKTOP ? ["--features", "tauri/custom-protocol"] : []),
    "--edges",
    "normal,build",
    ...targetsFor(member).flatMap((target) => ["--target", target]),
    "--prefix",
    "none",
    "--format",
    "{p}",
  ];
}

/** The workspace's members in `cargo metadata`'s output. */
function members(metadata) {
  const ids = new Set(metadata.workspace_members);
  return metadata.packages.filter(({ id }) => ids.has(id));
}

/**
 * The members whose builds may hold `ring`, sorted: fleet-mc, and every member that
 * reaches it through a normal or build dependency.
 */
export function holders(metadata) {
  const found = new Set([HOLDER]);
  const all = members(metadata);
  for (let before = 0; before !== found.size; ) {
    before = found.size;
    for (const { name, dependencies } of all) {
      if (dependencies.some((named) => named.kind !== "dev" && found.has(named.name))) {
        found.add(name);
      }
    }
  }
  return [...found].sort();
}

/** The packages in `cargo tree`'s output for `member`, and one message per problem with it. */
function readTree(member, output) {
  const { packages, problems } = parseTree(output);
  return {
    packages,
    problems: [
      ...problems.map((problem) => `${member}: ${problem}`),
      ...(packages.includes(member)
        ? []
        : [`cargo tree didn't list ${member}, so the check proves nothing about it`]),
    ],
  };
}

/** Checks the tree of a member that must be without `ring`. One message per problem. */
export function checkTree(member, output) {
  const { packages, problems } = readTree(member, output);
  return packages.includes(RING)
    ? [...problems, `${RING} is in what's built for ${member}`]
    : problems;
}

/**
 * Checks the whole workspace. `cargo` runs cargo with the arguments it's given and
 * returns what it printed. Returns one message per problem.
 */
export function ringProblems(cargo) {
  const metadata = JSON.parse(cargo(METADATA_ARGS));
  const names = members(metadata)
    .map(({ name }) => name)
    .sort();
  const allowed = holders(metadata);

  const own = readTree(HOLDER, cargo(treeArgs(HOLDER)));
  return [
    ...own.problems,
    ...(own.packages.includes(RING)
      ? []
      : [
          `${RING} isn't in what's built for ${HOLDER}: take its exception out of deny.toml, and this check with it`,
        ]),
    ...NEVER.filter((name) => !names.includes(name)).map(
      (name) => `${name} is no workspace member, so the check proves nothing about it`,
    ),
    ...NEVER.filter((name) => allowed.includes(name)).map(
      (name) => `${name} depends on ${HOLDER}, whose builds hold ${RING}: it must stay without it`,
    ),
    ...names
      .filter((name) => !allowed.includes(name))
      .flatMap((name) => checkTree(name, cargo(treeArgs(name)))),
  ];
}

/** Runs cargo and returns its stdout. Throws with its stderr when it fails. */
function cargo(args) {
  const result = spawnSync("cargo", args, { encoding: "utf8" });
  if (result.error !== undefined || result.status !== 0) {
    const reason = result.error?.message ?? `exit code ${result.status}`;
    throw new Error(`cargo ${args.join(" ")} failed: ${reason}\n${result.stderr ?? ""}`);
  }
  return result.stdout;
}

function main() {
  let problems;
  try {
    problems = ringProblems(cargo);
  } catch (error) {
    problems = [error.message];
  }
  for (const problem of problems) {
    console.error(problem);
  }
  if (problems.length > 0) {
    console.error(`${RING} may only be in the builds that contain ${HOLDER} (ADR-0064)`);
    return 1;
  }
  console.log(`${RING} is only in the builds that contain ${HOLDER}`);
  return 0;
}

if (process.argv[1] !== undefined && import.meta.url === pathToFileURL(process.argv[1]).href) {
  process.exitCode = main();
}
