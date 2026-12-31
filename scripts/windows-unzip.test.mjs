// Holds CI's stand-in for `unzip` on Windows runners. Run with `just scripts-test`.
//
// taiki-e/install-action extracts a tool's .zip with `unzip -q tmp`, from Git for Windows'
// bash. GitHub's Windows image of 2026-12-07 ships a Git without unzip
// (actions/runner-images#15504), so every job that landed on it failed in its first minute:
// "main.sh: line 215: unzip: command not found". Until the image or the action has one again,
// every job that can run on Windows puts .github/runner/ on the PATH where the image's unzip is
// missing, before the action runs; the file there hands the archive to Windows' own tar.
//
// Remove the step, the file and this test once the Windows images ship an unzip again (a job's
// "Set up job" names its image's version) or install-action extracts a .zip without one.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { describe, it } from "node:test";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const WORKFLOWS = path.join(ROOT, ".github", "workflows");
const STAND_IN = path.join(ROOT, ".github", "runner", "unzip");

/** The step, word for word, as every job that can run on Windows has it. */
const STEP = [
  "      # The Windows image of 2026-12-07 ships no unzip, which install-action extracts a",
  "      # tool's .zip with (actions/runner-images#15504): where it's missing, bash finds",
  "      # .github/runner/unzip, which hands the archive to Windows' own tar.",
  "      - name: unzip for install-action, where the runner's image has none",
  "        if: runner.os == 'Windows'",
  "        shell: pwsh",
  "        run: |",
  '          if (-not (Test-Path "$env:ProgramFiles\\Git\\usr\\bin\\unzip.exe")) {',
  '            "$env:GITHUB_WORKSPACE\\.github\\runner" >> $env:GITHUB_PATH',
  "          }",
].join("\n");

/** The jobs that can run on Windows and install a tool, by workflow. */
const WINDOWS_JOBS = {
  "ci.yml": ["clippy", "test-windows", "tauri-build", "e2e"],
  "release.yml": ["installer"],
};

/** A job's runner, or its matrix's list of them, naming a Windows one. */
const ON_WINDOWS = /^ +(runs-on|os): .*windows-/m;

/** Each job's own lines in a workflow's text, by name. */
function jobs(text) {
  const lines = text.split("\n");
  const start = lines.indexOf("jobs:");
  assert.ok(start >= 0, "no jobs:");
  const found = new Map();
  let current = null;
  for (const line of lines.slice(start + 1)) {
    const name = /^ {2}([A-Za-z0-9_-]+):\s*$/.exec(line)?.[1];
    if (name !== undefined) {
      current = [];
      found.set(name, current);
    } else if (/^\S/.test(line)) {
      break;
    } else if (current !== null) {
      current.push(line);
    }
  }
  return new Map([...found].map(([name, own]) => [name, own.join("\n")]));
}

describe("a Windows job's unzip for install-action", () => {
  for (const file of readdirSync(WORKFLOWS).filter((name) => name.endsWith(".yml"))) {
    const all = jobs(readFileSync(path.join(WORKFLOWS, file), "utf8"));
    const onWindows = [...all]
      .filter(([, own]) => ON_WINDOWS.test(own) && own.includes("taiki-e/install-action@"))
      .map(([name]) => name);

    it(`${file}: the jobs that can run on Windows and install a tool are the known ones`, () => {
      assert.deepEqual(onWindows, WINDOWS_JOBS[file] ?? []);
    });

    for (const name of onWindows) {
      it(`${file}, ${name}: the step comes once, after the checkout and before install-action`, () => {
        const own = all.get(name);
        const at = own.indexOf(STEP);
        assert.ok(at >= 0, "the step is missing, or not word for word");
        assert.equal(own.indexOf(STEP, at + 1), -1, "the step comes twice");
        const checkout = own.indexOf("actions/checkout@");
        assert.ok(checkout >= 0 && checkout < at, "the stand-in is a file of the checkout");
        assert.ok(at < own.indexOf("taiki-e/install-action@"), "install-action runs first");
      });
    }
  }
});

describe(".github/runner/unzip", { skip: process.platform !== "win32" && "Windows' tar" }, () => {
  /** Git for Windows' bash, which install-action runs on a Windows runner. */
  const bash = path.join(process.env.ProgramFiles ?? "", "Git", "bin", "bash.exe");
  const tar = path.join(process.env.SystemRoot ?? "", "System32", "tar.exe");

  /** `command` in bash, in `cwd`, with the stand-in's folder first on the PATH. */
  function inBash(command, cwd) {
    return spawnSync(bash, ["--noprofile", "--norc", "-c", command], {
      cwd,
      encoding: "utf8",
      env: {
        ...process.env,
        STAND_IN,
        PATH: `${path.dirname(STAND_IN)}${path.delimiter}${process.env.PATH}`,
      },
      timeout: 60_000,
    });
  }

  /** A folder holding `tmp`, a zip of `just.exe` and `README.md`, as the action names it. */
  function archive() {
    const folder = mkdtempSync(path.join(tmpdir(), "afkfleet-unzip-"));
    const source = mkdtempSync(path.join(tmpdir(), "afkfleet-unzip-source-"));
    writeFileSync(path.join(source, "just.exe"), "a tool\n");
    writeFileSync(path.join(source, "README.md"), "its notes\n");
    const made = spawnSync(
      tar,
      ["-a", "-c", "-f", path.join(folder, "tmp.zip"), "just.exe", "README.md"],
      {
        cwd: source,
        encoding: "utf8",
      },
    );
    assert.equal(made.status, 0, made.stderr);
    rmSync(source, { recursive: true });
    // The action saves its download as `tmp`, with no extension.
    writeFileSync(path.join(folder, "tmp"), readFileSync(path.join(folder, "tmp.zip")));
    rmSync(path.join(folder, "tmp.zip"));
    return folder;
  }

  it("is an unzip on bash's PATH, and extracts the action's archive where it stands", () => {
    assert.ok(existsSync(bash), `no Git for Windows bash at ${bash}`);
    const folder = archive();
    try {
      // Git's bash puts its own /usr/bin first, so an image's unzip wins where there is one;
      // `type -a` lists every unzip on the PATH, the one found where there is none among them.
      const ran = inBash(
        'own="$(cygpath --unix "$STAND_IN")" && type -a -P unzip | grep -Fxq "$own" && "$own" -q tmp',
        folder,
      );
      assert.equal(ran.status, 0, ran.stderr);
      assert.equal(readFileSync(path.join(folder, "just.exe"), "utf8"), "a tool\n");
      assert.equal(readFileSync(path.join(folder, "README.md"), "utf8"), "its notes\n");
    } finally {
      rmSync(folder, { recursive: true });
    }
  });

  it("refuses anything but the action's one call, and a missing archive", () => {
    const folder = archive();
    try {
      for (const call of ["tmp", "-q", "-o tmp", "-q tmp extra"]) {
        const ran = inBash(`"$(cygpath --unix "$STAND_IN")" ${call}`, folder);
        assert.equal(ran.status, 2, `${call}: ${ran.stderr}`);
        assert.match(ran.stderr, /only 'unzip -q <archive>'/);
      }
      assert.deepEqual(readdirSync(folder), ["tmp"]);
      assert.notEqual(inBash('"$(cygpath --unix "$STAND_IN")" -q absent', folder).status, 0);
    } finally {
      rmSync(folder, { recursive: true });
    }
  });
});
