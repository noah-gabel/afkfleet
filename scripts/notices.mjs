// Writes the licence notices of everything the desktop app's installer puts on a PC, into
// target/notices/THIRD-PARTY-NOTICES.md, which is installed beside the exe (ADR-0020, S110).
//
//   node scripts/notices.mjs        (the installer's `beforeBuildCommand`, scripts/app-installer.mjs)
//
// The file is written at each installer's build and never committed: what's in it is read from that
// very build, so it can't fall behind a lock file.
// - **The page:** this script runs Vite's build itself and asks it which files ended up in the
//   bundle: the modules its chunks hold, the assets' own files, and what the stylesheets import.
//   Each belongs to an npm package, whose licence files are copied as they are.
// - **The exe:** `cargo tree` names the crates that are linked into it, with the features
//   `tauri build` turns on and without the procedural macros and build scripts, which only run
//   while it's built. cargo-about finds their licence files (apps/desktop/src-tauri/about.toml).
// - **The rest:** what neither names, in `apps/desktop/notices/`: Rust's standard library, the
//   WebView2 loader, NSIS, and the texts of crates that ship none, from their own repositories.
//   And shadcn/ui's, from the repository's THIRD-PARTY-NOTICES.md, as its components are our files.
//
// The page is refused, and so there's no installer, if anything of the new interface is in it, which
// no release holds before its switch (scripts/next-guard.mjs, ADR-0083).
//
// Above all of it stands the permission to combine afkfleet with the WebView2 loader, which comes
// without its source: the README's own words, read from there, so that the two never differ.
//
// It fails, naming what's wrong, at a package or crate without a licence text, under a licence that
// isn't known to fit GPL-3.0-or-later, or used under Apache-2.0 before anybody looked for the NOTICE
// file that licence wants copied. So an app with something unnamed in it has no installer, and CI's
// tauri-build job builds one on every pull request.
//
// Exit codes: 0 written, 1 refused or failed, 2 usage error. It needs `pnpm install` and cargo-about
// at CARGO_ABOUT's version. Tests: scripts/notices.test.mjs, which builds the page too.
import { spawnSync } from "node:child_process";
import { mkdirSync, readdirSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import process from "node:process";
import { fileURLToPath, pathToFileURL } from "node:url";

import { refuseNext } from "./next-guard.mjs";

export const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

/** The file's name, here and beside the exe. */
export const NOTICES = "THIRD-PARTY-NOTICES.md";

/** Where it's written. scripts/app-installer.mjs takes it from there. */
export const OUTPUT = path.join("target", "notices", NOTICES);

/** The one version of cargo-about, which CI's and the release's installer jobs install. */
export const CARGO_ABOUT = "0.9.2";

const APP = path.join("apps", "desktop");
const MANIFEST = path.join(APP, "src-tauri", "Cargo.toml");
const TEXTS = path.join(APP, "notices");
const WINDOWS = "x86_64-pc-windows-msvc";

/** The licences that fit GPL-3.0-or-later: deny.toml's, CC0 as it's excepted there, and the fonts'. */
export const FITTING = [
  "MIT",
  "ISC",
  "BSD-3-Clause",
  "BSD-2-Clause",
  "Zlib",
  "Unicode-3.0",
  "Apache-2.0",
  "MPL-2.0",
  "CC0-1.0",
  "OFL-1.1",
];

/** Crates that ship no licence file, and their repository's, in apps/desktop/notices/. */
const WITHOUT_A_FILE = {
  "alloc-stdlib": "alloc-stdlib.txt",
  garde: "garde.txt",
  "ts-rs": "ts-rs.txt",
  "webview2-com": "webview2-com.txt",
  "webview2-com-sys": "webview2-com.txt",
};

/**
 * What's used under Apache-2.0. That licence wants a NOTICE file copied too, which cargo-about doesn't
 * look for; none of these has one (docs.rs, 2027-01-01). npm packages' are found by their name.
 */
const WITHOUT_A_NOTICE = ["aws-lc-sys", "backon", "dpi", "ryu", "sync_wrapper", "tao"];

/** The crate that carries Microsoft's loader, and the version whose loader was compared (below). */
const LOADER = { crate: "webview2-com-sys", version: "0.39.1", sdk: "1.0.3800.47" };

/** What Vite and its bundler put into a bundle of their own, by how the module's name begins. */
const HELPERS = [
  ["\0vite/", "vite"],
  ["\0rolldown/", "rolldown"],
];

/** A licence file of an npm package, by its name. `.spdx` files hold a form, no text. */
const LICENCE_FILE = /^(un)?licen[cs]e|^copying|^copyright|notice|third.?party/i;

/** `text` with LF line endings and no blank lines around it. */
function tidy(text) {
  return text
    .replace(/\r\n?/g, "\n")
    .replace(/^(\s*\n)+/, "")
    .trimEnd();
}

/** The npm package `file` belongs to, as its folder; null for a file of ours. */
export function packageFolder(file) {
  const plain = file.replaceAll("\\", "/").replace(/[?#].*$/, "");
  const found = /^(.*\/node_modules\/(?:@[^/]+\/)?[^/]+)\//.exec(plain);
  return found === null ? null : found[1];
}

/** The files a stylesheet imports, as it writes them. Comments don't count. */
export function imports(css) {
  const code = css.replace(/\/\*[\s\S]*?\*\//g, "");
  const names = [...code.matchAll(/@import\s+(?:url\(\s*)?(["'])(.*?)\1/g)].map(
    (found) => found[2],
  );
  return names.filter((name) => !/^(https?:)?\/\//.test(name));
}

/**
 * The Vite plugin that tells `found` the folder of every npm package the bundle has something of.
 * `helper(name)` is the folder of a bundler's own package, `resolver(config)` Vite's `@import`
 * resolver: `(environment, name, importer) => file`. `read(file)`, if given, hears of every file the
 * page was built from: what the bundler read and threw away again too, and what a stylesheet imports.
 */
export function bundledPackages({ found, helper, resolver, read = () => {} }) {
  let root = "";
  let resolve;
  return {
    name: "afkfleet:bundled-packages",
    configResolved(config) {
      root = config.root;
      resolve = resolver(config);
    },
    async generateBundle(_options, bundle) {
      const files = new Set();
      for (const output of Object.values(bundle)) {
        const own = output.type === "chunk" ? output.moduleIds : (output.originalFileNames ?? []);
        for (const file of own) {
          const known = HELPERS.find(([start]) => file.startsWith(start));
          if (known !== undefined) {
            found(helper(known[1]));
          } else if (file.startsWith("\0") && packageFolder(file) === null) {
            throw new Error(`nobody knows whose module ${JSON.stringify(file)} is (HELPERS)`);
          } else {
            files.add(path.resolve(root, file.replace(/^\0/, "")));
          }
        }
      }
      // A stylesheet is compiled as one file, whatever it imports: no chunk names those.
      const sheets = [...this.getModuleIds()].filter((id) => /\.css($|\?)/.test(id));
      const seen = new Set();
      while (sheets.length > 0) {
        const sheet = sheets.pop().replace(/\?.*$/, "");
        if (seen.has(sheet)) {
          continue;
        }
        seen.add(sheet);
        files.add(sheet);
        for (const name of imports(readFileSync(sheet, "utf8"))) {
          const file = await resolve(this.environment, name, sheet);
          if (file === undefined) {
            throw new Error(`${path.basename(sheet)} imports ${name}, which can't be found`);
          }
          sheets.push(file);
        }
      }
      for (const file of [...this.getModuleIds(), ...files]) {
        read(file);
      }
      for (const folder of [...files].map(packageFolder)) {
        if (folder !== null) {
          found(folder);
        }
      }
    },
  };
}

/**
 * Builds the page, into `outDir` or nowhere, and answers the folders of the npm packages in it.
 * Throws when anything of the new interface is in it (scripts/next-guard.mjs). `plugins` are a
 * test's, which plants something in the build.
 */
export async function buildPage(root, { outDir = null, logLevel = "info", plugins = [] } = {}) {
  const app = path.join(root, APP);
  const vite = path.join(app, "node_modules", "vite");
  const { build, createIdResolver } = await import(
    pathToFileURL(path.join(vite, "dist", "node", "index.js")).href
  );
  const folders = new Set();
  const modules = new Set();
  const built = await build({
    root: app,
    logLevel,
    build: outDir === null ? { write: false } : { outDir, emptyOutDir: true },
    plugins: [
      ...plugins,
      bundledPackages({
        found: (folder) => folders.add(realpathSync(folder)),
        read: (file) => modules.add(file),
        // The bundler is Vite's dependency, so it lies beside the real Vite.
        helper: (name) =>
          name === "vite" ? vite : path.join(path.dirname(realpathSync(vite)), name),
        // As @tailwindcss/vite resolves an `@import`.
        resolver: (config) =>
          createIdResolver(config, {
            extensions: [".css"],
            mainFields: ["style"],
            conditions: ["style", "production"],
            tryIndex: false,
            preferRelative: false,
          }),
      }),
    ],
  });
  refuseNext(root, {
    modules,
    files: [built].flat().flatMap(({ output }) =>
      output.map((file) => ({
        path: file.fileName,
        text: file.type === "chunk" ? file.code : Buffer.from(file.source).toString("latin1"),
      })),
    ),
  });
  return [...folders].sort();
}

/** The licence of `expression` something is used under: the first choice that fits; else null. */
export function usedUnder(expression) {
  const choices = expression.replace(/^\((.*)\)$/, "$1").split(/ OR |\//);
  const fitting = choices
    .map((choice) => choice.split(" AND "))
    .filter((all) => all.every((one) => FITTING.includes(one.trim())));
  const rank = (all) => Math.max(...all.map((one) => FITTING.indexOf(one.trim())));
  return fitting.sort((a, b) => rank(a) - rank(b))[0]?.map((one) => one.trim()) ?? null;
}

/** The npm packages in `folders`, each with its licence and texts; what's wrong goes to `problem`. */
export function npmParts(folders, problem) {
  return folders.map((folder) => {
    const { name, version, license } = JSON.parse(
      readFileSync(path.join(folder, "package.json"), "utf8"),
    );
    const under = typeof license === "string" ? usedUnder(license) : null;
    if (under === null) {
      problem(`${name} ${version} is under ${JSON.stringify(license)}, not known to fit the GPL`);
    }
    const files = readdirSync(folder, { withFileTypes: true })
      .filter((file) => file.isFile() && LICENCE_FILE.test(file.name))
      .filter((file) => !/\.(spdx|[cm]?[jt]sx?|json)$/i.test(file.name));
    const texts = files.map((file) => tidy(readFileSync(path.join(folder, file.name), "utf8")));
    if (texts.length === 0) {
      problem(`${name} ${version} ships no licence file`);
    }
    return {
      name,
      version,
      licence: license,
      under: under ?? [],
      // Vite's file goes on with the licences of what Vite itself bundles, none of which is here.
      texts: name === "vite" ? texts.map((text) => tidy(text.split("\n# Licenses of")[0])) : texts,
      source: `https://www.npmjs.com/package/${name}/v/${version}`,
    };
  });
}

/** The crates in `cargo tree`'s output, `name version` each; ours, which are paths, left out. */
export function linkedCrates(tree, problem) {
  const crates = new Set();
  for (const line of tree.split("\n").filter((one) => one.trim() !== "")) {
    const found = /^(\S+) v(\S+)( \(.*\))?$/.exec(line.trim());
    if (found === null) {
      problem(`cargo tree says something unknown: ${line.trim()}`);
    } else if (found[3] === undefined || found[3] === " (*)") {
      crates.add(`${found[1]} ${found[2]}`);
    } else if (!/[\\/]/.test(found[3]) || /:\/\//.test(found[3])) {
      problem(`${found[1]} ${found[2]} isn't from crates.io:${found[3]}`);
    }
  }
  return [...crates].sort();
}

/**
 * The linked crates, each with its licences and texts out of cargo-about's JSON, `about`;
 * `text(file)` reads one of apps/desktop/notices/. What's wrong goes to `problem`.
 */
export function crateParts(linked, about, text, problem) {
  const declared = new Map(
    about.crates.map(({ package: one }) => [`${one.name} ${one.version}`, one.license]),
  );
  const found = new Map();
  for (const { id, text: words, source_path: file, used_by: users } of about.licenses) {
    for (const { crate } of users) {
      const key = `${crate.name} ${crate.version}`;
      found.set(key, [...(found.get(key) ?? []), { id, words, file }]);
    }
  }
  const unused = new Set(Object.keys(WITHOUT_A_FILE));
  const parts = linked.map((crate) => {
    const [name, version] = crate.split(" ");
    const entries = found.get(crate) ?? [];
    const texts = entries.filter(({ file }) => file !== null).map(({ words }) => tidy(words));
    const own = Object.hasOwn(WITHOUT_A_FILE, name) ? WITHOUT_A_FILE[name] : null;
    unused.delete(name);
    if (entries.length === 0) {
      problem(`cargo-about says nothing of ${crate}`);
    } else if (own !== null && texts.length > 0) {
      problem(`${crate} ships a licence file now: take it out of WITHOUT_A_FILE`);
    } else if (own === null && texts.length < entries.length) {
      problem(`cargo-about finds no licence file of ${crate}: name the file in about.toml`);
    }
    const under = [...new Set(entries.map(({ id }) => id))].sort();
    for (const id of under.filter((one) => !FITTING.includes(one))) {
      problem(`${crate} is under ${id}, not known to fit the GPL`);
    }
    if (under.includes("Apache-2.0") && !WITHOUT_A_NOTICE.includes(name)) {
      problem(`${crate} is used under Apache-2.0: look for a NOTICE file (WITHOUT_A_NOTICE)`);
    }
    return {
      name,
      version,
      licence: (declared.get(crate) ?? "").replace(/ +/g, " "),
      under,
      texts: own === null ? [...new Set(texts)] : [tidy(text(own))],
      note: own === null ? null : "ships no licence file; the text is its repository's",
      source: `https://crates.io/crates/${name}/${version}`,
    };
  });
  for (const name of unused) {
    problem(`${name} isn't in the exe any more: take it out of WITHOUT_A_FILE`);
  }
  return parts;
}

/** The permission's heading in the README and in the file: the one the GNU GPL's FAQ gives it. */
const PERMISSION = "Additional permission under GNU GPL version 3 section 7";

/**
 * The README's additional permission to our licence, as one paragraph: it lets others pass on the app
 * with Microsoft's loader in it. Only a program's own copyright holders can give one, so nobody else's
 * GPL code may come into the app: no licence of that kind is in FITTING.
 */
export function permission(readme, problem) {
  const found = new RegExp(`^### ${PERMISSION}\\n+([^\\n]+)\\n*(?:$(?![\\s\\S])|\\n#)`, "m").exec(
    readme,
  );
  if (found === null) {
    problem(`README.md has no section "${PERMISSION}" of one paragraph`);
  }
  return found?.[1] ?? "";
}

/** What neither lock file names. `text(file)` reads one of apps/desktop/notices/. */
export function otherParts({ linked, toolchain, notices, text, problem }) {
  if (!linked.includes(`${LOADER.crate} ${LOADER.version}`)) {
    problem(
      `${LOADER.crate} isn't ${LOADER.version} any more: see which WebView2 SDK its loader is from, and read that SDK's LICENSE.txt (LOADER)`,
    );
  }
  const shadcn = /^## shadcn\/ui\n[\s\S]*?```text\n([\s\S]*?)\n```$/m.exec(notices)?.[1];
  if (shadcn === undefined) {
    problem(`${NOTICES} has no section on shadcn/ui`);
  }
  const part = (name, version, under, files, source, note = null) => ({
    name,
    version,
    licence: under.join(" AND "),
    under,
    texts: files.map((file) => tidy(text(file))),
    note,
    source,
  });
  return [
    {
      ...part("shadcn/ui", "", ["MIT"], [], "https://ui.shadcn.com"),
      texts: [tidy(shadcn ?? "")],
      note: "some of the page's components are copied from it",
    },
    part(
      "Rust's standard library",
      toolchain,
      ["MIT"],
      ["rust.txt", "hashbrown.txt", "rustc-demangle.txt", "compiler-builtins.txt", "libm.txt"],
      "https://github.com/rust-lang/rust",
      "with the crates hashbrown, cfg-if, rustc-demangle and compiler-builtins in it",
    ),
    part(
      "Microsoft Edge WebView2 Loader",
      LOADER.sdk,
      ["BSD-3-Clause"],
      ["webview2-loader.txt"],
      `https://www.nuget.org/packages/Microsoft.Web.WebView2/${LOADER.sdk}`,
      "Microsoft's own build, which its SDK brings without source; see the additional permission above",
    ),
    part(
      "NSIS",
      "",
      ["Zlib"],
      ["nsis.txt"],
      "https://nsis.sourceforge.io",
      "the installer's and the uninstaller's own program; its LZMA part is under CPL-1.0, with an exception for what's packed with it",
    ),
    part(
      "nsis_tauri_utils",
      "",
      ["MIT"],
      ["nsis-tauri-utils.txt"],
      "https://github.com/tauri-apps/nsis-tauri-utils",
      "a plugin of the installer's",
    ),
  ];
}

/** `name version`, or the name alone. */
function label({ name, version }) {
  return version === "" ? name : `${name} ${version}`;
}

/** The whole file. Each text is there once, above it everything it's the text of. */
export function render({ version, sections, granted }) {
  const lines = [
    "# Third-party notices",
    "",
    `afkfleet ${version}, the desktop app. Its own licence, the GNU General Public License, version 3 or later, is in LICENSE.txt beside this file, and its source is at <https://github.com/noah-gabel/afkfleet>.`,
    "",
    `## ${PERMISSION}`,
    "",
    granted,
    "",
    "## The work of others",
    "",
    "It's built with the work of many others, which stays under their own licences. First comes what's in it, with where its source is; then every licence's text and notices, as they come with it. Of several licences to choose from, the one it's used under is named behind the arrow.",
  ];
  const texts = new Map();
  for (const { title, parts } of sections) {
    lines.push("", `## ${title}`, "");
    for (const part of parts) {
      const under = part.under.join(" AND ");
      const licence = part.licence === under ? under : `${part.licence} → ${under}`;
      const note = part.note ? ` (${part.note})` : "";
      lines.push(`- ${label(part)}: ${licence}, <${part.source}>${note}`);
      for (const text of part.texts) {
        texts.set(text, [...(texts.get(text) ?? []), label(part)]);
      }
    }
  }
  lines.push("", "## The texts");
  for (const [text, users] of texts) {
    // A fence longer than any in the text, so that no text ends its own block.
    const longest = Math.max(2, ...[...text.matchAll(/`+/g)].map((run) => run[0].length));
    const fence = "`".repeat(longest + 1);
    lines.push("", `### ${[...new Set(users)].join(", ")}`, "", `${fence}text`, text, fence);
  }
  return `${lines.join("\n")}\n`;
}

/** How many parts are used under each licence, the most first: `MIT 250, ISC 5`. */
export function counts(parts) {
  const by = new Map();
  for (const id of parts.flatMap(({ under }) => under)) {
    by.set(id, (by.get(id) ?? 0) + 1);
  }
  const sorted = [...by].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]));
  return sorted.map(([id, number]) => `${id} ${number}`).join(", ");
}

/** The `cargo tree` arguments: the crates linked into the exe as `tauri build` builds it. */
export const TREE_ARGS = [
  "tree",
  "--locked",
  "--color",
  "never",
  "--package",
  "afkfleet-desktop",
  "--features",
  "tauri/custom-protocol",
  "--edges",
  "normal,no-proc-macro",
  "--target",
  WINDOWS,
  "--prefix",
  "none",
  "--format",
  "{p}",
];

/** Runs `program` at the repository's root and answers its output; fails as it fails. */
function output(root, program, args) {
  const result = spawnSync(program, args, {
    cwd: root,
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
    stdio: ["ignore", "pipe", "inherit"],
  });
  if (result.error !== undefined || result.status !== 0) {
    throw new Error(`${program} ${args[0]} failed: ${result.error?.code ?? result.status}`);
  }
  return result.stdout;
}

/** cargo-about's JSON. It reads the crates cargo has fetched, and nothing from the network. */
function cargoAbout(root) {
  let version = "";
  try {
    version = output(root, "cargo-about", ["--version"]).trim();
  } catch {
    // Said below: it isn't there.
  }
  if (version !== `cargo-about ${CARGO_ABOUT}`) {
    throw new Error(
      `cargo-about ${CARGO_ABOUT} isn't installed: cargo install --locked cargo-about@${CARGO_ABOUT}`,
    );
  }
  output(root, "cargo", ["fetch", "--locked"]);
  const file = path.join(root, "target", "notices", "cargo-about.json");
  const args = ["generate", "--frozen", "--fail", "--format", "json", "--manifest-path", MANIFEST];
  output(root, "cargo-about", [...args, "--output-file", file]);
  return JSON.parse(readFileSync(file, "utf8"));
}

/** The workspace's version, out of the root Cargo.toml. */
function workspaceVersion(root) {
  const toml = readFileSync(path.join(root, "Cargo.toml"), "utf8");
  return /^\[workspace\.package\]$[\s\S]*?^version = "([^"]+)"$/m.exec(toml)[1];
}

async function main(args) {
  if (args.length > 0) {
    process.stderr.write("usage: node scripts/notices.mjs\n");
    return 2;
  }
  const folder = path.dirname(path.join(ROOT, OUTPUT));
  mkdirSync(folder, { recursive: true });
  rmSync(path.join(ROOT, OUTPUT), { force: true });

  const problems = [];
  const problem = (one) => problems.push(one);
  const read = (file) => readFileSync(path.join(ROOT, file), "utf8");
  const text = (file) => read(path.join(TEXTS, file));
  const about = cargoAbout(ROOT);
  const linked = linkedCrates(output(ROOT, "cargo", TREE_ARGS), problem);
  const page = await buildPage(ROOT, { outDir: path.join(ROOT, APP, "dist") });
  const toolchain = /^channel = "([^"]+)"$/m.exec(read("rust-toolchain.toml"))[1];
  const granted = permission(read("README.md"), problem);
  const sections = [
    { title: "In the page", parts: npmParts(page, problem) },
    { title: "In the program", parts: crateParts(linked, about, text, problem) },
    {
      title: "In neither list of packages",
      parts: otherParts({ linked, toolchain, notices: read(NOTICES), text, problem }),
    },
  ];
  if (problems.length > 0) {
    process.stderr.write(`no licence notices, so no installer:\n- ${problems.join("\n- ")}\n`);
    return 1;
  }
  writeFileSync(
    path.join(ROOT, OUTPUT),
    render({ version: workspaceVersion(ROOT), sections, granted }),
  );
  for (const { title, parts } of sections) {
    process.stdout.write(`${title}: ${parts.length} (${counts(parts)})\n`);
  }
  return 0;
}

if (process.argv[1] !== undefined && import.meta.url === pathToFileURL(process.argv[1]).href) {
  process.exitCode = await main(process.argv.slice(2)).catch((error) => {
    process.stderr.write(`${error.message}\n`);
    return 1;
  });
}
