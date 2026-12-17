// One azalea everywhere (Plan.md P17.4, ADR-0055, Z2): the workspace, the fuzz crate and
// spikes/toolchain-check name and lock the same exact release from crates.io, and nothing
// in any of their lockfiles comes from git. `just scripts-test` runs it.
import { readFileSync } from "node:fs";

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
 * The azalea crates a manifest depends on, each with its version requirement, and
 * whether it's named by anything else too (git, a path, another registry).
 */
export function requirements(manifest) {
  return [...manifest.matchAll(/^(azalea[\w-]*)\s*=\s*(.+)$/gm)].map(([, name, value]) => ({
    name,
    version: (value.match(/^"([^"]*)"/) ?? value.match(/\bversion\s*=\s*"([^"]*)"/))?.[1],
    elsewhere: /\b(git|path|registry)\s*=/.test(value),
  }));
}

/**
 * What's wrong with the pins in `manifests` and `lockfiles` (path to text), one line
 * each; empty when nothing is.
 */
export function problems(manifests, lockfiles) {
  const found = [];
  let pin;
  for (const [path, text] of Object.entries(manifests)) {
    const named = requirements(text);
    if (named.length === 0) {
      found.push(`${path}: names no azalea`);
    }
    for (const { name, version, elsewhere } of named) {
      const exact = version?.match(/^=(\d+\.\d+\.\d+)$/)?.[1];
      if (elsewhere) {
        found.push(`${path}: ${name} comes from somewhere other than crates.io`);
      }
      if (exact === undefined) {
        found.push(`${path}: ${name} = "${version}" isn't an exact pin (=x.y.z)`);
      } else if (pin === undefined) {
        pin = exact;
      } else if (exact !== pin) {
        found.push(`${path}: ${name} = "=${exact}" differs from =${pin}`);
      }
    }
  }
  for (const [path, text] of Object.entries(lockfiles)) {
    const locked = packages(text);
    if (!locked.some(({ name }) => name === "azalea")) {
      found.push(`${path}: holds no azalea`);
    }
    for (const { name, version, source } of locked) {
      if (source?.startsWith("git+")) {
        found.push(`${path}: ${name} ${version} comes from git`);
      }
      if (pin !== undefined && /^azalea(-|$)/.test(name) && version.split("+")[0] !== pin) {
        found.push(`${path}: ${name} ${version} isn't the pinned ${pin}`);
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
