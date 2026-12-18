// One azalea everywhere (Plan.md P17.3, P17.4, ADR-0055, Z2): the workspace, the fuzz crate
// and spikes/toolchain-check name and lock the same exact commit of azalea's own repository,
// by `git` and `rev` (never a branch or a tag) with an exact version, and nothing else in
// any of their lockfiles comes from git. Beside it stands one patch and no other: azalea's
// own manifest names simdnbt by git without a revision, so each of the three workspaces
// gives azalea the simdnbt its crates.io release takes, from crates.io. `just scripts-test`
// runs it.
import { readFileSync } from "node:fs";

/** azalea's own repository: never a fork (ADR-0055). */
export const AZALEA_GIT = "https://github.com/azalea-rs/azalea";

/** The manifests that pin azalea, and the lockfiles that hold it. */
export const MANIFESTS = ["Cargo.toml", "spikes/toolchain-check/Cargo.toml"];
export const LOCKFILES = ["Cargo.lock", "fuzz/Cargo.lock", "spikes/toolchain-check/Cargo.lock"];

/**
 * The manifests that name no azalea but carry the patch too: fuzz/ is a workspace of its
 * own, and cargo reads a `[patch]` only at a workspace's root.
 */
export const ALSO_PATCHED = ["fuzz/Cargo.toml"];

/** The source azalea's own manifest names simdnbt by, which the one patch replaces. */
export const SIMDNBT_GIT = "https://github.com/azalea-rs/simdnbt";

/** The simdnbt azalea's crates.io release takes, from crates.io. */
export const SIMDNBT_VERSION = "0.11.0";

/** crates.io, as a lockfile names it. */
const CRATES_IO = "registry+https://github.com/rust-lang/crates.io-index";

/** The one patch table allowed, as it's written. */
const PATCH_HEADER = `[patch."${SIMDNBT_GIT}"]`;

/** The packages of a Cargo.lock: name, version and source (none for a path). */
export function packages(lock) {
  return lock
    .split(/^(?=\[)/m)
    .filter((block) => /^\[\[package\]\]\s*$/m.test(block.split("\n", 1)[0]))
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
  return [...outsidePatches(manifest).matchAll(/^(azalea[\w-]*)\s*=\s*(.+)$/gm)].map(
    ([, name, value]) => {
      const field = (key) => value.match(new RegExp(`\\b${key}\\s*=\\s*"([^"]*)"`))?.[1];
      return {
        name,
        git: field("git"),
        rev: field("rev"),
        version: value.match(/^"([^"]*)"/)?.[1] ?? field("version"),
        spec: ["branch", "tag"].filter((key) => field(key) !== undefined),
        elsewhere: /\b(path|registry)\s*=/.test(value),
      };
    },
  );
}

/** The manifest without its `[patch]` and `[replace]` tables, whose entries name no dependency. */
function outsidePatches(manifest) {
  let patch = false;
  return manifest
    .split("\n")
    .filter((raw) => {
      const line = uncommented(raw).trim();
      const table = line.match(/^\[\[?\s*(.*?)\s*\]\]?$/);
      const parts = table === null ? undefined : keyParts(table[1]);
      if (parts !== undefined) {
        patch = parts[0] === "patch" || parts[0] === "replace";
      }
      return !patch;
    })
    .join("\n");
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

/** A TOML line without its comment: a `#` outside quotes ends it. */
function uncommented(line) {
  let quote;
  for (const [index, char] of [...line].entries()) {
    if (quote !== undefined) {
      quote = char === quote ? undefined : quote;
    } else if (char === '"' || char === "'") {
      quote = char;
    } else if (char === "#") {
      return line.slice(0, index);
    }
  }
  return line;
}

/** A TOML line's key and value, split at its first `=` outside quotes. */
function keyValue(line) {
  let quote;
  for (const [index, char] of [...line].entries()) {
    if (quote !== undefined) {
      quote = char === quote ? undefined : quote;
    } else if (char === '"' || char === "'") {
      quote = char;
    } else if (char === "=") {
      return { key: line.slice(0, index).trim(), value: line.slice(index + 1).trim() };
    }
  }
  return undefined;
}

/** A TOML key's parts (`a."b.c".d` is `a`, `b.c` and `d`), or undefined if it isn't one. */
function keyParts(key) {
  const part = /\s*(?:"([^"]*)"|'([^']*)'|([\w-]+))\s*(\.|$)/y;
  const parts = [];
  while (part.lastIndex < key.length) {
    const match = part.exec(key);
    if (match === null) {
      return undefined;
    }
    parts.push(match[1] ?? match[2] ?? match[3]);
    if (match[4] === "") {
      break;
    }
  }
  return parts.length === 0 ? undefined : parts;
}

/** A quoted TOML string's content, or undefined if `text` isn't one. */
function stringValue(text) {
  const match = text.trim().match(/^"([^"]*)"$|^'([^']*)'$/);
  return match === null ? undefined : (match[1] ?? match[2]);
}

/** What a dependency's value names: a bare string is a version; an inline table its keys. */
function dependencyFields(value) {
  const version = stringValue(value);
  if (version !== undefined) {
    return { version };
  }
  const table = value.match(/^\{(.*)\}$/);
  if (table === null) {
    return {};
  }
  const pair = /([\w-]+)\s*=\s*("[^"]*"|'[^']*'|\[[^\]]*\]|[^,}]+)/g;
  return Object.fromEntries(
    [...table[1].matchAll(pair)].map(([, key, raw]) => [key, stringValue(raw) ?? raw.trim()]),
  );
}

/**
 * What's wrong with the patches of the manifest at `path`: any `[patch]` or `[replace]` but
 * the one allowed, any other entry in it, and simdnbt's entry if it isn't exactly
 * crates.io's `SIMDNBT_VERSION`. `required`: the manifest must carry that entry.
 */
function patchProblems(path, text, required) {
  const found = [];
  let header;
  let allowed = false;
  let patched = false;
  const simdnbt = {};
  for (const line of text.split("\n").map((raw) => uncommented(raw).trim())) {
    const table = line.match(/^\[\[?\s*(.*?)\s*\]\]?$/);
    const tableParts = table === null ? undefined : keyParts(table[1]);
    if (tableParts !== undefined) {
      header = line;
      allowed =
        !line.startsWith("[[") &&
        tableParts.length === 2 &&
        tableParts[0] === "patch" &&
        tableParts[1] === SIMDNBT_GIT;
      if (!allowed && (tableParts[0] === "patch" || tableParts[0] === "replace")) {
        found.push(`${path}: ${line} isn't the one patch allowed`);
      }
      continue;
    }
    const pair = keyValue(line);
    const parts = pair === undefined ? undefined : keyParts(pair.key);
    if (parts === undefined) {
      continue;
    }
    if (header === undefined && (parts[0] === "patch" || parts[0] === "replace")) {
      found.push(`${path}: ${pair.key} isn't the one patch allowed`);
    } else if (allowed && parts[0] !== "simdnbt") {
      found.push(`${path}: ${PATCH_HEADER} patches ${parts[0]} too: simdnbt alone may stand there`);
    } else if (allowed) {
      patched = true;
      Object.assign(
        simdnbt,
        parts.length === 1
          ? dependencyFields(pair.value)
          : { [parts.slice(1).join(".")]: stringValue(pair.value) ?? pair.value },
      );
    }
  }
  if (!patched) {
    if (required) {
      found.push(`${path}: patches no simdnbt`);
    }
    return found;
  }
  const { version, ...elsewhere } = simdnbt;
  for (const key of Object.keys(elsewhere)) {
    found.push(
      `${path}: simdnbt's patch names ${key}: only a version from crates.io may stand there`,
    );
  }
  const exact = version?.match(/^=(\d+\.\d+\.\d+)$/)?.[1];
  if (version === undefined) {
    found.push(`${path}: simdnbt's patch names no version`);
  } else if (exact === undefined) {
    found.push(`${path}: simdnbt's patch version = "${version}" isn't an exact pin (=x.y.z)`);
  } else if (exact !== SIMDNBT_VERSION) {
    found.push(`${path}: simdnbt's patch version = "=${exact}" differs from =${SIMDNBT_VERSION}`);
  }
  return found;
}

/**
 * What's wrong with the pins in `manifests` and `lockfiles` (path to text), and with the
 * patch in those manifests and in `others`, one line each; empty when nothing is.
 */
export function problems(manifests, lockfiles, others = {}) {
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
    found.push(
      ...patchProblems(
        path,
        text,
        named.some(({ git }) => git === AZALEA_GIT),
      ),
    );
  }
  for (const [path, text] of Object.entries(others)) {
    found.push(...patchProblems(path, text, true));
  }
  for (const [path, text] of Object.entries(lockfiles)) {
    const locked = packages(text);
    if (!locked.some(({ name }) => name === "azalea")) {
      found.push(`${path}: holds no azalea`);
    }
    if (/^\[\[patch\.unused\]\]\s*$/m.test(text)) {
      found.push(`${path}: lists a patch cargo didn't use ([[patch.unused]])`);
    }
    for (const { name, version, source } of locked) {
      if (name === "simdnbt") {
        if (version !== SIMDNBT_VERSION || source !== CRATES_IO) {
          found.push(
            `${path}: simdnbt ${version} comes from ${source ?? "a path"}, not ${SIMDNBT_VERSION} from crates.io`,
          );
        }
        continue;
      }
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
  return [read(MANIFESTS), read(LOCKFILES), read(ALSO_PATCHED)];
}
