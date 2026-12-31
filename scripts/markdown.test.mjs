// Tests for scripts/markdown.mjs, the docs' checks' Markdown reader (ADR-0022, S45, S49).
// Run with `just scripts-test`.
import assert from "node:assert/strict";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { dirname, join, normalize } from "node:path";
import { describe, it } from "node:test";

import { workspaceVersion } from "./deploy-bundle.mjs";
import { fences, headings, inlineCode, links, sections, slug } from "./markdown.mjs";
import { ROOT } from "./threat-model-citations.mjs";

/** The guides whose links must resolve, from the repository's root. */
const GUIDES = [
  "README.md",
  "docs/README.md",
  "docs/development.md",
  "docs/runbook.md",
  "docs/using-the-app.md",
  "docs/releasing.md",
  "docs/scripting.md",
  "docs/dod/phase-12.md",
];

/**
 * The links in `file` (from the repository's root) that don't resolve: a relative link
 * to a missing file, or to a Markdown file's anchor it doesn't have.
 */
function brokenLinks(file) {
  const broken = [];
  for (const { target, line } of links(readFileSync(join(ROOT, file), "utf8"))) {
    if (/^[a-z]+:/i.test(target)) {
      continue;
    }
    const [path, anchor] = target.split("#");
    const linked = path === "" ? file : normalize(join(dirname(file), path));
    if (!existsSync(join(ROOT, linked))) {
      broken.push(`${file}:${line}: ${target}`);
    } else if (anchor !== undefined && linked.endsWith(".md")) {
      const found = headings(readFileSync(join(ROOT, linked), "utf8")).map((h) => h.slug);
      if (!found.includes(anchor)) {
        broken.push(`${file}:${line}: ${target}`);
      }
    }
  }
  return broken;
}

/** The index of `docs/`, from the repository's root (P12.8, S53). */
const INDEX = "docs/README.md";

/** Every Markdown file at the top of `docs/` but the index, from the repository's root. */
function documents() {
  return readdirSync(join(ROOT, "docs"), { withFileTypes: true })
    .filter((entry) => entry.isFile() && entry.name.endsWith(".md"))
    .map((entry) => `docs/${entry.name}`)
    .filter((file) => file !== INDEX)
    .sort();
}

/** Every folder under `docs/`, with its closing slash, from the repository's root. */
function folders() {
  return readdirSync(join(ROOT, "docs"), { withFileTypes: true })
    .filter((entry) => entry.isDirectory())
    .map((entry) => `docs/${entry.name}/`)
    .sort();
}

/** The files `INDEX` links to, from the repository's root. */
function indexed() {
  return new Set(
    links(readFileSync(join(ROOT, INDEX), "utf8"))
      .map(({ target }) => target.split("#")[0])
      .filter((path) => path !== "" && !/^[a-z]+:/i.test(path))
      .map((path) => normalize(join(dirname(INDEX), path)).replaceAll("\\", "/")),
  );
}

describe("slug", () => {
  it("makes GitHub's anchors: lower case, punctuation dropped, each space a hyphen", () => {
    assert.equal(slug("The keys' copy"), "the-keys-copy");
    assert.equal(
      slug("When a service won't start or keeps restarting"),
      "when-a-service-wont-start-or-keeps-restarting",
    );
    assert.equal(slug("Running `setup.sh` (as root)"), "running-setupsh-as-root");
    assert.equal(slug("A [linked](other.md#x) heading"), "a-linked-heading");
    assert.equal(slug("snake_case and - hyphens"), "snake_case-and---hyphens");
  });
});

describe("headings", () => {
  it("are read outside fences, a repeated anchor numbered as GitHub numbers it", () => {
    const markdown = [
      "# Title",
      "",
      "## Steps",
      "```sh",
      "# not a heading",
      "```",
      "### Steps ##",
      "####### seven is text",
      "#also text",
    ].join("\n");

    assert.deepEqual(headings(markdown), [
      { level: 1, text: "Title", slug: "title", line: 1 },
      { level: 2, text: "Steps", slug: "steps", line: 3 },
      { level: 3, text: "Steps", slug: "steps-1", line: 7 },
    ]);
  });
});

describe("fences", () => {
  it("reads each block's language, its lines without the fence's indent, and the line before it", () => {
    const markdown = [
      "Intro.",
      "",
      "> a marker",
      "```sh",
      "one",
      "```",
      "1. A step:",
      "   ```ini",
      "   KEY=value",
      "     indented",
      "   ```",
      "",
      "````text",
      "```",
      "````",
    ].join("\n");

    assert.deepEqual(fences(markdown), [
      {
        info: "sh",
        line: 4,
        closed: true,
        body: [{ line: 5, text: "one" }],
        before: { line: 3, text: "> a marker" },
      },
      {
        info: "ini",
        line: 8,
        closed: true,
        body: [
          { line: 9, text: "KEY=value" },
          { line: 10, text: "  indented" },
        ],
        before: { line: 7, text: "1. A step:" },
      },
      {
        info: "text",
        line: 13,
        closed: true,
        body: [{ line: 14, text: "```" }],
        before: { line: 11, text: "```" },
      },
    ]);
  });

  it("reads ~~~ fences too, each closed only by its own kind", () => {
    const markdown = ["~~~sh", "sh setup.sh check", "```", "~~", "~~~~", "`inline` outside"].join(
      "\n",
    );

    assert.deepEqual(fences(markdown), [
      {
        info: "sh",
        line: 1,
        closed: true,
        body: [
          { line: 2, text: "sh setup.sh check" },
          { line: 3, text: "```" },
          { line: 4, text: "~~" },
        ],
        before: null,
      },
    ]);
    assert.deepEqual(inlineCode(markdown), [{ code: "inline", line: 6 }]);
  });

  it("says when a block is never closed, and gives no line before the first", () => {
    const [block] = fences("```\nopen");

    assert.equal(block.info, "");
    assert.equal(block.closed, false);
    assert.equal(block.before, null);
    assert.deepEqual(block.body, [{ line: 2, text: "open" }]);
  });
});

describe("links and inline code", () => {
  it("are read outside fences, a link inside inline code not counting", () => {
    const markdown = [
      "See [the guide](using-the-app.md#start) and `[not](a-link.md)`, then `sh setup.sh check`.",
      "```sh",
      "[no](link.md) `no`",
      "```",
      "![an image](shot.png)",
    ].join("\n");

    assert.deepEqual(links(markdown), [
      { text: "the guide", target: "using-the-app.md#start", line: 1 },
      { text: "an image", target: "shot.png", line: 5 },
    ]);
    assert.deepEqual(inlineCode(markdown), [
      { code: "[not](a-link.md)", line: 1 },
      { code: "sh setup.sh check", line: 1 },
    ]);
  });
});

describe("sections", () => {
  it("hold each heading's lines until the next heading of its level or a higher one", () => {
    const markdown = [
      "## One",
      "a",
      "### Inner",
      "b",
      "```sh",
      "## not a heading",
      "```",
      "## Two",
      "c",
    ].join("\n");
    const found = sections(markdown);

    assert.deepEqual(found.get("one"), {
      level: 2,
      line: 1,
      text: ["a", "### Inner", "b", "```sh", "## not a heading", "```"].join("\n"),
    });
    assert.equal(found.get("inner").text, ["b", "```sh", "## not a heading", "```"].join("\n"));
    assert.equal(found.get("two").text, "c");
  });
});

describe("the docs' index", () => {
  it("links every document at the top of docs/, and every folder under it", () => {
    const linked = indexed();

    assert.ok(documents().length > 5, documents().join(", "));
    assert.deepEqual(
      documents().filter((file) => !linked.has(file)),
      [],
    );
    assert.ok(folders().length > 3, folders().join(", "));
    assert.deepEqual(
      folders().filter((folder) => !linked.has(folder) && !linked.has(folder.slice(0, -1))),
      [],
    );
  });
});

describe("README's status line (docs/releasing.md, Each release, step 1)", () => {
  it("names the workspace's version as the released one", () => {
    const version = workspaceVersion(readFileSync(join(ROOT, "Cargo.toml"), "utf8"));
    const status = readFileSync(join(ROOT, "README.md"), "utf8")
      .split("\n")
      .filter((line) => line.startsWith("**Status:**"));

    assert.equal(status.length, 1, status.join("\n"));
    assert.ok(status[0].startsWith(`**Status:** v${version} is released`), status[0]);
  });
});

/** The guides that open with a table of contents, from the repository's root. */
const WITH_CONTENTS = [
  "README.md",
  "docs/development.md",
  "docs/runbook.md",
  "docs/scripting.md",
  "docs/using-the-app.md",
];

describe("a guide's table of contents", () => {
  for (const guide of WITH_CONTENTS) {
    it(`${guide} lists every section after it, in their order`, () => {
      const markdown = readFileSync(join(ROOT, guide), "utf8");
      const all = headings(markdown);
      const at = all.findIndex((h) => h.level === 2 && h.text === "Contents");
      assert.notEqual(at, -1, `${guide} has no "## Contents"`);
      const after = all
        .slice(at + 1)
        .filter((h) => h.level === 2)
        .map((h) => `#${h.slug}`);
      const listed = links(sections(markdown).get("contents").text).map(({ target }) => target);

      assert.deepEqual(
        listed.filter((target) => after.includes(target)),
        after,
      );
      assert.deepEqual(
        all.slice(0, at).filter((h) => h.level === 2),
        [],
        "the contents come before every other section",
      );
    });
  }
});

describe("README's current version", () => {
  it("names the Minecraft version the dev stack's server runs", () => {
    const compose = readFileSync(join(ROOT, "deploy/compose.dev.yaml"), "utf8");
    const version = /^\s*VERSION: "([^"]+)"$/m.exec(compose)?.[1];
    assert.ok(version, "deploy/compose.dev.yaml has no VERSION");
    const section = sections(readFileSync(join(ROOT, "README.md"), "utf8")).get("current-version");

    assert.ok(section, 'README has no "Current version" section');
    assert.ok(section.text.includes(`Java Edition **${version}**`), section.text);
    assert.ok(section.text.includes("**Status:**"), section.text);
  });
});

describe("the guides' links", () => {
  for (const guide of GUIDES) {
    it(`${guide} links only to files and sections that exist`, () => {
      assert.deepEqual(brokenLinks(guide), []);
    });
  }
});
