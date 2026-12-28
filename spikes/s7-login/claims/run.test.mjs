// node --test spikes/s7-login/claims/run.test.mjs
import assert from "node:assert/strict";
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, test } from "node:test";
import { heard, place, prepare, Refused, read, stamp, visit } from "./run.mjs";

const TEMP = mkdtempSync(join(tmpdir(), "s7-claims-"));
after(() => rmSync(TEMP, { recursive: true, maxRetries: 5 }));
const folder = () => mkdtempSync(join(TEMP, "one-"));
const NOW = new Date(2026, 11, 28, 9, 5, 7);

/** A `docker` whose container writes these lines, and the report if there's a text for it. */
function docker(root, { out = [], errors = [], report, build = 0, code = 0, hold = false }) {
  const file = join(root, "docker.mjs");
  writeFileSync(
    file,
    `import { appendFileSync, writeFileSync } from "node:fs";
     import { join } from "node:path";
     const args = process.argv.slice(2);
     appendFileSync(${JSON.stringify(join(root, "calls.txt"))}, args.join(" ") + " KIND=" + process.env.S7_KIND + "\\n");
     if (args.includes("build")) process.exit(${build});
     if (!args.includes("run")) process.exit(0);
     for (const line of ${JSON.stringify(errors)}) console.error(line);
     for (const line of ${JSON.stringify(out)}) console.log(line);
     const text = ${JSON.stringify(report ?? null)};
     if (text !== null) writeFileSync(join(process.env.S7_OUT, process.env.S7_REPORT), text);
     if (${hold}) {
       process.stdin.on("end", () => {
         appendFileSync(${JSON.stringify(join(root, "calls.txt"))}, "the input ended\\n");
         process.exit(4);
       }).resume();
       setTimeout(() => process.exit(9), 5000); // so that a tool that forgets it doesn't hang the test
     }
     else process.exitCode = ${code};`,
  );
  return [process.execPath, file];
}

async function run(options, more = {}) {
  const root = folder();
  const said = [];
  const code = await visit({ docker: docker(root, options), root, rig: true, say: (line) => said.push(line), now: NOW, ...more });
  return { root, code, said: said.join("\n"), calls: readFileSync(join(root, "calls.txt"), "utf8") };
}

test("a report is named and not shown", async () => {
  const { root, code, said, calls } = await run({ out: ["LISTENING", "STATUS", "STATUS", "JOINING", "LOGIN", "WRITTEN"], report: "S7MARKreport" });
  const file = join(root, "target", "s7-claims-rig", "login-20261228-090507.md");
  assert.equal(code, 0);
  assert.ok(said.includes(file));
  assert.ok(!said.includes("S7MARK"));
  assert.equal(said.split("looked whether").length, 2, "a word is said once");
  assert.equal(readFileSync(file, "utf8"), "S7MARKreport");
  assert.match(calls, /run --rm -T --service-ports .*KIND=rig/);
  assert.match(calls, /down --remove-orphans/);
});

test("a line that isn't one of the listener's words is counted and never shown", async () => {
  const { said } = await run({ out: ["LISTENING", "S7MARKline", "LOGIN S7MARK", "FAULT S7MARK", "WRITTEN"], errors: [], report: "x" });
  assert.ok(!said.includes("S7MARK"));
  assert.match(said, /^3 other lines/m);
});

test("what Docker says before anything listens is shown", async () => {
  const { code, said } = await run({ errors: ["port is already allocated"], code: 1 });
  assert.equal(code, 1);
  assert.match(said, /port is already allocated/);
});

test("a fault is named, and there is no report", async () => {
  const { root, code, said } = await run({ out: ["LISTENING", "LOGIN", "FAULT TOKEN"], code: 3 });
  assert.equal(code, 1);
  assert.match(said, /Nothing was written: the client data isn't a token\./);
  assert.deepEqual(readdirSync(join(root, "target", "s7-claims-rig")), ["kind"]);
});

test("without the file, the word alone isn't enough", async () => {
  const { code, said } = await run({ out: ["LISTENING", "WRITTEN"] });
  assert.equal(code, 1);
  assert.ok(!said.includes("The report:"));
});

test("a build that fails starts nothing", async () => {
  const { code, calls } = await run({ build: 1 });
  assert.equal(code, 1);
  assert.ok(!calls.includes(" run "));
});

test("without Docker it says so", async () => {
  const root = folder();
  const said = [];
  assert.equal(await visit({ docker: [join(root, "none")], root, rig: true, say: (line) => said.push(line) }), 1);
  assert.match(said.join("\n"), /is Docker Desktop installed/);
});

test("Ctrl-C ends the container by its input", async () => {
  const stopped = new AbortController();
  const said = [];
  const root = folder();
  const code = await visit({
    docker: docker(root, { out: ["LISTENING"], hold: true }),
    root,
    rig: true,
    say: (line) => {
      said.push(line);
      if (line.startsWith("Ready")) stopped.abort();
    },
    signal: stopped.signal,
  });
  assert.equal(code, 1);
  assert.match(said.join("\n"), /Stopped\. Nothing was written\./);
  assert.match(readFileSync(join(root, "calls.txt"), "utf8"), /^the input ended$/m);
});

test("each kind of run has a folder of its own and refuses the other's", () => {
  const root = folder();
  assert.notEqual(place(root, true), place(root, false));
  for (const rig of [true, false]) {
    prepare(place(root, rig), rig);
    prepare(place(root, rig), rig);
    assert.throws(() => prepare(place(root, rig), !rig), Refused);
  }
  writeFileSync(join(place(root, false), "kind"), "rig\n");
  assert.throws(() => prepare(place(root, false), false), Refused);
});

test("a folder that says nothing yet gets its kind, one that says anything else is refused", () => {
  const empty = folder();
  prepare(empty, false);
  assert.equal(readFileSync(join(empty, "kind"), "utf8"), "real\n");
  const other = folder();
  writeFileSync(join(other, "kind"), "");
  assert.throws(() => prepare(other, false), Refused);
});

test("the rig's settings work in the rig alone", () => {
  assert.deepEqual(read([], {}), { rig: false, over: undefined, raw: undefined });
  assert.deepEqual(read(["--rig"], { S7_CLAIMS_OVER: "a", S7_CLAIMS_RAW: "b" }), { rig: true, over: "a", raw: "b" });
  for (const name of ["S7_CLAIMS_OVER", "S7_CLAIMS_RAW", "S7_CLAIMS_MAIN"]) assert.throws(() => read([], { [name]: "a" }), Refused);
  for (const args of [["--real"], ["--rig", "x"], ["target/s7-claims"]]) assert.throws(() => read(args, {}), Refused);
});

test("only the listener's own words are heard", () => {
  assert.equal(heard("LOGIN").word, "LOGIN");
  assert.equal(heard("FAULT PLACE").fault, "PLACE");
  for (const line of ["", "login", "LOGIN ", "FAULT", "FAULT ", "FAULT toString", "toString", "constructor", "__proto__"]) assert.equal(heard(line), null);
});

test("every word and every fault of the listener's has a sentence", () => {
  const java = (name) => readFileSync(join(import.meta.dirname, "src/s7/claims", name), "utf8");
  const words = java("Listen.java").match(/enum Word \{([^}]*)\}/)[1].split(",").map((word) => word.trim());
  const faults = [...java("Fault.java").matchAll(/^ {4}([A-Z_]+)[,;]$/gm)].map((found) => found[1]);
  assert.equal(words.length, 7);
  assert.equal(faults.length, 12);
  for (const word of words) assert.ok(heard(word), word);
  for (const fault of faults) assert.ok(heard(`FAULT ${fault}`), fault);
});

test("the time in the name is two digits each", () => assert.equal(stamp(NOW), "20261228-090507"));

test("the compose file keeps the listener on this PC and out of every log", () => {
  const compose = readFileSync(join(import.meta.dirname, "compose.yaml"), "utf8");
  const ports = [...compose.matchAll(/^ {6}- "(.*:19132:19132.*)"$/gm)].map((found) => found[1]);
  assert.deepEqual(ports, ["127.0.0.1:19132:19132/tcp", "127.0.0.1:19132:19132/udp"]);
  for (const line of ["driver: none", "read_only: true", "cap_drop: [ALL]", "core: 1", 'enable_ip_masquerade: "false"', "no-new-privileges:true"])
    assert.ok(compose.includes(line), line);
  assert.equal(compose.match(/mem_limit: (.*)/)[1], compose.match(/memswap_limit: (.*)/)[1]);
  assert.ok(existsSync(join(import.meta.dirname, "log4j2.xml")));
});
