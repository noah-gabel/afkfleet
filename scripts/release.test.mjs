// Tests for scripts/release.mjs (ADR-0022, S22, U31): the release workflow's guard, its pushes by
// architecture, the multi-arch indexes from their digests, and the draft's body. No test runs git,
// gh or docker: a stand-in answers each call as scripted and records it.
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { afterEach, describe, it } from "node:test";

import { installerName, workspaceVersion } from "./app-installer.mjs";
import {
  bundleName as deployBundleName,
  workspaceVersion as deployWorkspaceVersion,
} from "./deploy-bundle.mjs";
import {
  main,
  notes,
  parseTag,
  bundleName as releaseBundleName,
  installerName as releaseInstallerName,
  workspaceVersion as releaseWorkspaceVersion,
} from "./release.mjs";

const SHA = "0123456789abcdef0123456789abcdef01234567";
const OTHER_SHA = "89abcdef0123456789abcdef0123456789abcdef";
const CREATED = "2026-11-07T12:34:56Z";
const BUILDX = "github.com/docker/buildx v0.39.0 0123456789abcdef";
const DIGEST = (n) => `sha256:${String(n).repeat(64).slice(0, 64)}`;
const RELEASE_ENV = {
  AFKFLEET_IMAGE_VERSION: "0.2.0",
  AFKFLEET_IMAGE_REVISION: SHA,
  AFKFLEET_IMAGE_CREATED: CREATED,
};

const made = [];

afterEach(() => {
  for (const dir of made.splice(0)) {
    rmSync(dir, { recursive: true, force: true });
  }
});

/** A folder of the test's own, with a Cargo.toml at `version` and an empty outputs file. */
function folder(version = "0.2.0") {
  const dir = mkdtempSync(path.join(tmpdir(), "afkfleet-release-"));
  made.push(dir);
  writeFileSync(path.join(dir, "Cargo.toml"), `[workspace.package]\nversion = "${version}"\n`);
  writeFileSync(path.join(dir, "outputs"), "");
  return dir;
}

/** A sink for stdout or stderr. */
function sink() {
  const parts = [];
  return { write: (text) => parts.push(text), text: () => parts.join("") };
}

/**
 * main() in `dir` with `env`. Each call is answered by the first of `answers` whose `when` is its
 * whole command line or a prefix of it ending at a space, and, when the answer says `anonymous`,
 * whose environment sets DOCKER_CONFIG (or doesn't); by default it succeeds with no output. An
 * answer with `times` answers that many calls and then no more. Each pause the script asks for is
 * recorded, in milliseconds, and takes no time.
 */
function run(dir, args, answers = [], env = {}) {
  const calls = [];
  const waits = [];
  const used = new Map();
  const out = sink();
  const err = sink();
  const code = main(args, {
    root: dir,
    env: {
      GITHUB_OUTPUT: path.join(dir, "outputs"),
      GITHUB_REPOSITORY_OWNER: "Owner",
      GITHUB_SHA: SHA,
      ...env,
    },
    out,
    err,
    now: () => new Date("2026-11-07T12:34:56.789Z"),
    wait: (ms) => waits.push(ms),
    run: (command, commandArgs, options = {}) => {
      const line = [command, ...commandArgs].join(" ");
      const anonymous = options.env?.DOCKER_CONFIG !== undefined;
      calls.push({ line, anonymous });
      const found =
        answers.find(
          (answer) =>
            (line === answer.when || line.startsWith(`${answer.when} `)) &&
            (answer.anonymous === undefined || answer.anonymous === anonymous) &&
            (answer.times === undefined || (used.get(answer) ?? 0) < answer.times),
        ) ?? {};
      used.set(found, (used.get(found) ?? 0) + 1);
      return { status: found.status ?? 0, stdout: found.stdout ?? "", stderr: found.stderr ?? "" };
    },
  });
  return {
    code,
    out: out.text(),
    err: err.text(),
    calls: calls.map((call) => call.line),
    waits,
    anonymous: calls.filter((call) => call.anonymous).map((call) => call.line),
    outputs: readFileSync(path.join(dir, "outputs"), "utf8"),
  };
}

describe("release: the tag", () => {
  it("reads vX.Y.Z tags, and nothing else", () => {
    assert.equal(parseTag("refs/tags/v0.2.0"), "0.2.0");
    assert.equal(parseTag("refs/tags/v10.0.31"), "10.0.31");
    for (const tag of [
      "refs/tags/0.2.0",
      "refs/tags/v0.2",
      "refs/tags/v0.2.0-rc.1",
      "refs/tags/v01.2.0",
      "refs/heads/v0.2.0",
      "v0.2.0",
      "refs/tags/v0.2.0\n",
    ]) {
      assert.equal(parseTag(tag), null, JSON.stringify(tag));
    }
  });
});

describe("release guard", () => {
  const RUN_LIST = `gh run list --workflow ci.yml --branch main --commit ${SHA} --event push --status success --json databaseId,headSha,conclusion --limit 1`;
  const green = [
    { when: "git rev-parse", stdout: `${SHA}\n` },
    {
      when: "gh run list",
      stdout: `[{"databaseId":42,"headSha":"${SHA}","conclusion":"success"}]\n`,
    },
  ];

  it("passes a tag equal to the version, on main, with CI green on it; outputs what the jobs need", () => {
    const result = run(folder("0.2.0"), ["guard", "refs/tags/v0.2.0"], green);

    assert.equal(result.code, 0, result.err);
    assert.deepEqual(result.calls, [
      "git rev-parse --verify refs/tags/v0.2.0^{commit}",
      `git merge-base --is-ancestor ${SHA} refs/remotes/origin/main`,
      RUN_LIST,
    ]);
    assert.equal(result.outputs, `version=0.2.0\nrevision=${SHA}\ncreated=${CREATED}\n`);
  });

  it("refuses a malformed tag and another version before asking git anything", () => {
    const malformed = run(folder(), ["guard", "refs/tags/v0.2"], green);
    const other = run(folder("0.3.0"), ["guard", "refs/tags/v0.2.0"], green);

    assert.match(malformed.err, /vX\.Y\.Z/);
    assert.match(other.err, /0\.3\.0/);
    for (const result of [malformed, other]) {
      assert.equal(result.code, 1);
      assert.equal(result.outputs, "");
      assert.deepEqual(result.calls, []);
    }
  });

  it("refuses a tag on another commit than the run's, or off main, before asking for CI", () => {
    const moved = run(folder(), ["guard", "refs/tags/v0.2.0"], green, { GITHUB_SHA: OTHER_SHA });
    const offMain = run(
      folder(),
      ["guard", "refs/tags/v0.2.0"],
      [{ when: "git merge-base", status: 1 }, ...green],
    );

    assert.match(moved.err, /GITHUB_SHA/);
    assert.match(offMain.err, /main/);
    for (const result of [moved, offMain]) {
      assert.equal(result.code, 1);
      assert.equal(result.outputs, "");
      assert.ok(!result.calls.some((call) => call.startsWith("gh ")));
    }
  });

  it("refuses unless CI's own run on that commit succeeded (never Stack's: the image jobs run its tests)", () => {
    const answers = (stdout, status = 0) => [
      { when: "git rev-parse", stdout: `${SHA}\n` },
      { when: "gh run list", stdout, status },
    ];
    const results = [
      run(folder(), ["guard", "refs/tags/v0.2.0"], answers("[]\n")),
      run(
        folder(),
        ["guard", "refs/tags/v0.2.0"],
        answers(`[{"databaseId":7,"headSha":"${OTHER_SHA}","conclusion":"success"}]`),
      ),
      run(
        folder(),
        ["guard", "refs/tags/v0.2.0"],
        answers(`[{"databaseId":7,"headSha":"${SHA}","conclusion":"failure"}]`),
      ),
      run(folder(), ["guard", "refs/tags/v0.2.0"], answers("", 1)),
    ];

    for (const [index, result] of results.entries()) {
      assert.equal(result.code, 1, `case ${index}`);
      assert.match(result.err, /CI/, `case ${index}`);
      assert.equal(result.outputs, "", `case ${index}`);
    }
    const green = run(
      folder(),
      ["guard", "refs/tags/v0.2.0"],
      answers(`[{"databaseId":1,"headSha":"${SHA}","conclusion":"success"}]`),
    );
    assert.equal(green.code, 0, green.err);
    assert.ok(!green.calls.some((call) => /stack/i.test(call)));
  });
});

/** Each image's ID, as `docker image inspect --format {{.Id}}` gives it. */
const ID = {
  "afkfleet-server": DIGEST(7),
  "afkfleet-agent": DIGEST(8),
  "afkfleet-translator": DIGEST("a"),
};

/** The lines a build job records them in. */
const ID_LINES = `afkfleet-server=${DIGEST(7)}\nafkfleet-agent=${DIGEST(8)}\nafkfleet-translator=${DIGEST("a")}\n`;

/** The `:dev` images `just images` and `just test-stack` left. */
const DEV = {
  "afkfleet-server": "afkfleet-server:dev",
  "afkfleet-agent": "afkfleet-agent:dev",
  "afkfleet-translator": "afkfleet-translator:dev",
};

/** The images by their IDs, as a load leaves them. */
const BY_ID = ID;

/**
 * Images of `arch` at `references`, labelled for the release (with `labels` over it), each with
 * its ID.
 */
function images(arch, references, labels = {}) {
  return Object.entries(references).flatMap(([name, reference]) => [
    {
      when: `docker image inspect --format {{.Os}}/{{.Architecture}} ${reference}`,
      stdout: `linux/${arch}\n`,
    },
    {
      when: `docker image inspect --format {{json .Config.Labels}} ${reference}`,
      stdout: `${JSON.stringify({
        "org.opencontainers.image.title": name,
        "org.opencontainers.image.version": "0.2.0",
        "org.opencontainers.image.revision": SHA,
        "org.opencontainers.image.created": CREATED,
        ...labels,
      })}\n`,
    },
    { when: `docker image inspect --format {{.Id}} ${reference}`, stdout: `${ID[name]}\n` },
  ]);
}

/** The IDs file a build job leaves in `dir`. */
function recorded(dir, arch = "arm64", text = undefined) {
  writeFileSync(path.join(dir, `images-${arch}.txt`), text ?? ID_LINES);
  return dir;
}

describe("release save", () => {
  it("saves the three tested images by their IDs, once checked, and records the IDs", () => {
    const dir = folder();

    const result = run(dir, ["save", "arm64", dir], images("arm64", DEV), RELEASE_ENV);

    assert.equal(result.code, 0, result.err);
    assert.deepEqual(
      result.calls.filter((call) => call.startsWith("docker save")),
      [
        `docker save --output ${path.join(dir, "afkfleet-server.tar")} ${ID["afkfleet-server"]}`,
        `docker save --output ${path.join(dir, "afkfleet-agent.tar")} ${ID["afkfleet-agent"]}`,
        `docker save --output ${path.join(dir, "afkfleet-translator.tar")} ${ID["afkfleet-translator"]}`,
      ],
    );
    assert.equal(readFileSync(path.join(dir, "images-arm64.txt"), "utf8"), ID_LINES);
  });

  it("refuses an image of another platform, not labelled for this release, or without an ID, saving nothing", () => {
    const cases = [
      [/linux\/amd64/, images("amd64", DEV)],
      [/revision/, images("arm64", DEV, { "org.opencontainers.image.revision": OTHER_SHA })],
      [/version/, images("arm64", DEV, { "org.opencontainers.image.version": "" })],
      [
        /ID/,
        [
          { when: "docker image inspect --format {{.Id}} afkfleet-agent:dev", stdout: "abc\n" },
          ...images("arm64", DEV),
        ],
      ],
    ];

    for (const [message, answers] of cases) {
      const dir = folder();
      const result = run(dir, ["save", "arm64", dir], answers, RELEASE_ENV);

      assert.equal(result.code, 1, `${message}`);
      assert.match(result.err, message);
      assert.ok(!result.calls.some((call) => call.startsWith("docker save")), `${message}`);
      assert.throws(() => readFileSync(path.join(dir, "images-arm64.txt")));
    }
  });

  it("refuses an unknown architecture, a missing folder and a release environment that isn't set", () => {
    assert.equal(run(folder(), ["save", "riscv64", folder()], [], RELEASE_ENV).code, 2);
    assert.equal(run(folder(), ["save", "arm64"], [], RELEASE_ENV).code, 2);
    assert.equal(
      run(folder(), ["save", "arm64", folder()], [], { ...RELEASE_ENV, AFKFLEET_IMAGE_CREATED: "" })
        .code,
      2,
    );
  });
});

describe("release load", () => {
  /** Answers for loading the three tarballs from `dir`, each naming `ids[name]`. */
  function loads(dir, ids = ID) {
    return Object.keys(ID).map((name) => ({
      when: `docker load --input ${path.join(dir, `${name}.tar`)}`,
      stdout: `Loaded image ID: ${ids[name]}\n`,
    }));
  }

  it("loads each tarball, and checks it holds the recorded image, of this platform and release", () => {
    const dir = recorded(folder());

    const result = run(
      dir,
      ["load", "arm64", dir],
      [...loads(dir), ...images("arm64", BY_ID)],
      RELEASE_ENV,
    );

    assert.equal(result.code, 0, result.err);
    assert.deepEqual(
      result.calls.filter((call) => call.startsWith("docker load")),
      [
        `docker load --input ${path.join(dir, "afkfleet-server.tar")}`,
        `docker load --input ${path.join(dir, "afkfleet-agent.tar")}`,
        `docker load --input ${path.join(dir, "afkfleet-translator.tar")}`,
      ],
    );
    assert.ok(!result.calls.some((call) => /docker (login|push|tag)/.test(call)));
  });

  it("refuses a tarball that loads another image, or one of another platform or release", () => {
    const cases = [
      [
        /recorded/,
        (dir) => [...loads(dir, { ...ID, "afkfleet-agent": DIGEST(9) }), ...images("arm64", BY_ID)],
      ],
      [/linux\/amd64/, (dir) => [...loads(dir), ...images("amd64", BY_ID)]],
      [
        /revision/,
        (dir) => [
          ...loads(dir),
          ...images("arm64", BY_ID, { "org.opencontainers.image.revision": OTHER_SHA }),
        ],
      ],
    ];

    for (const [message, answers] of cases) {
      const dir = recorded(folder());
      const result = run(dir, ["load", "arm64", dir], answers(dir), RELEASE_ENV);

      assert.equal(result.code, 1, `${message}: ${result.err}`);
      assert.match(result.err, message);
    }
  });

  it("refuses an IDs file that isn't exactly one well-formed ID per image", () => {
    for (const text of [
      `afkfleet-server=${ID["afkfleet-server"]}\n`,
      `afkfleet-server=${ID["afkfleet-server"]}\nafkfleet-agent=${ID["afkfleet-agent"]}\n`,
      ID_LINES.replace(DIGEST("a"), "sha256:abc"),
    ]) {
      const dir = recorded(folder(), "arm64", text);

      const result = run(dir, ["load", "arm64", dir], loads(dir), RELEASE_ENV);

      assert.equal(result.code, 1);
      assert.deepEqual(result.calls, []);
    }
    const missing = folder();
    assert.equal(run(missing, ["load", "arm64", missing], [], RELEASE_ENV).code, 1);
  });
});

describe("release push", () => {
  const notFound = {
    when: "docker buildx imagetools inspect",
    status: 1,
    stderr: "ERROR: ghcr.io/owner/x:0.2.0-arm64: not found\n",
  };
  const present = Object.entries(ID).map(([, id]) => ({
    when: `docker image inspect --format {{.Id}} ${id}`,
    stdout: `${id}\n`,
  }));
  const pushed = [
    {
      when: "docker image inspect --format {{json .RepoDigests}} ghcr.io/owner/afkfleet-server:0.2.0-arm64",
      stdout: `["ghcr.io/other/afkfleet-server@${DIGEST(9)}","ghcr.io/owner/afkfleet-server@${DIGEST(1)}"]\n`,
    },
    {
      when: "docker image inspect --format {{json .RepoDigests}} ghcr.io/owner/afkfleet-agent:0.2.0-arm64",
      stdout: `["ghcr.io/owner/afkfleet-agent@${DIGEST(2)}"]\n`,
    },
    {
      when: "docker image inspect --format {{json .RepoDigests}} ghcr.io/owner/afkfleet-translator:0.2.0-arm64",
      stdout: `["ghcr.io/owner/afkfleet-translator@${DIGEST("b")}"]\n`,
    },
  ];
  /** The lines a push job records those digests in. */
  const PUSHED_LINES = `afkfleet-server=${DIGEST(1)}\nafkfleet-agent=${DIGEST(2)}\nafkfleet-translator=${DIGEST("b")}\n`;

  it("pushes the three loaded images by their IDs, once each tag is free, and records their digests", () => {
    const images = recorded(folder());
    const out = folder();

    const result = run(
      images,
      ["push", "arm64", images, out],
      [notFound, ...present, ...pushed],
      RELEASE_ENV,
    );

    assert.equal(result.code, 0, result.err);
    assert.deepEqual(
      result.calls.filter((call) => /^docker (tag|push|buildx)/.test(call)),
      [
        "docker buildx imagetools inspect ghcr.io/owner/afkfleet-server:0.2.0-arm64",
        "docker buildx imagetools inspect ghcr.io/owner/afkfleet-agent:0.2.0-arm64",
        "docker buildx imagetools inspect ghcr.io/owner/afkfleet-translator:0.2.0-arm64",
        `docker tag ${ID["afkfleet-server"]} ghcr.io/owner/afkfleet-server:0.2.0-arm64`,
        "docker push ghcr.io/owner/afkfleet-server:0.2.0-arm64",
        `docker tag ${ID["afkfleet-agent"]} ghcr.io/owner/afkfleet-agent:0.2.0-arm64`,
        "docker push ghcr.io/owner/afkfleet-agent:0.2.0-arm64",
        `docker tag ${ID["afkfleet-translator"]} ghcr.io/owner/afkfleet-translator:0.2.0-arm64`,
        "docker push ghcr.io/owner/afkfleet-translator:0.2.0-arm64",
      ],
    );
    assert.ok(!result.calls.some((call) => call.includes(":dev")), "never the :dev tags");
    assert.equal(readFileSync(path.join(out, "digests-arm64.txt"), "utf8"), PUSHED_LINES);
  });

  it("counts a tag the registry won't let it read as absent: pushing it needs more than reading", () => {
    for (const stderr of [
      "ERROR: ghcr.io/owner/afkfleet-server:0.2.0-arm64: not found\n",
      "ERROR: failed to authorize: denied: denied\n",
      "ERROR: manifest unknown\n",
      "ERROR: name unknown: repository name not known to registry\n",
    ]) {
      const images = recorded(folder());
      const result = run(
        images,
        ["push", "arm64", images, folder()],
        [{ when: "docker buildx imagetools inspect", status: 1, stderr }, ...present, ...pushed],
        RELEASE_ENV,
      );

      assert.equal(result.code, 0, `${stderr}: ${result.err}`);
    }
  });

  it("refuses a tag that exists, or one it can't check, pushing nothing", () => {
    const exists = run(
      folder(),
      ["push", "arm64", recorded(folder()), folder()],
      present,
      RELEASE_ENV,
    );
    const unknown = run(
      folder(),
      ["push", "arm64", recorded(folder()), folder()],
      [
        { when: "docker buildx imagetools inspect", status: 1, stderr: "connection reset\n" },
        ...present,
      ],
      RELEASE_ENV,
    );

    assert.match(exists.err, /exists/);
    assert.match(unknown.err, /can't be checked/);
    for (const result of [exists, unknown]) {
      assert.equal(result.code, 1);
      assert.ok(!result.calls.some((call) => call.startsWith("docker push")));
    }
  });

  /** docker push's own lines for a push the registry ended with `unknown blob`. */
  const unknownBlob = {
    when: "docker push ghcr.io/owner/afkfleet-agent:0.2.0-arm64",
    status: 1,
    stdout:
      "The push refers to repository [ghcr.io/owner/afkfleet-agent]\n1a2b3c: Preparing\n1a2b3c: Mounted from owner/afkfleet-server\n",
    stderr: "unknown blob\n",
  };
  const AGENT = "ghcr.io/owner/afkfleet-agent:0.2.0-arm64";

  it("tries a failed push again after a pause, while its tag is still absent, and logs what docker said", () => {
    const images = recorded(folder());
    const out = folder();

    const result = run(
      images,
      ["push", "arm64", images, out],
      [{ ...unknownBlob, times: 1 }, notFound, ...present, ...pushed],
      RELEASE_ENV,
    );

    assert.equal(result.code, 0, result.err);
    assert.deepEqual(
      result.calls.filter((call) => call.endsWith(AGENT) && !call.includes("RepoDigests")),
      [
        `docker buildx imagetools inspect ${AGENT}`,
        `docker tag ${ID["afkfleet-agent"]} ${AGENT}`,
        `docker push ${AGENT}`,
        `docker buildx imagetools inspect ${AGENT}`,
        `docker push ${AGENT}`,
      ],
    );
    assert.deepEqual(result.waits, [10_000]);
    assert.match(
      result.out,
      /push 1 of 3 of ghcr\.io\/owner\/afkfleet-agent:0\.2\.0-arm64 failed: unknown blob/,
    );
    assert.match(result.out, /Mounted from owner\/afkfleet-server/);
    assert.equal(readFileSync(path.join(out, "digests-arm64.txt"), "utf8"), PUSHED_LINES);
  });

  it("gives up after three failed pushes of one image, with the last error, and writes no digests", () => {
    const out = folder();

    const result = run(
      folder(),
      ["push", "arm64", recorded(folder()), out],
      [unknownBlob, notFound, ...present, ...pushed],
      RELEASE_ENV,
    );

    assert.equal(result.code, 1);
    assert.equal(result.calls.filter((call) => call === `docker push ${AGENT}`).length, 3);
    assert.deepEqual(result.waits, [10_000, 10_000]);
    assert.match(
      result.err,
      /pushing ghcr\.io\/owner\/afkfleet-agent:0\.2\.0-arm64 failed 3 times, at last: unknown blob/,
    );
    assert.match(result.out, /push 3 of 3 of /);
    assert.throws(() => readFileSync(path.join(out, "digests-arm64.txt")));
  });

  it("never pushes again over a tag a failed push left, or one it can't check", () => {
    // Each image's tag is checked once before the first push.
    const free = { ...notFound, times: Object.keys(ID).length };
    const left = run(
      folder(),
      ["push", "arm64", recorded(folder()), folder()],
      [unknownBlob, free, ...present, ...pushed],
      RELEASE_ENV,
    );
    const unknown = run(
      folder(),
      ["push", "arm64", recorded(folder()), folder()],
      [
        unknownBlob,
        free,
        { when: "docker buildx imagetools inspect", status: 1, stderr: "connection reset\n" },
        ...present,
        ...pushed,
      ],
      RELEASE_ENV,
    );

    assert.match(left.err, /failed \(unknown blob\), and its tag exists now/);
    assert.match(unknown.err, /can't be checked/);
    for (const result of [left, unknown]) {
      assert.equal(result.code, 1);
      assert.equal(result.calls.filter((call) => call === `docker push ${AGENT}`).length, 1);
      assert.deepEqual(result.waits, []);
    }
  });

  it("refuses when a recorded image isn't loaded, before the registry", () => {
    const result = run(
      folder(),
      ["push", "arm64", recorded(folder()), folder()],
      [
        {
          when: `docker image inspect --format {{.Id}} ${ID["afkfleet-agent"]}`,
          status: 1,
          stderr: "Error: No such image\n",
        },
        notFound,
        ...present,
      ],
      RELEASE_ENV,
    );

    assert.equal(result.code, 1);
    assert.ok(!result.calls.some((call) => /^docker (buildx|tag|push)/.test(call)));
  });

  it("refuses a pushed image with no digest in its own repository, and writes no digests", () => {
    const out = folder();
    const result = run(
      folder(),
      ["push", "arm64", recorded(folder()), out],
      [
        notFound,
        ...present,
        {
          when: "docker image inspect --format {{json .RepoDigests}}",
          stdout: `["ghcr.io/other/afkfleet-server@${DIGEST(9)}"]\n`,
        },
      ],
      RELEASE_ENV,
    );

    assert.equal(result.code, 1);
    assert.match(result.err, /digest/);
    assert.throws(() => readFileSync(path.join(out, "digests-arm64.txt")));
  });

  it("refuses an unknown architecture, missing folders and a release environment that isn't set", () => {
    assert.equal(run(folder(), ["push", "riscv64", folder(), folder()], [], RELEASE_ENV).code, 2);
    assert.equal(run(folder(), ["push", "arm64", folder()], [], RELEASE_ENV).code, 2);
    assert.equal(
      run(folder(), ["push", "arm64", folder(), folder()], [], {
        ...RELEASE_ENV,
        AFKFLEET_IMAGE_VERSION: "0.2",
      }).code,
      2,
    );
  });
});

describe("release.mjs itself", () => {
  it("imports nothing of the repository's: the push and merge jobs check out this one file", () => {
    const text = readFileSync(new URL("./release.mjs", import.meta.url), "utf8");
    const imports = [...text.matchAll(/^import .* from "([^"]+)";$/gm)].map((match) => match[1]);

    assert.ok(imports.length > 0);
    for (const source of imports) {
      assert.match(source, /^node:/, source);
    }
  });

  it("names the installer and reads the version as app-installer.mjs does", () => {
    for (const version of ["0.2.0", "10.0.31"]) {
      assert.equal(releaseInstallerName(version), installerName(version));
    }
    for (const cargo of [
      '[workspace.package]\nversion = "0.2.0"\n',
      '[package]\nversion = "0.3.0"\n[workspace.package]\nversion = "0.2.0"\n',
      '[workspace.package]\nversion = "0.2"\n',
      "",
    ]) {
      assert.equal(releaseWorkspaceVersion(cargo), workspaceVersion(cargo), cargo);
    }
  });

  it("names the bundle and reads the version as deploy-bundle.mjs does", () => {
    for (const version of ["0.2.0", "10.0.31"]) {
      assert.equal(releaseBundleName(version), deployBundleName(version));
    }
    for (const cargo of [
      '[workspace.package]\nversion = "0.2.0"\n',
      '[package]\nversion = "0.3.0"\n[workspace.package]\nversion = "0.2.0"\n',
      '[workspace.package]\nversion = "0.2"\n',
      "",
    ]) {
      assert.equal(releaseWorkspaceVersion(cargo), deployWorkspaceVersion(cargo), cargo);
    }
  });
});

describe("release merge", () => {
  /** The digests the image jobs left, in `dir`. */
  function digests(dir) {
    writeFileSync(
      path.join(dir, "digests-arm64.txt"),
      `afkfleet-server=${DIGEST(1)}\nafkfleet-agent=${DIGEST(2)}\nafkfleet-translator=${DIGEST("b")}\n`,
    );
    writeFileSync(
      path.join(dir, "digests-amd64.txt"),
      `afkfleet-server=${DIGEST(3)}\nafkfleet-agent=${DIGEST(4)}\nafkfleet-translator=${DIGEST("c")}\n`,
    );
    return dir;
  }

  /** A registry that answers as it should, after `overrides`. */
  function registry(overrides = []) {
    const platform = (reference, arch) => ({
      when: `docker buildx imagetools inspect --format {{json .Image}} ghcr.io/owner/${reference}`,
      stdout: JSON.stringify({ architecture: arch, os: "linux" }),
    });
    const manifest = (reference, digest) => ({
      when: `docker buildx imagetools inspect --format {{json .Manifest}} ghcr.io/owner/${reference}`,
      stdout: JSON.stringify({ digest }),
    });
    const index = (name, arm64, amd64) => ({
      when: `docker buildx imagetools inspect --raw ghcr.io/owner/${name}:0.2.0`,
      stdout: JSON.stringify({
        manifests: [
          { digest: arm64, platform: { os: "linux", architecture: "arm64" } },
          { digest: amd64, platform: { os: "linux", architecture: "amd64" } },
        ],
      }),
    });
    const absent = (name) => ({
      when: `docker buildx imagetools inspect ghcr.io/owner/${name}:0.2.0`,
      anonymous: false,
      status: 1,
      stderr: `ERROR: ghcr.io/owner/${name}:0.2.0: not found\n`,
    });
    return [
      ...overrides,
      { when: "docker buildx version", stdout: `${BUILDX}\n` },
      platform(`afkfleet-server@${DIGEST(1)}`, "arm64"),
      platform(`afkfleet-agent@${DIGEST(2)}`, "arm64"),
      platform(`afkfleet-translator@${DIGEST("b")}`, "arm64"),
      platform(`afkfleet-server@${DIGEST(3)}`, "amd64"),
      platform(`afkfleet-agent@${DIGEST(4)}`, "amd64"),
      platform(`afkfleet-translator@${DIGEST("c")}`, "amd64"),
      manifest("afkfleet-server:0.2.0-arm64", DIGEST(1)),
      manifest("afkfleet-agent:0.2.0-arm64", DIGEST(2)),
      manifest("afkfleet-translator:0.2.0-arm64", DIGEST("b")),
      manifest("afkfleet-server:0.2.0-amd64", DIGEST(3)),
      manifest("afkfleet-agent:0.2.0-amd64", DIGEST(4)),
      manifest("afkfleet-translator:0.2.0-amd64", DIGEST("c")),
      absent("afkfleet-server"),
      absent("afkfleet-agent"),
      absent("afkfleet-translator"),
      index("afkfleet-server", DIGEST(1), DIGEST(3)),
      index("afkfleet-agent", DIGEST(2), DIGEST(4)),
      index("afkfleet-translator", DIGEST("b"), DIGEST("c")),
      manifest("afkfleet-server:0.2.0", DIGEST(5)),
      manifest("afkfleet-agent:0.2.0", DIGEST(6)),
      manifest("afkfleet-translator:0.2.0", DIGEST("d")),
      {
        when: "docker buildx imagetools inspect",
        anonymous: true,
        status: 1,
        stderr: "ERROR: unauthorized\n",
      },
    ];
  }

  it("builds each index from the digests, never the architecture tags, checks it, and outputs its digest", () => {
    const dir = digests(folder());

    const result = run(dir, ["merge", dir], registry(), RELEASE_ENV);

    assert.equal(result.code, 0, result.err);
    const creates = result.calls.filter((call) => call.includes("imagetools create"));
    assert.deepEqual(creates, [
      [
        "docker buildx imagetools create --tag ghcr.io/owner/afkfleet-server:0.2.0",
        `ghcr.io/owner/afkfleet-server@${DIGEST(1)} ghcr.io/owner/afkfleet-server@${DIGEST(3)}`,
      ].join(" "),
      [
        "docker buildx imagetools create --tag ghcr.io/owner/afkfleet-agent:0.2.0",
        `ghcr.io/owner/afkfleet-agent@${DIGEST(2)} ghcr.io/owner/afkfleet-agent@${DIGEST(4)}`,
      ].join(" "),
      [
        "docker buildx imagetools create --tag ghcr.io/owner/afkfleet-translator:0.2.0",
        `ghcr.io/owner/afkfleet-translator@${DIGEST("b")} ghcr.io/owner/afkfleet-translator@${DIGEST("c")}`,
      ].join(" "),
    ]);
    assert.equal(
      result.outputs,
      `server_digest=${DIGEST(5)}\nagent_digest=${DIGEST(6)}\ntranslator_digest=${DIGEST("d")}\n`,
    );
  });

  it("gives an index no annotation: a list of Docker manifests can't carry one (ADR-0047)", () => {
    const dir = digests(folder());

    const result = run(dir, ["merge", dir], registry(), RELEASE_ENV);

    assert.equal(result.code, 0, result.err);
    assert.deepEqual(
      result.calls.filter((call) => call.includes("--annotation")),
      [],
    );
  });

  it("prints the Buildx it merges with, once, before it asks the registry anything", () => {
    const dir = digests(folder());

    const result = run(dir, ["merge", dir], registry(), RELEASE_ENV);

    assert.equal(result.code, 0, result.err);
    assert.equal(result.calls[0], "docker buildx version");
    assert.equal(result.calls.filter((call) => call === "docker buildx version").length, 1);
    assert.ok(result.out.split("\n").includes(`Buildx: ${BUILDX}`), result.out);
  });

  it("refuses when Buildx won't say its version, before the registry", () => {
    const dir = digests(folder());

    const result = run(
      dir,
      ["merge", dir],
      registry([
        {
          when: "docker buildx version",
          status: 1,
          stderr: "docker: unknown command: docker buildx\n",
        },
      ]),
      RELEASE_ENV,
    );

    assert.equal(result.code, 1);
    assert.match(result.err, /Buildx's version failed: docker: unknown command/);
    assert.deepEqual(result.calls, ["docker buildx version"]);
    assert.equal(result.outputs, "");
  });

  it("refuses a digest of another platform, a tag that moved, or an index that exists, creating nothing", () => {
    const cases = [
      [
        /linux\/amd64/,
        {
          when: `docker buildx imagetools inspect --format {{json .Image}} ghcr.io/owner/afkfleet-server@${DIGEST(1)}`,
          stdout: JSON.stringify({ architecture: "amd64", os: "linux" }),
        },
      ],
      [
        /one platform/,
        {
          when: `docker buildx imagetools inspect --format {{json .Image}} ghcr.io/owner/afkfleet-agent@${DIGEST(4)}`,
          stdout: JSON.stringify({ "linux/amd64": { architecture: "amd64", os: "linux" } }),
        },
      ],
      [
        /0\.2\.0-arm64/,
        {
          when: "docker buildx imagetools inspect --format {{json .Manifest}} ghcr.io/owner/afkfleet-server:0.2.0-arm64",
          stdout: JSON.stringify({ digest: DIGEST(9) }),
        },
      ],
      [
        /exists/,
        {
          when: "docker buildx imagetools inspect ghcr.io/owner/afkfleet-agent:0.2.0",
          anonymous: false,
          status: 0,
        },
      ],
      [
        /can't be checked/,
        {
          when: "docker buildx imagetools inspect ghcr.io/owner/afkfleet-agent:0.2.0",
          anonymous: false,
          status: 1,
          stderr: "connection reset\n",
        },
      ],
    ];

    for (const [message, override] of cases) {
      const dir = digests(folder());
      const result = run(dir, ["merge", dir], registry([override]), RELEASE_ENV);

      assert.equal(result.code, 1, `${message}: ${result.err}`);
      assert.match(result.err, message);
      assert.equal(result.outputs, "", `${message}`);
      assert.ok(!result.calls.some((call) => call.includes("imagetools create")), `${message}`);
    }
  });

  it("refuses an index that isn't exactly the two digests it was given", () => {
    const cases = [
      { manifests: [{ digest: DIGEST(1), platform: { os: "linux", architecture: "arm64" } }] },
      {
        manifests: [
          { digest: DIGEST(1), platform: { os: "linux", architecture: "arm64" } },
          { digest: DIGEST(3), platform: { os: "linux", architecture: "amd64" } },
          { digest: DIGEST(7), platform: { os: "unknown", architecture: "unknown" } },
        ],
      },
      {
        manifests: [
          { digest: DIGEST(1), platform: { os: "linux", architecture: "arm64" } },
          { digest: DIGEST(8), platform: { os: "linux", architecture: "amd64" } },
        ],
      },
      {
        manifests: [
          { digest: DIGEST(3), platform: { os: "linux", architecture: "arm64" } },
          { digest: DIGEST(1), platform: { os: "linux", architecture: "amd64" } },
        ],
      },
    ];

    for (const [index, raw] of cases.entries()) {
      const dir = digests(folder());
      const result = run(
        dir,
        ["merge", dir],
        registry([
          {
            when: "docker buildx imagetools inspect --raw ghcr.io/owner/afkfleet-server:0.2.0",
            stdout: JSON.stringify(raw),
          },
        ]),
        RELEASE_ENV,
      );

      assert.equal(result.code, 1, `case ${index}: ${result.err}`);
      assert.match(result.err, /afkfleet-server:0\.2\.0/, `case ${index}`);
      assert.equal(result.outputs, "", `case ${index}`);
    }
  });

  it("refuses digests files that aren't exactly one well-formed digest per image", () => {
    const two = `afkfleet-server=${DIGEST(1)}\nafkfleet-agent=${DIGEST(2)}\n`;
    const bad = [
      two,
      `${two}afkfleet-translator=sha256:abc\n`,
      `${two}afkfleet-other=${DIGEST(3)}\n`,
      `${two}afkfleet-translator=${DIGEST("b")}\nafkfleet-other=${DIGEST(3)}\n`,
      `${two}afkfleet-agent=${DIGEST(3)}\n`,
    ];

    for (const [index, text] of bad.entries()) {
      const dir = digests(folder());
      writeFileSync(path.join(dir, "digests-arm64.txt"), text);

      const result = run(dir, ["merge", dir], registry(), RELEASE_ENV);

      assert.equal(result.code, 1, `case ${index}`);
      assert.deepEqual(result.calls, [], `case ${index}`);
    }
    const missing = folder();
    assert.equal(run(missing, ["merge", missing], registry(), RELEASE_ENV).code, 1);
  });

  it("checks an anonymous pull of each index, and warns while one still needs a login", () => {
    const dir = digests(folder());
    const privately = run(dir, ["merge", dir], registry(), RELEASE_ENV);
    const publicDir = digests(folder());
    const publicly = run(
      publicDir,
      ["merge", publicDir],
      registry([
        {
          when: "docker buildx imagetools inspect ghcr.io/owner/afkfleet-server:0.2.0",
          anonymous: true,
        },
        {
          when: "docker buildx imagetools inspect ghcr.io/owner/afkfleet-agent:0.2.0",
          anonymous: true,
        },
        {
          when: "docker buildx imagetools inspect ghcr.io/owner/afkfleet-translator:0.2.0",
          anonymous: true,
        },
      ]),
      RELEASE_ENV,
    );

    assert.deepEqual(privately.anonymous, [
      "docker buildx imagetools inspect ghcr.io/owner/afkfleet-server:0.2.0",
      "docker buildx imagetools inspect ghcr.io/owner/afkfleet-agent:0.2.0",
      "docker buildx imagetools inspect ghcr.io/owner/afkfleet-translator:0.2.0",
    ]);
    assert.equal(privately.code, 0, privately.err);
    assert.match(privately.out, /^::warning::.*afkfleet-server.*Public/m);
    assert.match(privately.out, /^::warning::.*afkfleet-translator.*Public/m);
    assert.equal(publicly.code, 0, publicly.err);
    assert.doesNotMatch(publicly.out, /::warning::/);
  });
});

describe("release notes", () => {
  const INDEXES = { server: DIGEST(5), agent: DIGEST(6), translator: DIGEST("d") };

  it("are the approved body, with the host's files, the runbook at the tag and the images by digest", () => {
    assert.equal(
      notes({ version: "0.2.0", owner: "owner", ...INDEXES }),
      [
        "afkfleet 0.2.0",
        "",
        "Desktop app for Windows: afkfleet_0.2.0_x64-setup.exe",
        "How to install and use it: https://github.com/noah-gabel/afkfleet/blob/main/docs/using-the-app.md",
        "Files for hosting the server: afkfleet-deploy-0.2.0.tar.gz",
        "How to host it: https://github.com/noah-gabel/afkfleet/blob/v0.2.0/docs/runbook.md",
        "Server images:",
        `  ghcr.io/owner/afkfleet-server:0.2.0@${DIGEST(5)}`,
        `  ghcr.io/owner/afkfleet-agent:0.2.0@${DIGEST(6)}`,
        `  ghcr.io/owner/afkfleet-translator:0.2.0@${DIGEST("d")}`,
        "SHA-256 of every file: SHA256SUMS",
        "",
      ].join("\n"),
    );
  });

  it("print through the command line, and refuse a malformed digest", () => {
    const result = run(folder(), ["notes", "0.2.0", DIGEST(5), DIGEST(6), DIGEST("d")]);
    const malformed = run(folder(), ["notes", "0.2.0", DIGEST(5), DIGEST(6), "sha256:xyz"]);
    const missing = run(folder(), ["notes", "0.2.0", DIGEST(5), DIGEST(6)]);

    assert.equal(result.code, 0, result.err);
    assert.equal(result.out, notes({ version: "0.2.0", owner: "owner", ...INDEXES }));
    for (const refused of [malformed, missing]) {
      assert.equal(refused.code, 2);
      assert.equal(refused.out, "");
    }
  });
});

describe("release: usage", () => {
  it("refuses an unknown command and a missing outputs file", () => {
    assert.equal(run(folder(), []).code, 2);
    assert.equal(run(folder(), ["publish"]).code, 2);
    assert.equal(run(folder(), ["guard", "refs/tags/v0.2.0"], [], { GITHUB_OUTPUT: "" }).code, 2);
  });
});
