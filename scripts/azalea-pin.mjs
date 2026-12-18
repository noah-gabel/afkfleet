// One azalea everywhere (Plan.md P17.3, P17.4, ADR-0055, Z2): the workspace, the fuzz crate
// and spikes/toolchain-check name and lock the same exact commit of azalea's own repository,
// by `git` and `rev` (never a branch or a tag) with an exact version, and nothing else in
// any of their lockfiles comes from git. `just scripts-test` runs it.
import { readFileSync } from "node:fs";

/** azalea's own repository: never a fork (ADR-0055). */
export const AZALEA_GIT = "https://github.com/azalea-rs/azalea";

/** The manifests that pin azalea, and the lockfiles that hold it. */
export const MANIFESTS = ["Cargo.toml", "spikes/toolchain-check/Cargo.toml"];
export const LOCKFILES = ["Cargo.lock", "fuzz/Cargo.lock", "spikes/toolchain-check/Cargo.lock"];

/** The packages of a Cargo.lock: name, version and source (none for a path). */
export function packages(lock) {
  return lock
    .split(/^\[\[package\]\]$/m)
    .slice(1)
    .map((block) => {
      const field = (key) => block.match(new RegExp(`^${key} = "([^"]*)"$`, "m"))?.[1];
      return { name: field("name"), version: field("version"), source: field("source") };
    });
}

/**
 * The azalea crates a manifest depends on, one line each: the git repository and the rev
 * it names, its version requirement, the branch or tag it names (`spec`), and whether it
 * names a path or another registry too.
 */
export function requirements(manifest) {
  return [...manifest.matchAll(/^(azalea[\w-]*)\s*=\s*(.+)$/gm)].map(([, name, value]) => {
    const field = (key) => value.match(new RegExp(`\\b${key}\\s*=\\s*"([^"]*)"`))?.[1];
    return {
      name,
      git: field("git"),
      rev: field("rev"),
      version: value.match(/^"([^"]*)"/)?.[1] ?? field("version"),
      spec: ["branch", "tag"].filter((key) => field(key) !== undefined),
      elsewhere: /\b(path|registry)\s*=/.test(value),
    };
  });
}

/** The source cargo locks for a dependency on azalea's repository at `rev`. */
function pinned(rev) {
  return `git+${AZALEA_GIT}?rev=${rev}#${rev}`;
}

/** What's wrong with one azalea dependency of the manifest at `path`, against `pin`. */
function requirementProblems(path, { name, git, rev, version, spec, elsewhere }, pin) {
  const found = [];
  if (git !== AZALEA_GIT) {
    found.push(`${path}: ${name} isn't named by git from ${AZALEA_GIT}`);
  }
  if (elsewhere) {
    found.push(`${path}: ${name} names a path or a registry`);
  }
  for (const key of spec) {
    found.push(`${path}: ${name} names a ${key}: only rev may pin it`);
  }
  if (git === AZALEA_GIT) {
    if (rev === undefined) {
      found.push(`${path}: ${name} names no rev`);
    } else if (!/^[0-9a-f]{40}$/.test(rev)) {
      found.push(`${path}: ${name} rev = "${rev}" isn't a full commit (40 hex digits)`);
    } else if (pin.rev === undefined) {
      pin.rev = rev;
    } else if (rev !== pin.rev) {
      found.push(`${path}: ${name} rev = "${rev}" differs from ${pin.rev}`);
    }
  }
  const exact = version?.match(/^=(\d+\.\d+\.\d+)$/)?.[1];
  if (version === undefined) {
    found.push(`${path}: ${name} names no version`);
  } else if (exact === undefined) {
    found.push(`${path}: ${name} version = "${version}" isn't an exact pin (=x.y.z)`);
  } else if (pin.version === undefined) {
    pin.version = exact;
  } else if (exact !== pin.version) {
    found.push(`${path}: ${name} version = "=${exact}" differs from =${pin.version}`);
  }
  return found;
}

/**
 * What's wrong with the pins in `manifests` and `lockfiles` (path to text), one line
 * each; empty when nothing is.
 */
export function problems(manifests, lockfiles) {
  const found = [];
  const pin = { rev: undefined, version: undefined };
  for (const [path, text] of Object.entries(manifests)) {
    const named = requirements(text);
    if (named.length === 0) {
      found.push(`${path}: names no azalea`);
    }
    for (const requirement of named) {
      found.push(...requirementProblems(path, requirement, pin));
    }
  }
  for (const [path, text] of Object.entries(lockfiles)) {
    const locked = packages(text);
    if (!locked.some(({ name }) => name === "azalea")) {
      found.push(`${path}: holds no azalea`);
    }
    for (const { name, version, source } of locked) {
      if (!/^azalea(-|$)/.test(name)) {
        if (source?.startsWith("git+")) {
          found.push(`${path}: ${name} ${version} comes from git`);
        }
        continue;
      }
      if (pin.rev !== undefined && source !== pinned(pin.rev)) {
        found.push(
          `${path}: ${name} ${version} comes from ${source ?? "a path"}, not ${pinned(pin.rev)}`,
        );
      }
      if (pin.version !== undefined && version.split("+")[0] !== pin.version) {
        found.push(`${path}: ${name} ${version} isn't the pinned ${pin.version}`);
      }
    }
  }
  return found;
}

/** Reads the repository's own files, from its root. */
export function repository() {
  const read = (paths) =>
    Object.fromEntries(paths.map((path) => [path, readFileSync(path, "utf8")]));
  return [read(MANIFESTS), read(LOCKFILES)];
}
