// Tests for scripts/notices.mjs (ADR-0020, S110): the licence notices the installer puts beside the
// exe. The page is built for real here, so a new npm package without a licence text is red in
// `just scripts-test`; the crates' side needs cargo and cargo-about, and runs with the installer.
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { afterEach, describe, it } from "node:test";

import {
  buildPage,
  bundledPackages,
  CARGO_ABOUT,
  counts,
  crateParts,
  FITTING,
  imports,
  linkedCrates,
  npmParts,
  otherParts,
  packageFolder,
  permission,
  ROOT,
  render,
  usedUnder,
} from "./notices.mjs";

/** The temporary folders made so far, removed after each test. */
const made = [];

afterEach(() => {
  for (const dir of made.splice(0)) {
    rmSync(dir, { recursive: true, force: true });
  }
});

/** A temporary folder holding `files`, each `path: text`. */
function folder(files) {
  const root = mkdtempSync(path.join(tmpdir(), "afkfleet-notices-"));
  made.push(root);
  for (const [name, text] of Object.entries(files)) {
    mkdirSync(path.dirname(path.join(root, name)), { recursive: true });
    writeFileSync(path.join(root, name), text);
  }
  return root;
}

const read = (file) => readFileSync(path.join(ROOT, file), "utf8");
const text = (file) => read(`apps/desktop/notices/${file}`);

/** What `use(problem)` says is wrong. */
function problemsOf(use) {
  const problems = [];
  use((one) => problems.push(one));
  return problems;
}

describe("the packages in a bundle", () => {
  /** The packages the plugin finds in `bundle`, its stylesheets `sheets`, by their folders' ends. */
  async function found(bundle, sheets = []) {
    const folders = new Set();
    const plugin = bundledPackages({
      found: (one) => folders.add(one.replaceAll("\\", "/").replace(/^.*node_modules\//, "")),
      helper: (name) => `/r/node_modules/${name}`,
      resolver: () => async (_environment, name, importer) =>
        name.startsWith(".") ? path.resolve(path.dirname(importer), name) : undefined,
    });
    plugin.configResolved({ root: path.resolve("/r/apps/desktop") });
    await plugin.generateBundle.call({ getModuleIds: () => sheets }, {}, bundle);
    return [...folders].sort();
  }
  const chunk = (...moduleIds) => ({ type: "chunk", moduleIds });

  it("are those of its chunks' modules and its assets, ours left out", async () => {
    const pnpm = "/r/node_modules/.pnpm";
    const bundle = {
      "a.js": chunk(
        "/r/packages/ui/src/index.ts",
        `${pnpm}/react@1.0.0/node_modules/react/index.js`,
        `\0${pnpm}/@a+b@1.0.0/node_modules/@a/b/lib/x.js?commonjs-es-import`,
      ),
      "font.woff2": {
        type: "asset",
        originalFileNames: ["../../node_modules/.pnpm/f@1.0.0/node_modules/@font/face/f.woff2"],
      },
      "a.css": { type: "asset", originalFileNames: ["index.html"] },
    };

    assert.deepEqual(await found(bundle), ["@a/b", "@font/face", "react"]);
  });

  it("are the bundler's own too, where it put helpers of its own in", async () => {
    const bundle = { "a.js": chunk("\0vite/preload-helper.js", "\0rolldown/runtime.js") };

    assert.deepEqual(await found(bundle), ["rolldown", "vite"]);
    await assert.rejects(found({ "a.js": chunk("\0other/helper.js") }), /nobody knows whose/);
  });

  it("are what its stylesheets import, and what those import", async () => {
    const root = folder({
      "src/app.css": '@import "../node_modules/one/index.css" layer(base);\n',
      "node_modules/one/index.css": "@import url('../two/theme.css');",
      "node_modules/two/theme.css": ":root {}",
      "src/lost.css": '@import "gone";',
    });

    assert.deepEqual(await found({}, [path.join(root, "src/app.css")]), ["one", "two"]);
    await assert.rejects(found({}, [path.join(root, "src/lost.css")]), /imports gone/);
  });

  it("have a folder, scoped or not, on Windows too", () => {
    assert.equal(packageFolder("C:\\r\\node_modules\\a\\b.js"), "C:/r/node_modules/a");
    assert.equal(
      packageFolder("/r/node_modules/a/node_modules/@b/c/d.js?x"),
      "/r/node_modules/a/node_modules/@b/c",
    );
    assert.equal(packageFolder("/r/packages/ui/src/index.ts"), null);
  });

  it("aren't those a comment or an address on the web names", () => {
    const css = '/* @import "a"; */ @import "b" source("."); @import url("https://example.com/c");';

    assert.deepEqual(imports(css), ["b"]);
  });
});

describe("an npm package", () => {
  const one = (files, manifest = { license: "MIT" }) =>
    folder({
      "package.json": JSON.stringify({ name: "a", version: "1.0.0", ...manifest }),
      ...files,
    });

  it("brings its licence and its notice, as they are", () => {
    const where = one({
      "LICENSE.md": "the licence\r\n",
      NOTICE: "the notice\n",
      "LICENSE.spdx": "x",
      "notice.js": "x",
    });
    const parts = [];

    const problems = problemsOf((problem) => parts.push(...npmParts([where], problem)));

    assert.deepEqual(problems, []);
    assert.deepEqual([...parts[0].texts].sort(), ["the licence", "the notice"]);
    assert.deepEqual(parts[0].under, ["MIT"]);
  });

  it("is refused without a licence file, or under a licence nobody knows to fit", () => {
    const none = problemsOf((problem) => npmParts([one({})], problem));
    const unfit = one({ LICENSE: "x" }, { license: "SSPL-1.0" });
    const unnamed = one({ LICENSE: "x" }, {});

    assert.deepEqual(none, ["a 1.0.0 ships no licence file"]);
    assert.match(
      problemsOf((problem) => npmParts([unfit], problem)).join(),
      /"SSPL-1.0", not known/,
    );
    assert.match(problemsOf((problem) => npmParts([unnamed], problem)).join(), /not known to fit/);
  });

  it("is used under the first of its licences that fits", () => {
    assert.deepEqual(usedUnder("Apache-2.0 OR MIT"), ["MIT"]);
    assert.deepEqual(usedUnder("(SSPL-1.0 OR ISC)"), ["ISC"]);
    assert.deepEqual(usedUnder("MIT AND BSD-3-Clause"), ["MIT", "BSD-3-Clause"]);
    assert.equal(usedUnder("MIT AND SSPL-1.0"), null);
  });
});

describe("the crates in the exe", () => {
  const entry = (crate, id, file = "LICENSE", words = `${crate}'s`) => {
    const [name, version] = crate.split(" ");
    return { id, text: words, source_path: file, used_by: [{ crate: { name, version } }] };
  };
  const about = (...licenses) => ({
    crates: licenses.map(({ id, used_by: [{ crate }] }) => ({
      package: { ...crate, license: id },
    })),
    licenses,
  });
  /** The crates with a text of our own, which the exe must hold. */
  const OWN = [
    "alloc-stdlib 1.0.0",
    "garde 1.0.0",
    "ts-rs 1.0.0",
    "webview2-com 1.0.0",
    "webview2-com-sys 1.0.0",
  ];
  const own = OWN.map((crate) => entry(crate, "MIT", null));
  const check = (linked, ...licenses) => {
    const parts = [];
    const problems = problemsOf((problem) =>
      parts.push(
        ...crateParts([...linked, ...OWN], about(...licenses, ...own), (file) => file, problem),
      ),
    );
    return { parts, problems };
  };

  it("are cargo tree's, once each, without ours", () => {
    const tree =
      "afkfleet-desktop v0.1.0 (C:\\path\\to\\afkfleet)\nb v2.0.0\na v1.0.0\nb v2.0.0 (*)\n";

    assert.deepEqual(
      problemsOf((problem) =>
        assert.deepEqual(linkedCrates(tree, problem), ["a 1.0.0", "b 2.0.0"]),
      ),
      [],
    );
    const odd = "a v1.0.0 (https://example.com/a#abc)\nwarning: x\n";
    assert.equal(problemsOf((problem) => linkedCrates(odd, problem)).length, 2);
  });

  it("have the texts cargo-about found, and ours where a crate ships none", () => {
    const { parts, problems } = check(
      ["a 1.0.0"],
      entry("a 1.0.0", "MIT"),
      entry("a 1.0.0", "ISC"),
    );

    assert.deepEqual(problems, []);
    assert.deepEqual(
      [parts[0].under, parts[0].texts, parts[0].note],
      [["ISC", "MIT"], ["a 1.0.0's"], null],
    );
    assert.deepEqual(parts[2].texts, ["garde.txt"]);
    const spaced = check(["a 1.0.0"], entry("a 1.0.0", "MIT  OR  ISC")).parts[0];
    assert.equal(spaced.licence, "MIT OR ISC");
    assert.match(parts[2].note, /ships no licence file/);
  });

  it("are refused when the file would miss one, or its text", () => {
    for (const [linked, licenses, message] of [
      [["a 1.0.0"], [], /says nothing of a 1\.0\.0/],
      [["a 1.0.1"], [entry("a 1.0.0", "MIT")], /says nothing of a 1\.0\.1/],
      [["a 1.0.0"], [entry("a 1.0.0", "MIT", null)], /no licence file of a 1\.0\.0/],
      [
        ["a 1.0.0"],
        [entry("a 1.0.0", "MIT"), entry("a 1.0.0", "ISC", null)],
        /no licence file of a/,
      ],
      [["a 1.0.0"], [entry("a 1.0.0", "SSPL-1.0")], /SSPL-1\.0, not known to fit/],
      [["a 1.0.0"], [entry("a 1.0.0", "Apache-2.0")], /look for a NOTICE file/],
      [[], [entry("garde 1.0.0", "MIT")], /garde 1\.0\.0 ships a licence file now/],
    ]) {
      const { problems } = check(linked, ...licenses);

      assert.equal(problems.length, 1, problems.join());
      assert.match(problems[0], message);
    }
    const gone = problemsOf((problem) => crateParts([], about(), (file) => file, problem));
    assert.equal(gone.length, 5);
    assert.match(gone[0], /isn't in the exe any more/);
  });
});

describe("the file", () => {
  const part = (name, texts, more = {}) => ({
    name,
    version: "1.0.0",
    licence: "MIT",
    under: ["MIT"],
    texts,
    note: null,
    source: `https://example.com/${name}`,
    ...more,
  });

  it("names every part, and holds each text once, in a fence no text ends", () => {
    const parts = [
      part("a", ["same"]),
      part("b", ["same", "with ```text\nin it"], { licence: "Apache-2.0 OR MIT", note: "a note" }),
    ];

    const file = render({
      version: "0.1.0",
      sections: [{ title: "In the page", parts }],
      granted: "Go on.",
    });

    assert.match(file, /^afkfleet 0\.1\.0, the desktop app/m);
    assert.match(
      file,
      /\n\n## Additional permission under GNU GPL version 3 section 7\n\nGo on\.\n\n## The work of others\n\n/,
    );
    assert.match(file, /^- a 1\.0\.0: MIT, <https:\/\/example\.com\/a>$/m);
    assert.match(
      file,
      /^- b 1\.0\.0: Apache-2\.0 OR MIT → MIT, <https:\/\/example\.com\/b> \(a note\)$/m,
    );
    assert.match(file, /^### a 1\.0\.0, b 1\.0\.0\n\n```text\nsame\n```$/m);
    assert.match(file, /^### b 1\.0\.0\n\n````text\nwith ```text\nin it\n````$/m);
    assert.equal(counts([...parts, part("c", [], { under: ["ISC"] })]), "MIT 2, ISC 1");
  });
});

describe("the repository", () => {
  const LOADER = "webview2-com-sys 0.39.1";
  const others = (linked, problem) =>
    otherParts({
      linked,
      toolchain: "nightly",
      notices: read("THIRD-PARTY-NOTICES.md"),
      text,
      problem,
    });

  it("builds a page whose every package has its licence", async () => {
    const parts = [];
    const problems = [];
    parts.push(
      ...npmParts(await buildPage(ROOT, { logLevel: "silent" }), (one) => problems.push(one)),
    );

    assert.deepEqual(problems, []);
    const names = parts.map(({ name }) => name);
    for (const name of ["react", "@tauri-apps/api", "tailwindcss", "sonner", "vite", "rolldown"]) {
      assert.ok(names.includes(name), name);
    }
    // The stylesheets import the fonts, and nothing else of them is a module.
    assert.ok(
      names.includes("@fontsource-variable/geist") && names.includes("@fontsource/ibm-plex-mono"),
    );
    assert.ok(!names.includes("vitest") && !names.includes("typescript"));
  });

  it("holds the texts of what neither list of packages names, and no others", () => {
    assert.deepEqual(
      problemsOf((problem) => others([LOADER], problem)),
      [],
    );
    const used = new Set();
    otherParts({
      linked: [LOADER],
      toolchain: "",
      notices: "",
      text: (file) => used.add(file) && "",
      problem() {},
    });
    for (const crate of ["alloc-stdlib", "garde", "ts-rs", "webview2-com"]) {
      used.add(`${crate}.txt`);
    }
    assert.deepEqual(readdirSync(path.join(ROOT, "apps/desktop/notices")).sort(), [...used].sort());
  });

  it("permits combining it with Microsoft's loader, and with nothing else, in the README's words", () => {
    // The wording of the GNU GPL's FAQ (#GPLIncompatibleLibs), without its sentence on the library's
    // source, which Microsoft doesn't give, and without modified versions of the library: the
    // maintainer's limits (ADR-0020, S110). A change to it is theirs to make.
    const words =
      "If you modify this Program, or any covered work, by linking or combining it with the Microsoft Edge WebView2 Loader, as Microsoft publishes it in its WebView2 SDK, containing parts covered by the terms of that SDK's license (BSD-3-Clause), the licensors of this Program grant you additional permission to convey the resulting work. This permission covers that loader and nothing else.";

    const problems = [];
    const granted = permission(read("README.md"), (one) => problems.push(one));

    assert.deepEqual(problems, []);
    assert.equal(granted, words);
  });

  it("makes no file without the permission, or with a longer one than it reads", () => {
    const heading = "### Additional permission under GNU GPL version 3 section 7";
    for (const readme of ["", `${heading}\n`, `${heading}\nOne.\n\nTwo.\n`]) {
      const problems = problemsOf((problem) => permission(readme, problem));
      assert.equal(problems.length, 1, JSON.stringify(readme));
      assert.match(problems[0], /README\.md has no section/);
    }
    assert.deepEqual(
      problemsOf((problem) => permission(`${heading}\nOne.\n\n## Next\n`, problem)),
      [],
    );
  });

  it("takes nobody else's GPL code into the exe, which no permission of ours could cover", () => {
    const toml = read("apps/desktop/src-tauri/about.toml");

    assert.doesNotMatch(toml.replace(/^\s*#.*$/gm, ""), /GPL/);
    assert.ok(!FITTING.some((id) => id.includes("GPL")));
  });

  it("wants the WebView2 loader's notice read again when its crate moves", () => {
    const problems = problemsOf((problem) => others(["webview2-com-sys 0.40.0"], problem));

    assert.equal(problems.length, 1);
    assert.match(problems[0], /which WebView2 SDK its loader is from/);
  });

  it("takes no licence into the exe that deny.toml doesn't", () => {
    const list = (toml, name) =>
      [...new RegExp(`^${name} = \\[([^\\]]*)\\]`, "m").exec(toml)[1].matchAll(/"([^"]+)"/g)].map(
        (one) => one[1],
      );
    const allowed = list(read("deny.toml"), "allow");
    const accepted = list(read("apps/desktop/src-tauri/about.toml"), "accepted");

    assert.deepEqual([...accepted].sort(), [...allowed].sort());
  });

  it("installs this cargo-about wherever an installer is built, and names it to developers", () => {
    for (const [file, name] of [
      [".github/workflows/ci.yml", "tauri-build"],
      [".github/workflows/release.yml", "installer"],
    ]) {
      const job = new RegExp(`^  ${name}:\\n(?:(?:    .*|\\s*|  #.*)\\n)*`, "m").exec(
        read(file),
      )[0];
      assert.ok(job.includes("- run: just app-installer"), file);
      assert.match(
        job,
        new RegExp(`tool: .*,cargo-about@${CARGO_ABOUT.replaceAll(".", "\\.")}(,|$)`, "m"),
      );
    }
    assert.ok(read("docs/development.md").includes(`cargo-about@${CARGO_ABOUT}`));
  });
});
