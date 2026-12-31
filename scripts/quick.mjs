// The fast check while you work: `just quick`. CI and `just check` do the rest.
//
//   node scripts/quick.mjs [--exclude <crate>]... [--plan]
//
// It looks at what changed against origin/main (from its merge base with HEAD: committed, staged
// and unstaged changes, and untracked files) and runs only what that reaches:
//
//   1. format: `just fmt`'s own lines.
//   2. biome over the repository; `just ui-check` in its place (biome, the typecheck and Vitest)
//      when packages/, the desktop app's frontend or a root frontend file changed.
//   3. the scripts/ tests: they take seconds and hold the docs, the workflows, the justfile and
//      the deploy files to each other.
//   4. clippy and nextest for the workspace crates that changed and for every crate that depends
//      on one of them, with `just clippy`'s flags and `just test`'s profile, so green here means
//      for those crates what it means in `just check`.
//   5. `just translator-check` when the translator's keeper changed: a crate beside the
//      workspace, which cargo's graph of the workspace doesn't hold.
//
// Which crate a file belongs to and who depends on whom come from `cargo metadata` (offline, the
// workspace's members alone), never from a list here. A crate that changed reaches the crates
// that depend on it through normal and build dependencies, and those reach theirs; a
// dev-dependency reaches the dependent's own tests and goes no further. A change to a file every
// build reads (EVERY_CRATE) means every crate, as `--workspace`. A crate named by `--exclude` is
// left out: the justfile passes the desktop crate on Linux, as every workspace-wide recipe does.
//
// Nothing changed, nothing runs. `--plan` prints the crates and the commands and runs nothing.
// Each step's line is read from the justfile's own recipes at every run; a recipe that changed
// shape stops the run and says so. The run stops at the first step that fails, with exit 1; 2
// when there's nothing to go by (no origin/main, cargo or git failing).
// Tests: scripts/quick.test.mjs.
import { spawnSync } from "node:child_process";
import path from "node:path";
import process from "node:process";
import { fileURLToPath, pathToFileURL } from "node:url";

import { readJustfile, recipeBody } from "./justfile.mjs";

/** The repository's root, which is the workspace's. */
const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

/** The branch a change is measured against. */
export const BASE = "origin/main";

/** The files every crate's build, lints or tests read: a change to one means every crate. */
export const EVERY_CRATE = [
  "Cargo.toml",
  "Cargo.lock",
  "rust-toolchain.toml",
  "clippy.toml",
  "deny.toml",
  ".config/nextest.toml",
  ".cargo/config.toml",
];

/** The root files the frontend's packages are installed and checked from. */
const FRONTEND_FILES = [
  "package.json",
  "pnpm-lock.yaml",
  "pnpm-workspace.yaml",
  "tsconfig.base.json",
  "biome.json",
];

/** What a crate's name may hold: it goes into a command line. */
const CRATE_NAME = /^[A-Za-z0-9_-]+$/;

/** `cargo metadata`'s arguments: the members alone, with no network and no resolve. */
export const METADATA_ARGS = ["metadata", "--format-version", "1", "--no-deps", "--offline"];

/** The `test` recipe's line, which the tests' step follows. */
const TEST_LINE =
  'cargo nextest run {{ if crate == "" { "--workspace " + linux_exclude } else { "-p " + crate } }}';

/** A path as git writes it: forward slashes, no trailing one. */
function slashes(file) {
  return file.replaceAll("\\", "/").replace(/\/+$/, "");
}

/**
 * The workspace's members from `cargo metadata`'s answer, in its order: each one's name, its
 * folder from the root (`crates/fleet-core`) and the members it depends on, each with whether
 * only its tests do (`dev`). Throws on a member outside the root or with a name no command line
 * should hold.
 */
export function members(metadata) {
  const root = slashes(metadata.workspace_root);
  const ids = new Set(metadata.workspace_members);
  const found = metadata.packages
    .filter((one) => ids.has(one.id))
    .map((one) => {
      const folder = slashes(one.manifest_path).replace(/\/Cargo\.toml$/, "");
      if (!CRATE_NAME.test(one.name)) {
        throw new Error(`a member's name can't go into a command: ${one.name}`);
      }
      if (!folder.startsWith(`${root}/`)) {
        throw new Error(`${one.name} lies outside the workspace's root, or is the root itself`);
      }
      return { name: one.name, folder, dir: folder.slice(root.length + 1), raw: one.dependencies };
    });
  const byFolder = new Map(found.map((one) => [one.folder, one.name]));
  return found.map(({ name, dir, raw }) => ({
    name,
    dir,
    needs: raw
      .filter((dependency) => typeof dependency.path === "string")
      .map((dependency) => ({
        name: byFolder.get(slashes(dependency.path)),
        dev: dependency.kind === "dev",
      }))
      .filter((dependency) => dependency.name !== undefined),
  }));
}

/** The member `file` belongs to, by the longest folder above it, or null outside every crate. */
export function owner(file, crates) {
  let best = null;
  for (const crate of crates) {
    if (file.startsWith(`${crate.dir}/`) && (best === null || crate.dir.length > best.dir.length)) {
      best = crate;
    }
  }
  return best?.name ?? null;
}

/**
 * The members a change to `changed` reaches besides themselves, in the workspace's order: every
 * crate that depends on one of them through normal and build dependencies, directly or through
 * others, and every crate whose tests alone depend on one of those.
 */
export function dependents(crates, changed) {
  const built = new Set(changed);
  let grew = true;
  while (grew) {
    grew = false;
    for (const crate of crates) {
      if (!built.has(crate.name) && crate.needs.some((need) => !need.dev && built.has(need.name))) {
        built.add(crate.name);
        grew = true;
      }
    }
  }
  return crates
    .filter(
      (crate) =>
        !changed.includes(crate.name) &&
        (built.has(crate.name) || crate.needs.some((need) => built.has(need.name))),
    )
    .map((crate) => crate.name);
}

/** Whether `file` is the frontend's: its packages, the desktop app outside its crate, a root file. */
function isFrontend(file) {
  return (
    file.startsWith("packages/") ||
    file.startsWith("patches/") ||
    (file.startsWith("apps/desktop/") && !file.startsWith("apps/desktop/src-tauri/")) ||
    FRONTEND_FILES.includes(file)
  );
}

/** The translator's keeper, a crate of its own beside the workspace (ADR-0067). */
const KEEPER = "translator/keeper/";

/**
 * What the changed `files` (paths from the root, as git names them) ask for, given the
 * workspace's `crates`:
 * - `files`: how many changed;
 * - `changed`: the crates that hold one, and `reached`: the crates that depend on those;
 * - `every`: the changed files that mean every crate (then `changed` and `reached` are all);
 * - `crates`: the ones to check, without `exclude`'s, and `excluded`: the ones left out by it;
 * - `outside`: how many files lie outside every crate, `frontend`: whether one is the
 *   frontend's, and `keeper`: whether one is the translator's keeper's.
 */
export function plan(files, crates, { exclude = [] } = {}) {
  const every = files.filter((file) => EVERY_CRATE.includes(file));
  const owners = files.map((file) => owner(file, crates));
  const all = crates.map((crate) => crate.name);
  const changed = all.filter((name) => owners.includes(name));
  const reached = every.length > 0 ? all.filter((name) => !changed.includes(name)) : null;
  const wanted = [...changed, ...(reached ?? dependents(crates, changed))];
  return {
    files: files.length,
    changed,
    reached: reached ?? dependents(crates, changed),
    every,
    crates: all.filter((name) => wanted.includes(name) && !exclude.includes(name)),
    excluded: all.filter((name) => wanted.includes(name) && exclude.includes(name)),
    outside: owners.filter((name) => name === null).length,
    frontend: files.some(isFrontend),
    keeper: files.some((file) => file.startsWith(KEEPER)),
  };
}

/** Cargo's package selection for a plan: the whole workspace as the recipes name it, or `-p`s. */
export function selection(planned, exclude = []) {
  if (planned.every.length > 0) {
    return ["--workspace", ...exclude.map((name) => `--exclude ${name}`)].join(" ");
  }
  return planned.crates.map((name) => `-p ${name}`).join(" ");
}

/** A recipe's line that holds nothing of just's to fill in, as the shell takes it. */
function plain(recipe, line) {
  if (line === undefined || line.includes("{{")) {
    throw new Error(`the ${recipe} recipe changed its shape: scripts/quick.mjs must follow it`);
  }
  return line;
}

/**
 * The steps a plan runs, in order, each with its name and its command line, read from the
 * recipes of `justfile`: none when nothing changed. Throws when a recipe no longer has the shape
 * a line is taken from.
 */
export function steps(planned, { exclude = [], justfile = readJustfile() } = {}) {
  if (planned.files === 0) {
    return [];
  }
  const list = recipeBody("fmt", justfile).map((line) => ({
    name: `format (${line.split(" ")[0]})`,
    line: plain("fmt", line),
  }));
  const [biome] = recipeBody("ui-check", justfile);
  if (biome === undefined || !/^pnpm exec biome ci \.$/.test(biome)) {
    throw new Error("the ui-check recipe changed its shape: scripts/quick.mjs must follow it");
  }
  list.push(
    planned.frontend
      ? { name: "the frontend's check", line: "just ui-check" }
      : { name: "biome", line: biome },
  );
  plain("scripts-test", recipeBody("scripts-test", justfile)[0]);
  list.push({ name: "the scripts' tests", line: "just scripts-test" });
  if (planned.crates.length > 0) {
    const chosen = selection(planned, exclude);
    const [clippy, ...more] = recipeBody("clippy", justfile);
    const whole = "--workspace {{ linux_exclude }}";
    if (clippy === undefined || more.length > 0 || clippy.split(whole).length !== 2) {
      throw new Error("the clippy recipe changed its shape: scripts/quick.mjs must follow it");
    }
    list.push({ name: "clippy", line: plain("clippy", clippy.replace(whole, chosen)) });
    if (recipeBody("test", justfile).join("\n") !== TEST_LINE) {
      throw new Error("the test recipe changed its shape: scripts/quick.mjs must follow it");
    }
    list.push({ name: "the tests", line: `cargo nextest run ${chosen}` });
  }
  if (planned.keeper) {
    const keeper = recipeBody("translator-check", justfile);
    if (keeper.length === 0 || !keeper.every((line) => line.includes(`${KEEPER}Cargo.toml`))) {
      throw new Error(
        "the translator-check recipe changed its shape: scripts/quick.mjs must follow it",
      );
    }
    list.push({ name: "the translator's keeper", line: "just translator-check" });
  }
  return list;
}

/** The names in git's `-z` output: NUL-separated, with nothing quoted. */
export function names(output) {
  return output.split("\0").filter((name) => name !== "");
}

/** The lines that say what a plan found, for a person. */
export function describe(planned, base) {
  if (planned.files === 0) {
    return [`nothing changed against ${BASE} (since ${base}): nothing to check`];
  }
  const count = (n, one) => `${n} ${one}${n === 1 ? "" : "s"}`;
  const lines = [
    `${count(planned.files, "file")} changed against ${BASE} (since ${base}), ${planned.outside} outside every crate`,
  ];
  if (planned.every.length > 0) {
    lines.push(`every crate, because of ${planned.every.join(", ")}`);
  } else if (planned.changed.length === 0) {
    lines.push("no crate changed: no clippy, no Rust tests");
  } else {
    lines.push(`crates that changed: ${planned.changed.join(", ")}`);
    lines.push(
      planned.reached.length === 0
        ? "no other crate depends on them"
        : `crates that depend on them: ${planned.reached.join(", ")}`,
    );
  }
  if (planned.excluded.length > 0) {
    lines.push(`left out on this platform: ${planned.excluded.join(", ")}`);
  }
  if (planned.crates.length > 0) {
    lines.push(`crates: ${planned.crates.join(" ")}`);
  }
  return lines;
}

/** `--exclude <crate>` (any number) and `--plan`; throws on anything else. */
export function parseArgs(argv) {
  const parsed = { exclude: [], plan: false };
  for (let at = 0; at < argv.length; at += 1) {
    if (argv[at] === "--plan") {
      parsed.plan = true;
    } else if (argv[at] === "--exclude" && CRATE_NAME.test(argv[at + 1] ?? "")) {
      at += 1;
      parsed.exclude.push(argv[at]);
    } else {
      throw new Error(
        `usage: node scripts/quick.mjs [--exclude <crate>]... [--plan] (got ${argv[at]})`,
      );
    }
  }
  return parsed;
}

/** A duration for a person: `7 s`, `3 min 5 s`. */
export function took(ms) {
  const seconds = Math.round(ms / 1000);
  return seconds < 60 ? `${seconds} s` : `${Math.floor(seconds / 60)} min ${seconds % 60} s`;
}

/** The stdout of a command that must succeed, or an Error with its own words. */
function read(command, args) {
  const ran = spawnSync(command, args, {
    cwd: ROOT,
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
  });
  if (ran.error !== undefined || ran.status !== 0) {
    const why = ran.error?.message ?? (ran.stderr.trim() || `exit code ${ran.status}`);
    throw new Error(`${command} ${args.join(" ")} failed: ${why}`);
  }
  return ran.stdout;
}

/** The files that differ from the merge base with origin/main, and that base, shortened. */
function changedFiles() {
  let base;
  try {
    base = read("git", ["merge-base", BASE, "HEAD"]).trim();
  } catch (error) {
    throw new Error(
      `${error.message}\nquick measures against ${BASE}: fetch it first (git fetch origin main)`,
    );
  }
  const tracked = names(read("git", ["diff", "--name-only", "--no-renames", "-z", base, "--"]));
  const untracked = names(read("git", ["ls-files", "--others", "--exclude-standard", "-z"]));
  return { base: base.slice(0, 8), files: [...new Set([...tracked, ...untracked])].sort() };
}

function main() {
  let parsed;
  let planned;
  let list;
  try {
    parsed = parseArgs(process.argv.slice(2));
    const { base, files } = changedFiles();
    const crates = members(JSON.parse(read("cargo", METADATA_ARGS)));
    planned = plan(files, crates, parsed);
    list = steps(planned, parsed);
    for (const line of describe(planned, base)) {
      console.log(`quick: ${line}`);
    }
  } catch (error) {
    console.error(`quick: ${error.message}`);
    return 2;
  }
  if (parsed.plan) {
    for (const step of list) {
      console.log(`quick: would run ${step.line}`);
    }
    return 0;
  }
  const started = Date.now();
  const done = [];
  for (const step of list) {
    console.log(`quick: ${step.name}: ${step.line}`);
    const from = Date.now();
    // Through the shell, as just runs the same line: pnpm is a script there on Windows. The
    // line is a recipe's own, with nothing in it but members' names, checked above.
    const ran = spawnSync(step.line, { cwd: ROOT, shell: true, stdio: "inherit" });
    done.push(`${step.name} ${took(Date.now() - from)}`);
    if (ran.error !== undefined || ran.status !== 0) {
      const why = ran.error?.message ?? `exit code ${ran.status}`;
      console.error(`quick: ${step.name} FAILED (${why}) after ${took(Date.now() - started)}`);
      return 1;
    }
  }
  if (list.length > 0) {
    console.log(`quick: green in ${took(Date.now() - started)} (${done.join(", ")})`);
    console.log("quick: CI and `just check` do the rest: docs, doctests, the generated files,");
    console.log("quick: the crates this change doesn't reach, e2e, coverage, deny, slow tests.");
  }
  return 0;
}

if (process.argv[1] !== undefined && import.meta.url === pathToFileURL(process.argv[1]).href) {
  process.exitCode = main();
}
