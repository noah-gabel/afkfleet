// Holds CI's Windows tests in three parts (.github/workflows/ci.yml). Run with `just scripts-test`.
//
// `test (ubuntu-latest)` and `test (windows-latest)` are required checks of main's ruleset. Linux
// runs `just test-ci` in one job. Windows runs it in three jobs side by side (`test-windows`):
// each runs `just test-ci-part <n>`, nextest's `slice:<n>/3` of the same list, and the first also
// runs the doctests. A job of its own carries the name `test (windows-latest)`.
//
// What must never happen unseen: a part that no job runs (a third of the tests gone, the check
// still green), a part's failure that counts as passed, or the required check passing because it
// was skipped. So this file holds the recipe to `test-ci`'s own lines, the matrix to the recipe's
// count, and the job with the name to its three keys and its one step, word for word.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import path from "node:path";
import { describe, it } from "node:test";
import { fileURLToPath } from "node:url";

import { readJustfile, recipeBody } from "./justfile.mjs";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const ci = readFileSync(path.join(ROOT, ".github", "workflows", "ci.yml"), "utf8").replaceAll(
  "\r\n",
  "\n",
);

/** Each job's own lines under `jobs:` in a workflow's text, by its key, comment lines left out. */
function jobs(text) {
  const lines = text.split("\n");
  const start = lines.indexOf("jobs:");
  assert.ok(start >= 0, "no jobs:");
  const found = new Map();
  let current = null;
  for (const line of lines.slice(start + 1)) {
    const name = /^ {2}([A-Za-z0-9_-]+):$/.exec(line)?.[1];
    if (name !== undefined) {
      current = [];
      found.set(name, current);
    } else if (/^\S/.test(line)) {
      break;
    } else if (current !== null && !/^\s*#/.test(line) && line.trim() !== "") {
      current.push(line);
    }
  }
  return found;
}

/** The value of a job's own key (four spaces deep), or null without it. */
function value(job, key) {
  const line = job.find((own) => own.startsWith(`    ${key}: `));
  return line === undefined ? null : line.slice(key.length + 6);
}

/** A job's steps: each one's lines, the first without its dash. Steps are a job's last key. */
function steps(job) {
  const start = job.indexOf("    steps:");
  assert.ok(start >= 0, "a job without steps");
  const found = [];
  for (const line of job.slice(start + 1)) {
    if (line.startsWith("      - ")) {
      found.push([line.slice(8)]);
    } else {
      assert.ok(line.startsWith("        ") && found.length > 0, `a stray line: ${line}`);
      found.at(-1).push(line.slice(8));
    }
  }
  return found;
}

/** The steps that run a `just` recipe: the recipe's call, and the step's `if` or null. */
function recipes(job) {
  return steps(job)
    .map((step) => ({
      run: step.find((line) => line.startsWith("run: just "))?.slice(5) ?? null,
      when: step.find((line) => line.startsWith("if: "))?.slice(4) ?? null,
    }))
    .filter(({ run }) => run !== null);
}

const all = jobs(ci);
const linux = all.get("test");
const parts = all.get("test-windows");
const result = all.get("test-windows-result");

/** How many parts the recipe cuts the tests into, from its own line. */
function partsOfTheRecipe() {
  const [line] = recipeBody("test-ci-part", readJustfile());
  const count = / --partition slice:\{\{ part \}\}\/(\d+)$/.exec(line)?.[1];
  assert.ok(count !== undefined, `test-ci-part doesn't end in a slice of a fixed count: ${line}`);
  return Number(count);
}

describe("jobs", () => {
  it("reads each job's own lines, without comments and empty lines", () => {
    const found = jobs(
      [
        "name: x",
        "jobs:",
        "  # a comment",
        "  one:",
        "    name: one (a)",
        "",
        "    steps:",
        "      # why",
        "      - run: just a",
        "  two-b:",
        "    needs: one",
        "    steps:",
        "      - name: n",
        "        if: matrix.part == 1",
        "        run: just b",
        "other:",
        "  three:",
      ].join("\n"),
    );

    assert.deepEqual([...found.keys()], ["one", "two-b"]);
    assert.equal(value(found.get("one"), "name"), "one (a)");
    assert.equal(value(found.get("one"), "needs"), null);
    assert.deepEqual(recipes(found.get("one")), [{ run: "just a", when: null }]);
    assert.deepEqual(recipes(found.get("two-b")), [{ run: "just b", when: "matrix.part == 1" }]);
  });
});

describe("the recipe of one part", () => {
  it("is test-ci's own nextest line, cut by nextest's slice into three", () => {
    const [nextest] = recipeBody("test-ci", readJustfile());

    assert.deepEqual(recipeBody("test-ci-part", readJustfile()), [
      `${nextest} --partition slice:{{ part }}/3`,
    ]);
  });

  it("leaves test-ci's other line, the doctests, to the doctest recipe", () => {
    const whole = recipeBody("test-ci", readJustfile());

    assert.equal(whole.length, 2, "test-ci runs something no part does");
    assert.deepEqual(recipeBody("doctest", readJustfile()), [whole[1]]);
  });
});

describe("the three parts of the Windows tests", () => {
  it("are one job on Windows whose matrix names every part of the recipe's count, once", () => {
    assert.ok(parts !== undefined, "no test-windows job");
    assert.equal(value(parts, "runs-on"), "windows-latest");
    const matrix = parts.find((line) => line.startsWith("        part: "));
    const wanted = Array.from({ length: partsOfTheRecipe() }, (_, at) => at + 1);

    assert.equal(matrix, `        part: [${wanted.join(", ")}]`);
    assert.deepEqual(
      parts.slice(parts.indexOf("    strategy:") + 1, parts.indexOf("    runs-on: windows-latest")),
      ["      fail-fast: false", "      matrix:", matrix],
      "the matrix holds something besides the parts, or a red part stops the others",
    );
  });

  it("run their own part in every job, and the doctests in the first alone", () => {
    assert.deepEqual(recipes(parts), [
      { run: `just test-ci-part \${{ matrix.part }}`, when: null },
      { run: "just doctest", when: "matrix.part == 1" },
    ]);
  });

  it("are named apart from the required checks", () => {
    assert.equal(
      value(parts, "name"),
      `test (windows-latest, part \${{ matrix.part }} of ${partsOfTheRecipe()})`,
    );
  });

  it("test as the Linux job does: the same property cases and the same nextest", () => {
    for (const job of [linux, parts]) {
      assert.deepEqual(job.slice(job.indexOf("    env:"), job.indexOf("    env:") + 2), [
        "    env:",
        '      PROPTEST_CASES: "1000"',
      ]);
      assert.equal(
        job.filter((line) => line.endsWith(",cargo-nextest@0.9.146")).length,
        1,
        "the pinned nextest",
      );
    }
  });

  it("never count a failure as passed", () => {
    for (const [name, job] of [
      ["test", linux],
      ["test-windows", parts],
      ["test-windows-result", result],
    ]) {
      assert.equal(job.join("\n").includes("continue-on-error"), false, name);
    }
    // A condition on the whole job would skip parts; only the doctests' step has one.
    assert.equal(value(parts, "if"), null);
    assert.equal(value(linux, "if"), null);
  });
});

describe("the required checks", () => {
  it("are each the name of exactly one job", () => {
    const names = [...all].map(([key, job]) => [key, value(job, "name")]);

    assert.deepEqual(
      names.filter(([, name]) => name === "test (ubuntu-latest)").map(([key]) => key),
      ["test"],
    );
    assert.deepEqual(
      names.filter(([, name]) => name === "test (windows-latest)").map(([key]) => key),
      ["test-windows-result"],
    );
  });

  it("on Linux is the one job that runs the whole of test-ci", () => {
    assert.equal(value(linux, "runs-on"), "ubuntu-latest");
    assert.equal(value(linux, "needs"), null);
    assert.deepEqual(recipes(linux), [{ run: "just test-ci", when: null }]);
  });

  // Without `always()` a failed or cancelled part would skip this job, and a skipped job counts
  // as passed for a required check. With it the job runs whatever became of the parts, and its
  // one step fails unless the matrix's result, all three parts together, is `success`.
  it("on Windows waits for every part, always runs, and is green only when all succeeded", () => {
    assert.deepEqual(result, [
      "    name: test (windows-latest)",
      "    needs: test-windows",
      "    if: always()",
      "    runs-on: ubuntu-latest",
      "    timeout-minutes: 5",
      "    steps:",
      "      - name: Every part passed",
      "        env:",
      `          PARTS: \${{ needs.test-windows.result }}`,
      "        run: |",
      '          echo "The three parts together: $PARTS"',
      '          test "$PARTS" = "success"',
    ]);
  });
});
