// The translator's part of the repository, held together (ADR-0067, part A). Run with
// `just scripts-test`; what the image and its cage do is tried by the image's own build and by
// fleet-integration's `slow_smoke_the_translator_in_its_cage`.
//
// - The cage as deploy/compose.bedrock.yaml writes it: whoever changes it changes it here too.
// - The keeper, a crate of its own beside the workspace: the workspace's lints, no dependency.
// - Every image of a release: built, scanned and tested by the recipes, whichever they are.
// - What the image carries: the versions its notices and its Dockerfile name; and how it starts
//   Java, with which switches and settings nothing it writes can grow (the user's order).
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, it } from "node:test";
import { fileURLToPath } from "node:url";

import { instructions, problems } from "./harness-pins.mjs";
import { IMAGES } from "./release.mjs";

const ROOT = fileURLToPath(new URL("..", import.meta.url));
const read = (file) => readFileSync(join(ROOT, file), "utf8");

const DOCKERFILE = read("deploy/docker/translator.Dockerfile");
const JUSTFILE = read("justfile");

/** `text`'s lines without comments and blank ones. */
const written = (text) =>
  text.split("\n").filter((line) => line.trim() !== "" && !line.trim().startsWith("#"));

/** The commands of the recipe `name`, one a line. */
function recipe(name) {
  const lines = JUSTFILE.split("\n");
  const from = lines.findIndex((line) => new RegExp(`^${name}[ :]`).test(line));
  assert.ok(from >= 0, `no recipe ${name}`);
  const rest = lines.slice(from + 1);
  const to = rest.findIndex((line) => !line.startsWith("    "));
  return rest.slice(0, to < 0 ? undefined : to).map((line) => line.trim());
}

/** What the recipe `name` runs before its own commands. */
const needs = (name) =>
  JUSTFILE.match(new RegExp(`^${name}(?: [^:]*)?:(.*)$`, "m"))?.[1]
    .trim()
    .split(/\s+/) ?? [];

/** A TOML file's `[name]` table and those below it, `prefix` dropped from their names. */
function tables(toml, name, prefix) {
  const found = {};
  let current = null;
  for (const line of written(toml)) {
    const header = /^\[([^\]]+)\]$/.exec(line)?.[1];
    if (header !== undefined) {
      current = header.startsWith(name) ? header.slice(prefix.length) : null;
      if (current !== null) {
        found[current] = [];
      }
    } else if (current !== null) {
      found[current].push(line);
    }
  }
  return found;
}

describe("the translator's cage", () => {
  it("is this, word for word: changing it means changing it here, with an ADR", () => {
    assert.deepEqual(written(read("deploy/compose.bedrock.yaml")), [
      "services:",
      "  translator:",
      `    image: \${AFKFLEET_TRANSLATOR_IMAGE:?set AFKFLEET_TRANSLATOR_IMAGE in .env}`,
      '    user: "65532:65532"',
      "    read_only: true",
      "    cap_drop: [ALL]",
      "    security_opt:",
      "      - no-new-privileges:true",
      "    ulimits:",
      "      core: 1",
      "    restart: unless-stopped",
      "    logging:",
      "      driver: json-file",
      "      options:",
      "        max-size: 10m",
      '        max-file: "5"',
      "    tmpfs:",
      "      - /tmp:size=64m,noexec,nosuid,nodev",
      "    networks: [bedrock]",
      '    dns: ["127.0.0.1"]',
      `    mem_limit: \${AFKFLEET_TRANSLATOR_MEMORY:-1g}`,
      `    memswap_limit: \${AFKFLEET_TRANSLATOR_MEMORY:-1g}`,
      `    cpus: \${AFKFLEET_TRANSLATOR_CPUS:-1.0}`,
      `    pids_limit: \${AFKFLEET_TRANSLATOR_PIDS:-256}`,
      "  agent:",
      `    networks: ["\${AFKFLEET_AGENT_NETWORK:-fleet}", bedrock]`,
      "    depends_on:",
      "      translator:",
      "        condition: service_started",
      "networks:",
      "  bedrock:",
      "    driver: bridge",
      "    internal: true",
      "    enable_ipv6: false",
      "    driver_opts:",
      "      com.docker.network.bridge.gateway_mode_ipv4: isolated",
    ]);
  });

  it("is off by default: env.example and every other compose file leave it out", () => {
    const chosen = written(read("deploy/env.example")).filter((line) =>
      line.startsWith("COMPOSE_FILE="),
    );
    assert.deepEqual(chosen, ["COMPOSE_FILE=compose.yaml:compose.edge.yaml:compose.caddy.yaml"]);
    for (const file of [
      "compose.yaml",
      "compose.agent.yaml",
      "compose.caddy.yaml",
      "compose.edge.yaml",
      "compose.grpc.yaml",
      "compose.loopback.yaml",
      "compose.dev.yaml",
      "compose.dod.yaml",
    ]) {
      assert.doesNotMatch(written(read(`deploy/${file}`)).join("\n"), /translator|bedrock/i, file);
    }
  });
});

describe("the translator's keeper", () => {
  const manifest = read("translator/keeper/Cargo.toml");

  it("has the workspace's lints, word for word", () => {
    const workspace = tables(read("Cargo.toml"), "workspace.lints", "workspace.");

    assert.deepEqual(Object.keys(workspace), ["lints.rust", "lints.clippy"]);
    assert.deepEqual(tables(manifest, "lints", ""), workspace);
  });

  it("has no dependency, so the image's build fetches nothing for it", () => {
    assert.doesNotMatch(manifest, /^\[.*dependencies/m);
    assert.deepEqual(read("translator/keeper/Cargo.lock").match(/^name = .*$/gm), [
      'name = "afkfleet-translator"',
    ]);
  });

  it("is formatted, linted, documented and tested by a recipe of `check` and `ci`", () => {
    const at = "--manifest-path translator/keeper/Cargo.toml";

    assert.deepEqual(recipe("translator-check"), [
      `cargo fmt ${at} --check`,
      `cargo clippy --locked ${at} --all-targets -- -D warnings`,
      `cargo doc --locked ${at} --no-deps`,
      `cargo test --locked ${at}`,
    ]);
    assert.ok(needs("check").includes("translator-check"), "check");
    assert.ok(needs("ci").includes("translator-check"), "ci");
    assert.match(read(".github/workflows/ci.yml"), /^ {6}- run: just translator-check$/m);
    assert.ok(recipe("fmt").includes(`cargo fmt ${at}`), "fmt");
  });
});

describe("the release's images", () => {
  it("are all built by `just images`, with the release's labels", () => {
    const builds = recipe("images");

    assert.equal(builds.length, IMAGES.length);
    for (const [at, image] of IMAGES.entries()) {
      const dockerfile = `deploy/docker/${image.replace("afkfleet-", "")}.Dockerfile`;
      assert.ok(
        builds[at].startsWith(`docker build --file ${dockerfile} --tag ${image}:dev `),
        builds[at],
      );
      for (const label of ["VERSION", "REVISION", "CREATED"]) {
        assert.ok(
          builds[at].includes(`--build-arg "${label}={{ release_${label.toLowerCase()} }}"`),
          `${image}: ${label}`,
        );
      }
    }
  });

  it("are all scanned, each listed and each held to the gate", () => {
    const scan = recipe("image-scan");

    for (const image of IMAGES) {
      const name = image.replace("afkfleet-", "");
      const tar = `target/image-scan/${name}.tar`;
      for (const line of [
        `docker save --output ${tar} ${image}:dev`,
        `grype docker-archive:${tar} --output table --file target/image-scan/${name}.txt`,
        `grype docker-archive:${tar} --only-fixed --fail-on high`,
      ]) {
        assert.ok(scan.includes(line), line);
      }
    }
  });

  it("are all built and tested by the Stack workflow when what they're made of or the tests change", () => {
    const paths = read(".github/workflows/stack.yml")
      .match(/^ {4}paths:\n((?: {6}- .*\n)+)/m)[1]
      .match(/"[^"]+"/g);

    assert.ok(paths.includes('"deploy/**"'));
    assert.ok(paths.includes('"translator/**"'));
    assert.ok(paths.includes('"crates/fleet-integration/tests/integration/smoke/**"'));
    assert.ok(paths.includes('".config/nextest.toml"'));
  });
});

describe("the translator's plugin", () => {
  const folder = "translator/plugin/src/afkfleet/translator";
  const sources = readdirSync(join(ROOT, folder)).map((file) => [file, read(`${folder}/${file}`)]);

  it("prints sentences of a closed list alone, and the keeper knows each of them", () => {
    const said = new Map(sources).get("Say.java");
    const sentences = [...said.matchAll(/^ {4}[A-Z_]+\("(.*)"\)[,;]$/gm)].map((match) => match[1]);
    const known = read("translator/keeper/src/lines.rs").match(/^const PLUGIN: .*?^\];/ms)[0];

    assert.ok(sentences.length > 3);
    assert.deepEqual(
      sentences,
      [...known.matchAll(/"(.*)"/g)].map((match) => match[1]),
    );
    for (const [file, source] of sources) {
      const prints = source.match(/System\.(out|err)|printStackTrace|getLogger|\bLogger\b/g) ?? [];
      assert.deepEqual(prints, file === "Say.java" ? ["System.out"] : [], file);
    }
  });

  it("knows how long the bot waits for a click's answer", () => {
    const ours = new Map(sources).get("Session.java").match(/PATIENCE_MS = (\d+);/)[1];
    const bots = read("crates/fleet-core/src/script/menu/gate.rs").match(
      /UNANSWERED_AFTER: Duration = Duration::from_secs\((\d+)\);/,
    )[1];
    assert.equal(Number(ours), Number(bots) * 1000);
  });

  it("reads no token with a library, and passes on no other fault's words", () => {
    for (const [file, source] of sources) {
      assert.doesNotMatch(source, /jsonwebtoken|jose4j|\bJwts?\b/, file);
      assert.doesNotMatch(source, /getMessage|getLocalizedMessage|getCause|initCause/, file);
      if (file !== "Handlers.java") {
        // Handlers names a packet's kind, before anybody is let through.
        const faults = source.match(/new \w*(Exception|Error)\([^;]*;/g) ?? [];
        for (const fault of faults) assert.match(fault, /^(new \w+\()+"[^"+]*"\)+;$/, file);
      }
    }
  });

  it("is played the way it's written: nothing outside it can switch it", () => {
    assert.ok(sources.length > 5);
    for (const [file, source] of sources) {
      assert.doesNotMatch(
        source,
        /getenv|getProperty|Boolean\.getBoolean|(Integer|Long)\.getInteger/,
        file,
      );
    }
    assert.deepEqual(
      instructions(DOCKERFILE).filter((instruction) => instruction.startsWith("ENV ")),
      [],
    );
  });
});

describe("the translator's image", () => {
  it("pins every input and fetches nothing after its download", () => {
    assert.deepEqual(problems(DOCKERFILE), []);
  });

  it("carries the versions its notices name", () => {
    const notices = read("translator/NOTICES.md");
    const viaproxy = DOCKERFILE.match(/releases\/download\/v([\d.]+)\/ViaProxy-([\d.]+)\.jar/);
    const java = DOCKERFILE.match(/^# Temurin ([\d.]+\+\d+),/m)[1];

    assert.equal(viaproxy[1], viaproxy[2]);
    assert.ok(notices.includes(`/ViaProxy/tree/v${viaproxy[1]}>`), viaproxy[1]);
    assert.ok(notices.includes(java), java);
  });

  // The build's own check starts Java with a line of its own, so it can't notice a change here.
  it("starts Java like this, word for word: no log file, no core, no crash report, no counters", () => {
    const started = (keyword) =>
      instructions(DOCKERFILE)
        .filter((instruction) => instruction.startsWith(`${keyword} `))
        .map((instruction) => JSON.parse(instruction.slice(keyword.length)));

    assert.deepEqual(started("ENTRYPOINT"), [["/usr/local/bin/afkfleet-translator"]]);
    assert.deepEqual(started("CMD"), [
      [
        "run",
        "/opt/java/openjdk/bin/java",
        "-Xmx512M",
        "-XX:-CreateCoredumpOnCrash",
        "-XX:+SuppressFatalErrorMessage",
        "-XX:-UsePerfData",
        "-XX:+DisableAttachMechanism",
        "-XX:+ExitOnOutOfMemoryError",
        "-Djava.awt.headless=true",
        "-Djava.library.path=/opt/translator/native",
        "-Dlibrary.jline.path=/opt/translator/native",
        "-Dlog4j2.configurationFile=/opt/translator/log4j2.xml",
        "-DskipUpdateCheck=true",
        "-jar",
        "/opt/translator/ViaProxy.jar",
        "cli",
        "--bind-address",
        "0.0.0.0:25568",
        "--backend-address",
        "127.0.0.1:1",
        "--backend-version",
        "Bedrock 1.26.70",
        "--auth-method",
        "NONE",
      ],
    ]);
  });

  it("is rehearsed in its build with the image's own start", () => {
    const [, , ...image] = JSON.parse(
      instructions(DOCKERFILE)
        .find((instruction) => instruction.startsWith("CMD "))
        .slice(4),
    );
    const rehearsed = read("translator/planted/check.sh")
      .match(/^as_the_image\(\) \{\n\t"\$@" "\$java" ([^}]*)\n\}$/m)[1]
      .replaceAll("\\\n", " ")
      .match(/"[^"]*"|\S+/g)
      .map((word) => word.replaceAll('"', ""));

    assert.deepEqual(rehearsed, image);
  });

  it("is well only when both of its ports answer", () => {
    assert.deepEqual(
      instructions(DOCKERFILE).filter((instruction) => /^(EXPOSE|HEALTHCHECK) /.test(instruction)),
      [
        "EXPOSE 25568 25569",
        'HEALTHCHECK --interval=10s --timeout=5s --start-period=60s --start-interval=1s --retries=3 CMD ["/usr/local/bin/afkfleet-translator", "healthcheck", "127.0.0.1:25568", "127.0.0.1:25569"]',
      ],
    );
  });

  // The stack test shows what it's for: nothing else in the container can write into the keeper's log.
  it("lets nobody read the keeper's program, word for word: it may only be run", () => {
    const last = instructions(DOCKERFILE.slice(DOCKERFILE.lastIndexOf("\nFROM ")));

    assert.deepEqual(
      last.filter((instruction) => /^(COPY|ADD|RUN)\b/.test(instruction)),
      [
        "COPY --from=rehearsed /runtime /opt/java/openjdk",
        "COPY --from=rehearsed /opt/translator /opt/translator",
        "COPY --from=rehearsed --chmod=0111 /usr/local/bin/afkfleet-translator /usr/local/bin/afkfleet-translator",
      ],
    );
  });

  it("gives ViaBedrock these settings, word for word: nothing cached on disk", () => {
    assert.deepEqual(written(read("translator/viabedrock.yml")), [
      'blob-cache: "disabled"',
      "translate-resource-packs: false",
      'pack-cache: "disabled"',
    ]);
  });

  it("has its build's shell scripts checked like the operators'", () => {
    const planted = readdirSync(join(ROOT, "translator/planted"));
    const scripts = planted.filter((file) => file.endsWith(".sh")).sort();

    assert.deepEqual(scripts, ["check.sh", "copied.sh"]);
    for (const script of scripts) {
      assert.ok(recipe("sh-check")[0].split(" ").includes(`translator/planted/${script}`), script);
    }
  });
});
