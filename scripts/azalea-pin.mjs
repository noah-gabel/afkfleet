// One azalea everywhere, and nothing else from outside crates.io (Plan.md P17.3, P17.4,
// ADR-0055, Z2). `just scripts-test` runs it. It reads the three workspaces (the repository's
// root, fuzz/ and spikes/toolchain-check): their root manifests, every member's manifest a
// root lists in `workspace.members` (in every form TOML writes it: under `[workspace]`, by
// dotted keys, in an inline table), their three lockfiles, and cargo's configuration
// (`.cargo/config.toml` and `.cargo/config`) in each manifest's folder and every folder above
// it, up to the repository's root. Every key path it looks for it reads in every form TOML
// writes one (under a table's header, by dotted keys, in an inline table, by quoted keys), or
// refuses all its forms but the one it reads. It reads none of `workspace.exclude`, which can
// only take a member out (it reads every folder a pattern matches, excluded or not, and counts
// it in that workspace), and `workspace.default-members`, whose every entry cargo holds to be a
// member. It refuses:
// - in a root's `workspace.members`: a member whose folder or manifest is a link or lies behind
//   one (a pattern's folder or a folder it matches, a junction too), since cargo follows a link
//   and the script reads no member through one; a match of a pattern that is no folder; and a
//   member without its manifest, which cargo refuses too;
// - in any manifest: an azalea crate named other than by `workspace = true` (with `features`
//   or `optional` beside it), but in the two that pin azalea, the root's and the spike's,
//   where it's named by `git` from azalea's own repository with a `rev` of all 40 hex digits
//   and an exact `version`, the same commit and version in both, and no branch, tag, path,
//   `registry` or `registry-index` beside them;
// - in any manifest, in every form (a table, dotted keys, an inline table, a quoted key): a
//   top-level `cargo-features`, whatever it lists (it turns on manifest keys of cargo's
//   nightly, such as a dependency's `base`, which joins its `path` to another folder);
//   `[project]`, whatever it holds (cargo's older name for `[package]`, which cargo reads where
//   no `[package]` stands); and a `workspace` in `[package]`, which names another workspace's
//   root; in a member's manifest, a `workspace` (it makes the member a workspace's root of its
//   own, whose members and lockfile the script doesn't read);
// - in any manifest, in every dependency table (`[target.<cfg>]`'s and `[workspace]`'s too)
//   and in every form (a version, an inline table, a table of its own, dotted keys): a key
//   outside its list, known to cargo or not (`version`, `features`, `default-features`,
//   `workspace` and `path`, which the repository's manifests use; `optional` and `package`,
//   which it reads for azalea's crates; and `git` and `rev` in azalea's pin alone); a
//   dependency other than azalea's that names `git`, `registry` or `registry-index`, a `path`
//   that leads to anything but a member of the three workspaces, or a `package` that is an
//   azalea crate under another name;
// - in any manifest: any `[patch]` or `[replace]`, in every form, but the table
//   `[patch."<simdnbt's repository>"]`, by that header alone, holding `simdnbt` alone (as a
//   version, an inline table or dotted keys), at exactly `=0.11.0` with nothing beside its
//   version; and that table missing from one of the three roots. azalea's own manifest names
//   simdnbt by git without a revision, and its crates.io release takes simdnbt 0.11.0 from
//   crates.io;
// - in any lockfile: a line not in the form cargo writes, by its number (cargo's two comment
//   lines at its top, `version = N` before the first table, `[[package]]`, `[[patch.unused]]`,
//   `name`, `version`, `source` and `checksum` as strings of printable ASCII without a quote or
//   a backslash, `dependencies = [` with one ` "…",` a line and `]`, and blank lines: nothing
//   else); an azalea crate from anything but the pinned commit, or at another version; any
//   other package from any source but crates.io's registry, but from a path a package of that
//   lockfile's own workspace, whose manifest the script read: a member, or a path dependency
//   one reaches (by its `path`, or by `workspace = true` from its root's
//   `[workspace.dependencies]`), by its name, each once, at the version its manifest gives
//   (its `[package]` read in every form; `version.workspace = true` from its root's
//   `[workspace.package]`; none as 0.0.0, as cargo takes it); simdnbt other than 0.11.0 from
//   crates.io; a patch cargo didn't use;
// - in cargo's configuration, by an allowlist: every table and key but `[env]`, known to it or
//   not (an `[alias]` can hand cargo a `--config` of its own; `[build]`, `[target]`, `[host]`
//   and `[profile]` change the compiler, the linker or a build script; `[patch]`, `[source]`,
//   `[registries]` and `paths` where packages come from; `[resolver]` the lockfile; `include`
//   brings in a file it doesn't read); and in `[env]` every variable but
//   `AWS_LC_SYS_PREBUILT_NASM = "0"` and `SQLX_OFFLINE = "true"`, each a plain string;
// - in the manifests and the configuration: a key with an escape, and in a dependency's entry
//   or `[env]` a string with one or a multi-line string, since it decodes no escape and so
//   can't read them as cargo does; and any TOML it can't read, from the line it stops at.
// Out of its reach: cargo's environment (`CARGO_*`), `--config` on its command line,
// configuration outside the repository (in a folder above it, or in CARGO_HOME), and the files
// a package's own code names: a target's `path` and `build` in its manifest, as `#[path]` and
// `include!` in its sources.
import { existsSync, lstatSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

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

/** The tables a manifest names dependencies in, at its top or under `[target.<cfg>]`. */
const DEPENDENCY_TABLES = [
  "dependencies",
  "dev-dependencies",
  "build-dependencies",
  "dev_dependencies",
  "build_dependencies",
];

/** What may stand beside `workspace = true` in an azalea crate's entry. */
const INHERITED = ["workspace", "features", "optional"];

/**
 * The keys a dependency's entry may hold, in every dependency table: what the repository's
 * manifests use, and `optional` and `package`, which the script reads for azalea's crates.
 * Every other key is refused, known to cargo or not: its nightly reads more, such as a `base`,
 * which joins the entry's `path` to another folder.
 */
const DEPENDENCY_KEYS = [
  "version",
  "features",
  "default-features",
  "optional",
  "workspace",
  "path",
  "package",
];

/** The keys azalea's pin holds beside those, in the two manifests that pin it. */
const PIN_KEYS = ["git", "rev"];

/**
 * The keys outside those lists that another check refuses with a reason of its own, so the list
 * doesn't refuse them twice, by the kind of entry: azalea's pin (`requirementProblems()`),
 * another azalea crate's entry (which may only come from the workspace), and any other
 * dependency (which comes from crates.io or a member).
 */
const REFUSED_ELSEWHERE = {
  pin: ["branch", "tag", "registry", "registry-index"],
  azalea: ["git", "rev", "branch", "tag", "registry", "registry-index"],
  other: ["git", "registry", "registry-index"],
};

/** Why a key outside the list may not stand in a dependency's entry. */
const KEY_UNKNOWN = `a dependency's entry may hold ${DEPENDENCY_KEYS.slice(0, -1).join(", ")} and ${DEPENDENCY_KEYS.at(-1)} alone, and ${PIN_KEYS.join(" and ")} in azalea's pin`;

/** Why a manifest may not hold `cargo-features`. */
const FEATURES_REFUSED =
  "turns on manifest keys of cargo's nightly that this check doesn't read (a dependency's base moves where its path leads)";

/** Why a manifest may not hold `[project]`. */
const PROJECT_REFUSED =
  "is cargo's older name for [package], which cargo reads where no [package] stands and ignores beside one, and this check reads [package] alone";

/** Why a member's manifest may not hold a `workspace`. */
const MEMBER_WORKSPACE_REFUSED =
  "makes the member a workspace's root of its own, whose members and lockfile this check doesn't read";

/** Why a package may not name its workspace. */
const WORKSPACE_REFUSED =
  "names another workspace's root, whose dependencies, patches and lockfile this check doesn't read";

/**
 * The one table cargo's configuration may hold here: what the repository's holds today, and
 * nothing more. Every other key is refused, known to the script or not.
 */
const CONFIG_ALLOWED = ["env"];

/**
 * The variables `[env]` may set, each with the one value it may have, as a plain string.
 * Cargo hands `[env]` to every build script, rustc and program it runs, and a variable can
 * redirect a build (`CARGO_*`, `RUSTC*`, `RUSTFLAGS`, `RUSTUP_TOOLCHAIN`, a C compiler's).
 */
const ENV_ALLOWED = {
  AWS_LC_SYS_PREBUILT_NASM: {
    value: "0",
    so: "aws-lc is built with NASM, never from its crate's prebuilt objects (ADR-0009)",
  },
  SQLX_OFFLINE: {
    value: "true",
    so: "sqlx's macros read the committed offline data, never a database (ADR-0015)",
  },
};

/** Why a variable `[env]` doesn't name may not stand there. */
const ENV_UNKNOWN = `sets a variable for every build script, rustc and program cargo runs, and a variable can redirect a build (CARGO_*, RUSTC*, RUSTFLAGS, RUSTUP_TOOLCHAIN): [env] may set ${Object.keys(ENV_ALLOWED).join(" and ")} alone`;

/** Why a key cargo knows may not stand in its configuration here. */
const CONFIG_REFUSED = {
  patch: "changes where packages come from",
  source: "changes where packages come from",
  registries: "changes where packages come from",
  paths: "changes where packages come from",
  include: "brings in a file this check doesn't read",
  unstable: "switches on cargo's unstable features, which this check can't follow",
  alias:
    "stands in for a cargo command, and its arguments can hold a --config that changes where packages come from",
  build: "changes the compiler and what runs it (rustc, rustc-wrapper, rustflags)",
  target:
    "changes a target's linker, runner and flags, and can stand in for a build script (a links override)",
  host: "changes the linker and flags of build scripts and proc macros",
  profile: "changes how code is compiled, a build script's too (build-override)",
  http: "changes how cargo fetches (a proxy, its certificates)",
  net: "changes how cargo fetches (its own git or the system's, offline)",
  registry: "holds a registry's token and the program cargo runs for its credentials",
  resolver: "changes how cargo resolves the lockfile, or which lockfile it reads",
  "credential-alias": "names a program cargo runs for credentials",
};

/** Why any other key may not. */
const CONFIG_UNKNOWN = `isn't on the script's list, which holds ${CONFIG_ALLOWED.map((key) => `[${key}]`).join(" and ")} alone`;

/** The two lines cargo's lockfiles begin with. */
const LOCK_COMMENT = [
  "# This file is automatically @generated by Cargo.",
  "# It is not intended for manual editing.",
];

/** A string in a lockfile as cargo writes it: printable ASCII, no quote, no backslash. */
const LOCK_STRING = String.raw`"[\x20\x21\x23-\x5b\x5d-\x7e]*"`;
const LOCK_KEY = new RegExp(`^(name|version|source|checksum) = ${LOCK_STRING}$`);
const LOCK_DEPENDENCY = new RegExp(`^ ${LOCK_STRING},$`);

/** Where `toml()` stops: a reason it can't read on. */
class Unreadable extends Error {}

/**
 * A TOML document, read as far as these checks need it, in TOML 1.1's syntax, which cargo
 * has parsed since 1.94: every key/value pair written (`pairs`, with its full key path, its
 * line, its key as written and the header it stands under), every table header (`headers`),
 * and what the reader refuses (`refused`, each with its line). It decodes no escape: a key
 * with one is refused, and a string with one, or a multi-line string, is `plain: false` for
 * the checks to refuse where they read it; its `text` is what's written between its quotes.
 * At the first thing it can't read it stops, refusing it.
 */
function toml(text) {
  const src = text.replaceAll("\r\n", "\n");
  const doc = { pairs: [], headers: [], refused: [] };
  let at = 0;
  let line = 1;
  let table = [];
  let header;

  const fail = (reason) => {
    throw new Unreadable(reason);
  };
  /** Spaces and tabs. */
  const blank = () => {
    while (src[at] === " " || src[at] === "\t") {
      at++;
    }
  };
  /** A comment, to the end of its line. */
  const comment = () => {
    if (src[at] === "#") {
      while (at < src.length && src[at] !== "\n") {
        at++;
      }
    }
  };
  /** Blanks, comments and line ends: what may stand between an array's or a table's items. */
  const space = () => {
    for (;;) {
      blank();
      comment();
      if (src[at] !== "\n") {
        return;
      }
      at++;
      line++;
    }
  };

  /** A string whose quotes are `quote` thrice: never read, so never plain. */
  const multiline = (quote) => {
    const start = at + 3;
    at = start;
    for (;;) {
      if (at >= src.length) {
        fail("a multi-line string without its end");
      }
      if (src.startsWith(quote.repeat(3), at)) {
        let run = 3;
        while (src[at + run] === quote) {
          run++;
        }
        if (run > 5) {
          fail("a multi-line string with too many quotes at its end");
        }
        const end = at + run - 3;
        at += run;
        return { kind: "string", text: src.slice(start, end), plain: false };
      }
      if (src[at] === "\n") {
        line++;
      } else if (quote === '"' && src[at] === "\\") {
        at++;
        if (src[at] === "\n") {
          line++;
        }
      }
      at++;
    }
  };

  /** A string in double or single quotes. */
  const string = () => {
    const quote = src[at];
    if (src.startsWith(quote.repeat(3), at)) {
      return multiline(quote);
    }
    const start = ++at;
    let plain = true;
    while (src[at] !== quote) {
      if (at >= src.length || src[at] === "\n") {
        fail("a string without its end");
      }
      if (quote === '"' && src[at] === "\\") {
        plain = false;
        at++;
        if (at >= src.length || src[at] === "\n") {
          fail("a string without its end");
        }
      }
      at++;
    }
    return { kind: "string", text: src.slice(start, at++), plain };
  };

  /** A key, dotted or not: its parts, and as it's written. Refuses one with an escape. */
  const key = () => {
    const start = at;
    const parts = [];
    let plain = true;
    for (;;) {
      if (src[at] === '"' || src[at] === "'") {
        if (src.startsWith(src[at].repeat(3), at)) {
          fail("a multi-line string as a key");
        }
        const part = string();
        plain &&= part.plain;
        parts.push(part.text);
      } else {
        const bare = /[A-Za-z0-9_-]+/y;
        bare.lastIndex = at;
        const match = bare.exec(src);
        if (match === null) {
          fail("a key");
        }
        parts.push(match[0]);
        at = bare.lastIndex;
      }
      const end = at;
      blank();
      if (src[at] !== ".") {
        at = end;
        break;
      }
      at++;
      blank();
    }
    const written = src.slice(start, at);
    if (!plain) {
      doc.refused.push(
        `line ${line}: the key ${written} has an escape, which the script doesn't read`,
      );
    }
    return { parts, written };
  };

  /** A key, its `=` and its value. */
  const pair = () => {
    const first = line;
    const { parts, written } = key();
    blank();
    if (src[at] !== "=") {
      fail("an = after a key");
    }
    at++;
    blank();
    return { parts, written, value: value(), line: first };
  };

  /** A value: a string, an array, an inline table, or anything else as one word. */
  const value = () => {
    if (src[at] === '"' || src[at] === "'") {
      return string();
    }
    if (src[at] === "[" || src[at] === "{") {
      const table = src[at] === "{";
      const close = table ? "}" : "]";
      const items = [];
      at++;
      for (;;) {
        space();
        if (src[at] === close) {
          at++;
          return table ? { kind: "table", pairs: items } : { kind: "array", items };
        }
        items.push(table ? pair() : value());
        space();
        if (src[at] === ",") {
          at++;
        } else if (src[at] !== close) {
          fail(
            table ? "an inline table's next key or its end" : "an array's next value or its end",
          );
        }
      }
    }
    const word = /[A-Za-z0-9_+.:-]+/y;
    word.lastIndex = at;
    const match = word.exec(src);
    if (match === null) {
      fail("a value");
    }
    at = word.lastIndex;
    return { kind: "other", text: match[0] };
  };

  try {
    for (;;) {
      space();
      if (at >= src.length) {
        break;
      }
      const start = at;
      let read;
      if (src[at] === "[") {
        const array = src.startsWith("[[", at);
        at += array ? 2 : 1;
        blank();
        const { parts } = key();
        blank();
        const close = array ? "]]" : "]";
        if (!src.startsWith(close, at)) {
          fail("a table header without its end");
        }
        at += close.length;
        const found = { path: parts, array, line, written: src.slice(start, at) };
        read = () => {
          table = parts;
          header = found;
          doc.headers.push(found);
        };
      } else {
        const { parts, ...rest } = pair();
        read = () => doc.pairs.push({ path: [...table, ...parts], header, ...rest });
      }
      blank();
      comment();
      if (at < src.length && src[at] !== "\n") {
        fail("more on the line after its value");
      }
      read();
    }
  } catch (error) {
    if (!(error instanceof Unreadable)) {
      throw error;
    }
    doc.refused.push(`line ${line} isn't TOML the script reads: ${error.message}`);
  }
  return doc;
}

/** Every value `pairs` hold, an inline table's own pairs too, each with its full key path. */
function flattened(pairs) {
  const found = [];
  const visit = (path, value) => {
    found.push({ path, value });
    if (value.kind === "table") {
      for (const pair of value.pairs) {
        visit([...path, ...pair.parts], pair.value);
      }
    }
  };
  for (const { path, value } of pairs) {
    visit(path, value);
  }
  return found;
}

/**
 * Every value the parsed document `doc` holds at the key path `keys` or below it, in every form
 * TOML writes one (under a header, by dotted keys, in an inline table), each with its full key
 * path.
 */
function under(doc, keys) {
  return flattened(doc.pairs).filter(({ path }) => keys.every((key, index) => path[index] === key));
}

/**
 * A string's text as it's written between its quotes, or a word's (`true`, a number);
 * undefined for an array, a table or nothing. A string with an escape keeps its backslash, so
 * it never equals or matches what the checks compare it to.
 */
function textOf(value) {
  return value?.kind === "other" || value?.kind === "string" ? value.text : undefined;
}

/** A string's text where it has neither an escape nor more than one line; else undefined. */
function plainText(value) {
  return value?.kind === "string" && value.plain ? value.text : undefined;
}

/** Whether `name` is one of azalea's crates. */
function isAzalea(name) {
  return name !== undefined && /^azalea(-|$)/.test(name);
}

/** How deep a key path's dependency table is (`[dependencies]` 1, `[target.x.dependencies]` 3), or 0. */
function dependencyDepth(path) {
  if (DEPENDENCY_TABLES.includes(path[0])) {
    return 1;
  }
  if (path[0] === "workspace" && path[1] === "dependencies") {
    return 2;
  }
  return path[0] === "target" && DEPENDENCY_TABLES.includes(path[2]) ? 3 : 0;
}

/**
 * The dependencies a manifest names, in every dependency table and every form: each with its
 * key (`name`), its `fields` by their dotted key below it (a bare string is its `version`),
 * the keys its entry holds (`keys`, the first part of each, by a header too), whether its
 * entry is neither a string nor a table (`odd`), and whether it stands in
 * `[workspace.dependencies]`, a table members take entries from (`template`).
 */
function dependencies(doc) {
  const found = new Map();
  const entry = (path, depth) => {
    const id = JSON.stringify(path.slice(0, depth + 1));
    if (!found.has(id)) {
      found.set(id, {
        name: path[depth],
        fields: {},
        keys: new Set(),
        odd: false,
        template: depth === 2,
      });
    }
    return found.get(id);
  };
  for (const { path } of doc.headers) {
    const depth = dependencyDepth(path);
    if (depth > 0 && path.length > depth) {
      const dependency = entry(path, depth);
      if (path.length > depth + 1) {
        dependency.keys.add(path[depth + 1]);
      }
    }
  }
  for (const { path, value } of flattened(doc.pairs)) {
    const depth = dependencyDepth(path);
    if (depth === 0 || path.length <= depth) {
      continue;
    }
    const dependency = entry(path, depth);
    if (path.length > depth + 1) {
      dependency.fields[path.slice(depth + 1).join(".")] = value;
      dependency.keys.add(path[depth + 1]);
    } else if (value.kind === "string") {
      dependency.fields.version = value;
    } else if (value.kind !== "table") {
      dependency.odd = true;
    }
  }
  return [...found.values()];
}

/** Whether a dependency's fields take it from the workspace (`workspace = true`). */
function inherits(fields) {
  return fields.workspace?.kind === "other" && fields.workspace.text === "true";
}

/** The azalea crates a parsed manifest names by a source of its own, as `requirements()` lists them. */
function azaleaRequirements(doc) {
  return dependencies(doc)
    .filter(({ name, fields }) => isAzalea(name) || isAzalea(textOf(fields.package)))
    .filter(({ fields }) => !inherits(fields))
    .map(({ name, fields }) => ({
      name,
      git: textOf(fields.git),
      rev: textOf(fields.rev),
      version: textOf(fields.version),
      spec: ["branch", "tag"].filter((key) => fields[key] !== undefined),
      elsewhere: ["path", "registry", "registry-index"].some((key) => fields[key] !== undefined),
    }));
}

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
 * The azalea crates a manifest names by a source of its own (not `workspace = true`), in every
 * dependency table and every form, one each: the git repository and the rev it names, its
 * version requirement, the branch or tag it names (`spec`), and whether it names a path or a
 * registry too (`elsewhere`).
 */
export function requirements(manifest) {
  return azaleaRequirements(toml(manifest));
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

/** The folder of the file at `path`, from the repository's root ("" for the root itself). */
function folderOf(path) {
  return path.includes("/") ? path.slice(0, path.lastIndexOf("/")) : "";
}

/** The manifest in `folder`, from the repository's root. */
function manifestIn(folder) {
  return folder === "" ? "Cargo.toml" : `${folder}/Cargo.toml`;
}

/**
 * The root among `roots` whose workspace holds the manifest at `path`: itself where it is one,
 * else the nearest whose folder holds it, as cargo looks upward for a manifest with a
 * `[workspace]` (a package's `workspace`, which names its root, is refused). The script reads no
 * `workspace.exclude`, with which cargo would look past a root: it may count a package in a
 * workspace cargo doesn't, never leave one it read out of any.
 */
function ownerOf(path, roots) {
  if (roots.includes(path)) {
    return path;
  }
  const folder = folderOf(path);
  const holds = (root) => {
    const above = folderOf(root);
    return above === "" || folder === above || folder.startsWith(`${above}/`);
  };
  return roots
    .filter(holds)
    .sort((a, b) => folderOf(b).length - folderOf(a).length)
    .at(0);
}

/**
 * The version cargo takes from the package table's `version`, found in every form (`found`, the
 * values at `package.version` and below): the string it gives; the root's
 * `workspace.package.version` (`root`, parsed) where it says `workspace = true`; 0.0.0 where it
 * gives none, as cargo has it since 1.75. Undefined for anything else, or a string with an
 * escape.
 */
function versionOf(found, root) {
  if (found.length === 0) {
    return "0.0.0";
  }
  const leaves = found.filter(({ value }) => value.kind !== "table");
  if (leaves.length !== 1) {
    return undefined;
  }
  const [{ path, value }] = leaves;
  if (path.length === 2) {
    return plainText(value);
  }
  const inherited = path.length === 3 && path[2] === "workspace" && textOf(value) === "true";
  if (!inherited || root === undefined) {
    return undefined;
  }
  const given = under(root, ["workspace", "package", "version"]);
  return given.length === 1 && given[0].path.length === 3 ? plainText(given[0].value) : undefined;
}

/**
 * The package the parsed manifest `doc` describes, its `[package]` read in every form: its
 * `name` and its `version` (`versionOf()`, with `root`, its workspace root parsed). Undefined
 * where it names no package the script reads.
 */
function packageOf(doc, root) {
  const names = under(doc, ["package", "name"]);
  const name =
    names.length === 1 && names[0].path.length === 2 ? plainText(names[0].value) : undefined;
  if (name === undefined) {
    return undefined;
  }
  return { name, version: versionOf(under(doc, ["package", "version"]), root) };
}

/**
 * The manifests the parsed manifest at `path` names by a `path`: its own dependencies' (in every
 * table but `[workspace.dependencies]`, dev-dependencies too), and where one says
 * `workspace = true`, its root's (`rootPath`, parsed as `root`) entry of that name in
 * `[workspace.dependencies]`, whose path leads from the root's folder.
 */
function pathDependencies(path, doc, rootPath, root) {
  const found = [];
  const templates = root === undefined ? [] : dependencies(root).filter(({ template }) => template);
  for (const { name, fields, template } of dependencies(doc)) {
    if (template) {
      continue;
    }
    const own = plainText(fields.path);
    if (own !== undefined) {
      found.push(resolved(folderOf(path), own));
    }
    const taken = inherits(fields) ? templates.find((entry) => entry.name === name) : undefined;
    const inherited = plainText(taken?.fields.path);
    if (inherited !== undefined) {
      found.push(resolved(folderOf(rootPath), inherited));
    }
  }
  return found.filter((folder) => folder !== undefined).map(manifestIn);
}

/** Where `target`, relative to `folder`, leads from the repository's root; undefined above it. */
function resolved(folder, target) {
  if (target.startsWith("/") || /^[A-Za-z]:/.test(target) || target.includes("\\")) {
    return undefined;
  }
  const parts = [];
  for (const part of `${folder}/${target}`.split("/")) {
    if (part === "..") {
      if (parts.length === 0) {
        return undefined;
      }
      parts.pop();
    } else if (part !== "" && part !== ".") {
      parts.push(part);
    }
  }
  return parts.join("/");
}

/**
 * What's wrong with the dependencies of the parsed manifest at `path` but azalea's pin itself,
 * a key outside the list first: `folders` are the three workspaces' members' folders; `pins`,
 * whether this manifest pins azalea itself.
 */
function dependencyProblems(path, doc, folders, pins) {
  const found = [];
  for (const { name, fields, keys, odd } of dependencies(doc)) {
    if (odd) {
      found.push(`${path}: ${name} is neither a version nor a table`);
      continue;
    }
    const unread = Object.entries(fields).filter(
      ([, value]) => value.kind === "string" && !value.plain,
    );
    for (const [field] of unread) {
      found.push(
        `${path}: ${name}'s ${field} is a string the script doesn't read (an escape or a multi-line string)`,
      );
    }
    if (unread.length > 0) {
      continue;
    }
    const renamed = textOf(fields.package);
    const azalea = isAzalea(name) || isAzalea(renamed);
    const pinned = azalea && pins && !inherits(fields);
    const allowed = pinned ? [...DEPENDENCY_KEYS, ...PIN_KEYS] : DEPENDENCY_KEYS;
    let kind = "other";
    if (azalea) {
      kind = pinned ? "pin" : "azalea";
    }
    for (const key of keys) {
      if (!allowed.includes(key) && !REFUSED_ELSEWHERE[kind].includes(key)) {
        found.push(`${path}: ${name} names ${keyPart(key)}: ${KEY_UNKNOWN}`);
      }
    }
    if (isAzalea(renamed) && renamed !== name) {
      found.push(`${path}: ${name} is ${renamed} under another name`);
    }
    if (azalea) {
      const inherited =
        inherits(fields) && Object.keys(fields).every((key) => INHERITED.includes(key));
      if (!inherited && (!pins || inherits(fields))) {
        found.push(
          `${path}: ${name} is an azalea crate: here it may only come from the workspace (workspace = true)`,
        );
      }
      continue;
    }
    if (fields.git !== undefined) {
      found.push(`${path}: ${name} names git: nothing but azalea comes from git`);
    }
    for (const key of ["registry", "registry-index"]) {
      if (fields[key] !== undefined) {
        found.push(`${path}: ${name} names ${key}: everything but azalea comes from crates.io`);
      }
    }
    if (fields.path !== undefined) {
      const target = textOf(fields.path);
      const leads = target === undefined ? undefined : resolved(folderOf(path), target);
      if (leads === undefined || !folders.has(leads)) {
        found.push(
          `${path}: ${name} names path = "${target}", which leads to no member of the three workspaces`,
        );
      }
    }
  }
  return found;
}

/**
 * The top-level key `key` of the parsed document `doc` as it's written, in every form: each
 * table header under it (`[key]`, `[key.x]`, `[[key]]`), and each key/value pair under it
 * that stands under no such header (`key = …`, `key.x = …`, `"key" = …`).
 */
function topLevel(doc, key) {
  const holds = (keys) => keys?.[0] === key;
  return [
    ...doc.headers.filter((header) => holds(header.path)),
    ...doc.pairs.filter((pair) => holds(pair.path) && !holds(pair.header?.path)),
  ].map(({ written }) => written);
}

/**
 * What may not stand in the parsed manifest at `path` outside its dependencies and patches, in
 * every form: a top-level `cargo-features`, whatever it lists; `[project]`, whatever it holds;
 * a `workspace` in `[package]`; and, where `member` says the manifest is a member's, a
 * `workspace` at its top.
 */
function manifestProblems(path, doc, member) {
  const found = [];
  const refused = (written, why) => `${path}: ${written} may not stand in a manifest: it ${why}`;
  for (const written of topLevel(doc, "cargo-features")) {
    found.push(refused(written, FEATURES_REFUSED));
  }
  for (const written of topLevel(doc, "project")) {
    found.push(refused(written, PROJECT_REFUSED));
  }
  const named = [...doc.headers, ...flattened(doc.pairs)].some(
    ({ path: keys }) => keys[0] === "package" && keys[1] === "workspace",
  );
  if (named) {
    found.push(refused("package.workspace", WORKSPACE_REFUSED));
  }
  if (member) {
    for (const written of topLevel(doc, "workspace")) {
      found.push(
        `${path}: ${written} may not stand in a member's manifest: it ${MEMBER_WORKSPACE_REFUSED}`,
      );
    }
  }
  return found;
}

/**
 * What's wrong with the patches of the parsed manifest at `path`: any `[patch]` or `[replace]`
 * but the one allowed, any other entry in it, and simdnbt's entry if it isn't exactly
 * crates.io's `SIMDNBT_VERSION`. `required`: the manifest must carry that entry.
 */
function patchProblems(path, doc, required) {
  const found = [];
  const patches = (keys) => keys[0] === "patch" || keys[0] === "replace";
  const allowed = (header) =>
    header !== undefined &&
    !header.array &&
    header.path.length === 2 &&
    header.path[0] === "patch" &&
    header.path[1] === SIMDNBT_GIT;
  for (const header of doc.headers) {
    if (patches(header.path) && !allowed(header)) {
      found.push(`${path}: ${header.written} isn't the one patch allowed`);
    }
  }
  let patched = false;
  const simdnbt = {};
  for (const pair of doc.pairs) {
    if (
      !patches(pair.path) ||
      (pair.header !== undefined && patches(pair.header.path) && !allowed(pair.header))
    ) {
      continue;
    }
    if (!allowed(pair.header)) {
      found.push(`${path}: ${pair.written} isn't the one patch allowed`);
      continue;
    }
    const [entry, ...rest] = pair.path.slice(2);
    if (entry !== "simdnbt") {
      found.push(`${path}: ${PATCH_HEADER} patches ${entry} too: simdnbt alone may stand there`);
      continue;
    }
    patched = true;
    if (rest.length > 0) {
      simdnbt[rest.join(".")] = pair.value;
    } else if (pair.value.kind === "table") {
      for (const { parts, value } of pair.value.pairs) {
        simdnbt[parts.join(".")] = value;
      }
    } else {
      simdnbt.version = pair.value;
    }
  }
  if (!patched) {
    if (required) {
      found.push(`${path}: patches no simdnbt`);
    }
    return found;
  }
  const { version: written, ...elsewhere } = simdnbt;
  for (const key of Object.keys(elsewhere)) {
    found.push(
      `${path}: simdnbt's patch names ${key}: only a version from crates.io may stand there`,
    );
  }
  const version = textOf(written);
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

/** A key's part as TOML writes it: bare where it may be, else in double quotes. */
function keyPart(part) {
  return /^[A-Za-z0-9_-]+$/.test(part) ? part : JSON.stringify(part);
}

/**
 * What may not stand in the parsed configuration at `path`: any table or key but those
 * `CONFIG_ALLOWED` names, each once, by its header or by its key outside one (`CONFIG_REFUSED`
 * says why, where it knows more than that it isn't allowed), and in `[env]` what
 * `envProblems()` refuses.
 */
function configProblems(path, doc) {
  const found = [];
  const refused = (keys) => keys !== undefined && !CONFIG_ALLOWED.includes(keys[0]);
  const problem = (written, keys) => {
    const why = Object.hasOwn(CONFIG_REFUSED, keys[0]) ? CONFIG_REFUSED[keys[0]] : CONFIG_UNKNOWN;
    return `${path}: ${written} may not stand in cargo's configuration: it ${why}`;
  };
  for (const header of doc.headers) {
    if (refused(header.path)) {
      found.push(problem(header.written, header.path));
    }
  }
  for (const pair of doc.pairs) {
    if (refused(pair.path) && !refused(pair.header?.path)) {
      found.push(problem(pair.written, pair.path));
    }
  }
  found.push(...envProblems(path, doc));
  return found;
}

/**
 * What may not stand in the parsed configuration's `[env]` at `path`: anything but a table of
 * the variables `ENV_ALLOWED` names, each set once to its one value as a plain string, so
 * never a variable's table form (`{ value, force, relative }`). One line a variable.
 */
function envProblems(path, doc) {
  const found = [];
  const problem = (written, why) =>
    `${path}: ${written} may not stand in cargo's configuration: it ${why}`;
  const table = "may only be a table of variables";
  /** Each variable named, in order: its values written, and whether it's set in a table's form. */
  const variables = new Map();
  const variable = (name) => {
    if (!variables.has(name)) {
      variables.set(name, { values: [], form: false });
    }
    return variables.get(name);
  };
  const env = (keys) => keys?.[0] === "env";
  const arrays = doc.headers.filter((header) => env(header.path) && header.array);
  for (const header of arrays) {
    found.push(problem(header.written, table));
  }
  for (const header of doc.headers) {
    if (env(header.path) && !header.array && header.path.length > 1) {
      variable(header.path[1]).form = true;
    }
  }
  const read = doc.pairs.filter(({ path: keys, header }) => env(keys) && !arrays.includes(header));
  for (const { path: keys, value } of flattened(read)) {
    if (keys.length === 1) {
      if (value.kind !== "table") {
        found.push(problem("env", table));
      }
    } else if (keys.length === 2) {
      variable(keys[1]).values.push(value);
    } else {
      variable(keys[1]).form = true;
    }
  }
  for (const [name, { values, form }] of variables) {
    const written = `env.${keyPart(name)}`;
    if (!Object.hasOwn(ENV_ALLOWED, name)) {
      found.push(problem(written, ENV_UNKNOWN));
      continue;
    }
    const allowed = ENV_ALLOWED[name];
    const [value] = values;
    const fits =
      !form &&
      values.length === 1 &&
      value.kind === "string" &&
      value.plain &&
      value.text === allowed.value;
    if (!fits) {
      found.push(problem(written, `may only be "${allowed.value}", so ${allowed.so}`));
    }
  }
  return found;
}

/** The lines of the lockfile at `path` that aren't in the form cargo writes, by their number. */
function layoutProblems(path, text) {
  const found = [];
  let state = "top";
  for (const [index, raw] of text.split("\n").entries()) {
    const line = raw.endsWith("\r") ? raw.slice(0, -1) : raw;
    let fits;
    if (state === "dependencies") {
      state = line === "]" ? "package" : state;
      fits = line === "]" || LOCK_DEPENDENCY.test(line);
    } else if (line === "" || line === LOCK_COMMENT[index]) {
      fits = true;
    } else if (line === "[[package]]" || line === "[[patch.unused]]") {
      state = "package";
      fits = true;
    } else if (state === "top") {
      fits = /^version = \d+$/.test(line);
    } else if (line === "dependencies = [") {
      state = "dependencies";
      fits = true;
    } else {
      fits = LOCK_KEY.test(line);
    }
    if (!fits) {
      found.push(`${path} line ${index + 1} isn't in the form cargo writes: ${line}`);
    }
  }
  return found;
}

/**
 * What's wrong with the packages the lockfile at `path` holds; `reached`: the packages its
 * workspace reaches by name, each with its manifest's path and version, which alone may come
 * from a path, each once, at that version.
 */
function lockProblems(path, text, pin, reached) {
  const found = [];
  const fromPath = new Map();
  const locked = packages(text);
  if (!locked.some(({ name }) => name === "azalea")) {
    found.push(`${path}: holds no azalea`);
  }
  if (/^\[\[patch\.unused\]\]\s*$/m.test(text)) {
    found.push(`${path}: lists a patch cargo didn't use ([[patch.unused]])`);
  }
  for (const { name, version, source } of locked) {
    if (name === undefined) {
      continue;
    }
    if (name === "simdnbt") {
      if (version !== SIMDNBT_VERSION || source !== CRATES_IO) {
        found.push(
          `${path}: simdnbt ${version} comes from ${source ?? "a path"}, not ${SIMDNBT_VERSION} from crates.io`,
        );
      }
    } else if (isAzalea(name)) {
      if (pin.rev !== undefined && source !== pinned(pin.rev)) {
        found.push(
          `${path}: ${name} ${version} comes from ${source ?? "a path"}, not ${pinned(pin.rev)}`,
        );
      }
      if (pin.version !== undefined && version?.split("+")[0] !== pin.version) {
        found.push(`${path}: ${name} ${version} isn't the pinned ${pin.version}`);
      }
    } else if (source === undefined) {
      fromPath.set(name, (fromPath.get(name) ?? 0) + 1);
      const known = reached.get(name) ?? [];
      if (known.length === 0) {
        found.push(
          `${path}: ${name} ${version} comes from a path but is neither a member of its workspace nor a path dependency of one, by the manifests the script read`,
        );
      } else if (known.length > 1) {
        found.push(
          `${path}: ${name} names two packages its workspace reaches, ${known[0].path} and ${known[1].path}`,
        );
      } else if (known[0].version !== version) {
        const given =
          known[0].version === undefined
            ? "no version the script reads"
            : `version ${known[0].version}`;
        found.push(
          `${path}: ${name} ${version} comes from a path, but its manifest ${known[0].path} gives ${given}`,
        );
      }
    } else if (source.startsWith("git+")) {
      found.push(`${path}: ${name} ${version} comes from git`);
    } else if (source !== CRATES_IO) {
      found.push(`${path}: ${name} ${version} comes from ${source}, not crates.io`);
    }
  }
  for (const [name, count] of fromPath) {
    if (count > 1) {
      found.push(
        `${path}: ${name} comes from a path ${count} times: a workspace holds one package of each name`,
      );
    }
  }
  return found;
}

/**
 * The packages the workspace whose root is `root` reaches, by name, each with its manifest's
 * path and version: its root's and its members' (`docs`, every manifest read, parsed; a member
 * is in the workspace of its `ownerOf()`), and every manifest one of them reaches by a path,
 * read in turn. Dev-dependencies are followed for every package, which cargo does for members
 * alone, so the script may take a package cargo wouldn't lock, never one it didn't read.
 */
function reachedFrom(root, docs, roots) {
  const owned = Object.keys(docs).filter((path) => ownerOf(path, roots) === root);
  const seen = new Set(owned);
  const queue = [...owned];
  while (queue.length > 0) {
    const path = queue.shift();
    const owner = ownerOf(path, roots);
    for (const next of pathDependencies(path, docs[path], owner, docs[owner])) {
      if (Object.hasOwn(docs, next) && !seen.has(next)) {
        seen.add(next);
        queue.push(next);
      }
    }
  }
  const reached = new Map();
  for (const path of seen) {
    const found = packageOf(docs[path], docs[ownerOf(path, roots)]);
    if (found !== undefined) {
      reached.set(found.name, [
        ...(reached.get(found.name) ?? []),
        { path, version: found.version },
      ]);
    }
  }
  return reached;
}

/**
 * What's wrong, one line each; empty when nothing is. Each argument maps a path from the
 * repository's root to a file's text: `manifests`, the two that pin azalea; `lockfiles`, the
 * three workspaces', each its workspace's whose root manifest stands in its folder; `others`,
 * the roots that carry the patch but name no azalea (fuzz/'s); `members`, every member's
 * manifest the roots list; `configs`, cargo's configuration files. `refused` holds what
 * reading the members refused (`memberManifests()`), which comes first.
 */
export function problems(
  manifests,
  lockfiles,
  others = {},
  { members = {}, configs = {}, refused = [] } = {},
) {
  const found = [...refused];
  const pin = { rev: undefined, version: undefined };
  const all = { ...manifests, ...others, ...members };
  const docs = Object.fromEntries(Object.entries(all).map(([path, text]) => [path, toml(text)]));
  const folders = new Set(Object.keys(all).map(folderOf));
  const roots = Object.keys({ ...manifests, ...others });
  for (const [path, doc] of Object.entries(docs)) {
    found.push(...doc.refused.map((refusal) => `${path} ${refusal}`));
    const pins = Object.hasOwn(manifests, path);
    let required = Object.hasOwn(others, path);
    if (pins) {
      const named = azaleaRequirements(doc);
      if (named.length === 0) {
        found.push(`${path}: names no azalea`);
      }
      for (const requirement of named) {
        found.push(...requirementProblems(path, requirement, pin));
      }
      required = named.some(({ git }) => git === AZALEA_GIT);
    }
    const member = Object.hasOwn(members, path) && !roots.includes(path);
    found.push(...manifestProblems(path, doc, member));
    found.push(...dependencyProblems(path, doc, folders, pins));
    found.push(...patchProblems(path, doc, required));
  }
  for (const [path, text] of Object.entries(configs)) {
    const doc = toml(text);
    found.push(...doc.refused.map((refusal) => `${path} ${refusal}`));
    found.push(...configProblems(path, doc));
  }
  for (const [path, text] of Object.entries(lockfiles)) {
    found.push(...layoutProblems(path, text));
    const reached = reachedFrom(manifestIn(folderOf(path)), docs, roots);
    found.push(...lockProblems(path, text, pin, reached));
  }
  return found;
}

/**
 * Cargo's configuration files for these manifests: `.cargo/config.toml` and `.cargo/config`
 * in each one's folder and every folder above it, up to the repository's root. Cargo reads
 * them from the folder it runs in upward, and these are the folders it runs in here.
 */
export function configPaths(manifests) {
  const folders = new Set();
  for (const manifest of manifests) {
    for (let folder = folderOf(manifest); ; folder = folderOf(folder)) {
      folders.add(folder);
      if (folder === "") {
        break;
      }
    }
  }
  return [...folders]
    .sort()
    .flatMap((folder) =>
      [".cargo/config.toml", ".cargo/config"].map((file) =>
        folder === "" ? file : `${folder}/${file}`,
      ),
    );
}

/**
 * The manifests of the members the root manifest at `root` (its text, `text`) lists in
 * `workspace.members`, in every form TOML writes it, as cargo expands them: a folder, or every
 * folder with a manifest in `<folder>/*`; `base` is the repository's root on disk. Returns them
 * as `paths`, from the repository's root, and what it refuses as `refused`, one line each.
 * Throws on a pattern it can't expand, so no member goes unread.
 */
export function memberManifests(root, text, base = ".") {
  const listed = under(toml(text), ["workspace", "members"]).flatMap(({ path, value }) => {
    if (path.length !== 2 || value.kind !== "array") {
      throw new Error(`${root}: workspace.members isn't an array`);
    }
    return value.items;
  });
  const paths = [];
  const refused = [];
  for (const item of listed) {
    if (item.kind !== "string" || !item.plain) {
      throw new Error(`${root}: a member isn't a string the script reads`);
    }
    const member = `${root}: the member ${item.text}`;
    const behind = (link) =>
      `${member} lies behind a link, ${link}: the script reads no member through one, and cargo follows it`;
    const pattern = resolved(folderOf(root), item.text);
    const folders = [];
    if (pattern?.endsWith("/*") && !/[*?[\]]/.test(pattern.slice(0, -2))) {
      const parent = pattern.slice(0, -2);
      const link = linkOn(base, parent);
      if (link !== undefined) {
        refused.push(behind(link));
        continue;
      }
      const entries = readdirSync(join(base, parent), { withFileTypes: true });
      for (const entry of entries.sort(byName)) {
        const at = `${parent}/${entry.name}`;
        if (entry.isSymbolicLink()) {
          refused.push(behind(at));
        } else if (entry.isDirectory()) {
          folders.push(at);
        } else {
          refused.push(
            `${member} matches ${at}, which is no folder: a member's pattern may match folders alone`,
          );
        }
      }
    } else if (pattern === undefined || /[*?[\]]/.test(pattern)) {
      throw new Error(`${root}: the member ${item.text} isn't a pattern the script expands`);
    } else {
      folders.push(pattern);
    }
    for (const folder of folders) {
      const manifest = manifestIn(folder);
      const link = linkOn(base, manifest);
      if (link !== undefined) {
        refused.push(behind(link));
      } else if (lstatSync(join(base, manifest), { throwIfNoEntry: false })?.isFile()) {
        paths.push(manifest);
      } else {
        refused.push(`${member} has no manifest at ${manifest}, which cargo refuses too`);
      }
    }
  }
  return { paths, refused };
}

/** Orders folder entries by their names, as `Array.prototype.sort` orders strings. */
function byName(a, b) {
  if (a.name === b.name) {
    return 0;
  }
  return a.name < b.name ? -1 : 1;
}

/**
 * The first folder or file on the way from the repository's root (`base` on disk) to `path`,
 * itself included, that is a link (a junction on Windows too), from the root; undefined where
 * none is.
 */
function linkOn(base, path) {
  const parts = path.split("/");
  for (let end = 1; end <= parts.length; end++) {
    const at = parts.slice(0, end).join("/");
    if (lstatSync(join(base, at), { throwIfNoEntry: false })?.isSymbolicLink()) {
      return at;
    }
  }
  return undefined;
}

/**
 * Reads the repository's own files as `problems()` takes them, from its root on disk (`base`,
 * the working folder by default).
 */
export function repository(base = ".") {
  const read = (paths) =>
    Object.fromEntries(paths.map((path) => [path, readFileSync(join(base, path), "utf8")]));
  const roots = [...MANIFESTS, ...ALSO_PATCHED];
  const listed = roots.map((root) =>
    memberManifests(root, readFileSync(join(base, root), "utf8"), base),
  );
  const members = listed.flatMap(({ paths }) => paths).filter((path) => !roots.includes(path));
  const configs = configPaths([...roots, ...members]).filter((path) =>
    existsSync(join(base, path)),
  );
  return [
    read(MANIFESTS),
    read(LOCKFILES),
    read(ALSO_PATCHED),
    {
      members: read(members),
      configs: read(configs),
      refused: listed.flatMap(({ refused }) => refused),
    },
  ];
}
