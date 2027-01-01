// node --test spikes/s7-login/claims/run.test.mjs
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import {
  existsSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, test } from "node:test";
import { setTimeout as sleep } from "node:timers/promises";
import { choose, heard, place, prepare, Refused, read, stamp, visit } from "./run.mjs";

const TEMP = mkdtempSync(join(tmpdir(), "s7-claims-"));
after(() => rmSync(TEMP, { recursive: true, maxRetries: 5 }));
const folder = () => mkdtempSync(join(TEMP, "one-"));
const NOW = new Date(2026, 11, 28, 9, 5, 7);

/** A `docker` whose container writes these lines, and the report if there's a text for it. */
function docker(
  root,
  { out = [], errors = [], report, build = 0, code = 0, hold = false, slow = false },
) {
  const file = join(root, "docker.mjs");
  writeFileSync(
    file,
    `import { spawn } from "node:child_process";
     import { appendFileSync, existsSync, writeFileSync } from "node:fs";
     import { join } from "node:path";
     const args = process.argv.slice(2);
     const where = ["KIND", "UDP", "ADVERTISE", "MINUTES"].map((name) => name + "=" + process.env["S7_" + name]).join(" ");
     appendFileSync(${JSON.stringify(join(root, "calls.txt"))}, args.join(" ") + " " + where + "\\n");
     if (args.includes("build") && ${slow}) {
       // Like Docker's: a program of its own does the work, and it doesn't end with the one that started it.
       const worker = spawn(process.execPath, ["-e", "setTimeout(() => {}, 20000)"], { stdio: "ignore", detached: true });
       writeFileSync(${JSON.stringify(join(root, "building"))}, [process.pid, worker.pid].join(" "));
       await new Promise((done) => worker.on("exit", done));
     }
     if (args.includes("build")) process.exit(${build});
     if (args[0] === "rm") writeFileSync(${JSON.stringify(join(root, "removed"))}, "");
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
       setInterval(() => existsSync(${JSON.stringify(join(root, "removed"))}) && process.exit(137), 50);
       setTimeout(() => process.exit(9), 5000); // so that a tool that forgets it doesn't hang the test
     }
     else process.exitCode = ${code};`,
  );
  return [process.execPath, file];
}

/** What the rig's runs get, and made-up addresses for the others. */
const RIG = { udp: "127.0.0.1", advertise: "", minutes: 30 };
const V = "172.16.0.1";
const L = "10.0.0.10";
const four = (address) => ({ address, netmask: "255.255.255.0", family: "IPv4", internal: false });
const PC = {
  adapters: () => ({ Ethernet: [four(L)], "vEthernet (WSL)": [four(V)] }),
  outward: async () => L,
  physical: async () => ["Ethernet"],
};
const never = () => assert.fail("nobody is asked");

async function run(options, { root = folder(), ...more } = {}) {
  const said = [];
  const code = await visit({
    docker: docker(root, options),
    root,
    rig: true,
    to: RIG,
    firewall: never,
    say: (line) => said.push(line),
    now: NOW,
    ...more,
  });
  return {
    root,
    code,
    said: said.join("\n"),
    calls: readFileSync(join(root, "calls.txt"), "utf8"),
  };
}

test("a report is named and not shown", async () => {
  const { root, code, said, calls } = await run({
    out: ["LISTENING", "STATUS", "STATUS", "JOINING", "LOGIN", "WRITTEN"],
    report: "S7MARKreport",
  });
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
  const { said } = await run({
    out: ["LISTENING", "S7MARKline", "LOGIN S7MARK", "FAULT S7MARK", "WRITTEN"],
    errors: [],
    report: "x",
  });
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
  assert.equal(
    await visit({
      docker: [join(root, "none")],
      root,
      rig: true,
      to: RIG,
      firewall: never,
      say: (line) => said.push(line),
    }),
    1,
  );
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
    to: RIG,
    firewall: never,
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

const alive = (pid) => {
  try {
    return process.kill(pid, 0);
  } catch {
    return false;
  }
};

/** Waits for something that comes in a moment, and gives up after five seconds. */
async function until(what) {
  for (let turn = 0; turn < 100 && !what(); turn++) await sleep(50);
  return what();
}

test("Ctrl-C during the build ends the build and everything it started", async () => {
  const stopped = new AbortController();
  const root = folder();
  const running = run(
    { slow: true, out: ["LISTENING", "WRITTEN"], report: "x" },
    { root, signal: stopped.signal },
  );
  const file = join(root, "building");
  assert.ok(await until(() => existsSync(file) && readFileSync(file, "utf8").includes(" ")));
  const pids = readFileSync(file, "utf8").split(" ").map(Number);
  stopped.abort();
  assert.ok(await until(() => !pids.some(alive)), "it still builds");
  const { code, said, calls } = await running;
  assert.equal(code, 1);
  assert.match(said, /Stopped\. Nothing was started\./);
  assert.ok(!said.includes("can't be built"));
  assert.ok(!calls.includes(" run "));
});

test("where the game looks and doesn't join, its version is named", async () => {
  const hint = /has it updated itself\? The listener says that it's 1\.26\.70/;
  assert.match((await run({ out: ["LISTENING", "STATUS", "FAULT NOBODY"], code: 3 })).said, hint);
  for (const out of [
    ["LISTENING", "FAULT NOBODY"],
    ["LISTENING", "STATUS", "JOINING", "FAULT NOBODY"],
    // A refused token never gets as far as JOINING.
    ["LISTENING", "STATUS", "CLOCK", "REFUSED", "FAULT NOBODY"],
    ["LISTENING", "STATUS", "REFUSED", "FAULT NOBODY"],
  ])
    assert.doesNotMatch((await run({ out, code: 3 })).said, hint);
  assert.match(heard("LISTENING").says, /In Minecraft 26\.70,/);
});

test("where the offer is turned down, it's Docker's clock and not the address", async () => {
  assert.match(heard("CLOCK").says, /clock/);
  assert.match(heard("REFUSED").says, /[Rr]estart Docker Desktop/);
  assert.match(heard("REFUSED").says, /home network .*doesn't help/);
});

test("a real run can have its folder elsewhere, and only from another program", async () => {
  const [root, elsewhere] = [folder(), join(folder(), "real")];
  const { code, calls } = await run(
    { out: ["LISTENING", "WRITTEN"], report: "x" },
    { root, rig: false, folder: elsewhere },
  );
  assert.equal(code, 0);
  assert.match(calls, /KIND=real/);
  assert.deepEqual(readdirSync(elsewhere).sort(), ["kind", "login-20261228-090507.md"]);
  assert.ok(!existsSync(place(root, false)));
  assert.ok(!("folder" in read([], { S7_FOLDER: "a", S7_OUT: "a" })));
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
  assert.deepEqual(read([], {}), {
    rig: false,
    open: false,
    adapter: false,
    over: undefined,
    raw: undefined,
  });
  assert.deepEqual(read(["--rig"], { S7_CLAIMS_OVER: "a", S7_CLAIMS_RAW: "b" }), {
    rig: true,
    open: false,
    adapter: false,
    over: "a",
    raw: "b",
  });
  assert.equal(read(["--rig"], { S7_CLAIMS_ADAPTER: "1" }).adapter, true);
  for (const name of ["S7_CLAIMS_OVER", "S7_CLAIMS_RAW", "S7_CLAIMS_MAIN", "S7_CLAIMS_ADAPTER"])
    assert.throws(() => read([], { [name]: "a" }), Refused);
  for (const args of [["--real"], ["--rig", "x"], ["target/s7-claims"]])
    assert.throws(() => read(args, {}), Refused);
});

const OPEN = ["--open-to-my-home-network-once"];

const git = (cwd, ...args) =>
  assert.equal(
    spawnSync("git", ["-c", "user.name=AfkBot1", "-c", "user.email=afkbot1@example.com", ...args], {
      cwd,
      stdio: "ignore",
    }).status,
    0,
    args.join(" "),
  );

/** A repository of its own, as the tool keeps in it that its exception was used. */
function repository() {
  const root = folder();
  git(root, "init", "-q");
  return root;
}
const REPOSITORY = repository();

/** A choice with made-up addresses, and everything that was said and asked. */
async function chosen(args, { answer = "yes", pc = PC, root = REPOSITORY, env = {} } = {}) {
  const said = [];
  const say = (line) => said.push(line);
  const ask = async (question) => {
    say(question);
    return answer;
  };
  const to = await choose(read(args, env), { root, pc, say, ask });
  return { to, said: said.join("\n"), root };
}

test("without a switch it's the address of Docker's own adapter, and nobody is asked", async () => {
  const { to, said } = await chosen([]);
  assert.deepEqual(to, { udp: V, advertise: V, minutes: 30 });
  assert.match(said, /^If Windows asks .* click Cancel/);
  assert.ok(!said.includes(V));
});

test("where that address isn't found it stops, and the home network's never takes its place", async () => {
  await assert.rejects(
    chosen([], { pc: { ...PC, adapters: () => ({ "vEthernet (WSL)": [four(L)] }) } }),
    Refused,
    "WSL's adapter has the home network's address",
  );
  await assert.rejects(
    chosen([], { pc: { adapters: () => ({ Ethernet: [four(L)] }), outward: async () => L } }),
    Refused,
  );
});

test("the rig never looks for an address of this PC", async () => {
  const pc = { adapters: never, outward: never };
  assert.deepEqual((await chosen(["--rig"], { pc })).to, RIG);
});

test("the rig's one case with that address takes the user's own way, and never the home network's", async () => {
  const env = { S7_CLAIMS_ADAPTER: "1" };
  const theirs = await chosen([]);
  const { to, said } = await chosen(["--rig"], { env, pc: { ...PC, physical: never } });
  assert.deepEqual([to, said], [theirs.to, theirs.said]);
  await assert.rejects(
    chosen(["--rig"], {
      env,
      pc: { ...PC, adapters: () => ({ Ethernet: [four(L)] }), physical: never },
    }),
    Refused,
  );
});

test("the firewall is looked at wherever an address of this PC opens, in the rig too", async () => {
  const { said } = await run(
    { out: ["LISTENING", "FAULT NOBODY"] },
    { to: { udp: V, advertise: V, minutes: 30 }, firewall: async () => [] },
  );
  assert.match(said, /no new firewall rule/);
});

test("the home network's address takes its own switch and a yes, for five minutes", async () => {
  const { to, said } = await chosen(OPEN);
  const { once, ...rest } = to;
  assert.deepEqual(rest, { udp: L, advertise: L, minutes: 5 });
  assert.ok(once);
  for (const words of [
    '"Ethernet"',
    "19132 over UDP",
    "every device in your home network",
    "five minutes at the most",
    "stays on 127.0.0.1",
    "click Cancel",
    "VPN must be off",
  ])
    assert.ok(said.includes(words), words);
  assert.ok(!said.includes(L));
});

test("over an adapter that isn't a real network card nothing opens, and nobody is asked", async () => {
  await assert.rejects(
    choose(read(OPEN, {}), {
      root: REPOSITORY,
      pc: { ...PC, physical: async () => ["WLAN"] },
      ask: never,
      say: never,
    }),
    /VPN/,
  );
});

test("anything but yes opens nothing", async () => {
  for (const answer of ["", "y", "Yes", "yes ", "no", "ja"])
    await assert.rejects(chosen(OPEN, { answer }), Refused, answer);
});

test("nothing but the whole switch turns it on", () => {
  assert.equal(read(OPEN, {}).open, true);
  for (const args of [
    ["--open"],
    ["--open-to-my-home-network"],
    [...OPEN, "--rig"],
    ["--rig", ...OPEN],
    [...OPEN, ...OPEN],
    [`${OPEN[0]}=1`],
  ])
    assert.throws(() => read(args, {}), Refused);
  assert.throws(() => read(OPEN, { S7_CLAIMS_OVER: "a" }), Refused);
  for (const name of ["S7_OPEN", "S7_UDP", "S7_ADVERTISE", "S7_MINUTES"])
    assert.equal(read([], { [name]: "1" }).open, false);
});

test("it's for one run: the second is refused before anybody is asked", async () => {
  const { to, root } = await chosen(OPEN, { root: repository() });
  const first = await run(
    { out: ["LISTENING", "FAULT NOBODY"], code: 3 },
    { root, rig: false, to, firewall: async () => [] },
  );
  assert.equal(first.code, 1);
  await assert.rejects(chosen(OPEN, { root }), /was allowed for one run/);
  assert.deepEqual((await chosen([], { root })).to.udp, V, "the other way isn't used up");
});

test("the one run counts in every worktree of the repository, and is kept in the folder they share", async () => {
  const root = repository();
  git(root, "commit", "-q", "--allow-empty", "-m", "one");
  const other = join(folder(), "other");
  git(root, "worktree", "add", "-q", "--detach", other);
  const { to } = await chosen(OPEN, { root: other });
  await run(
    { out: ["LISTENING", "FAULT NOBODY"], code: 3 },
    { root: other, rig: false, to, firewall: async () => [] },
  );
  for (const one of [root, other])
    await assert.rejects(chosen(OPEN, { root: one }), /was allowed for one run/);
  assert.ok(readdirSync(join(root, ".git")).some((name) => name.includes("home-network")));
});

test("where git can't say which repository this is, the exception isn't for now", async () => {
  await assert.rejects(chosen(OPEN, { root: folder() }), Refused);
});

test("with a yes in two windows only one of them opens it, whichever starts first", async () => {
  const root = repository();
  const [one, other] = [await chosen(OPEN, { root }), await chosen(OPEN, { root })];
  const over = { rig: false, firewall: async () => [] };
  await run({ out: ["LISTENING", "FAULT NOBODY"], code: 3 }, { ...over, root, to: one.to });
  const second = await run(
    { out: ["LISTENING", "WRITTEN"], report: "x" },
    { ...over, to: other.to },
  );
  assert.equal(second.code, 1);
  assert.match(second.said, /was allowed for one run/);
  assert.ok(!second.calls.includes(" run "));
});

test("a second window doesn't take back what the first one noted", async () => {
  const root = repository();
  const [one, other] = [await chosen(OPEN, { root }), await chosen(OPEN, { root })];
  const over = { rig: false, firewall: async () => [] };
  const stopped = new AbortController();
  const said = [];
  const first = run(
    { out: ["LISTENING"], hold: true },
    { ...over, to: one.to, signal: stopped.signal, say: (line) => said.push(line) },
  );
  assert.ok(await until(() => said.some((line) => line.startsWith("Ready"))));
  await run({ errors: ["the name is already in use"], code: 1 }, { ...over, to: other.to });
  await assert.rejects(chosen(OPEN, { root }), /was allowed for one run/, "while the first runs");
  stopped.abort();
  await first;
  await assert.rejects(chosen(OPEN, { root }), /was allowed for one run/, "and after it");
});

test("git is asked about this repository, whatever the environment names", async () => {
  const [root, another] = [repository(), repository()];
  const names = ["GIT_DIR", "GIT_COMMON_DIR", "GIT_WORK_TREE"];
  for (const name of names) process.env[name] = join(another, ".git");
  try {
    const { to } = await chosen(OPEN, { root });
    assert.ok(existsSync(join(to.once, "..", "HEAD")));
    assert.equal(realpathSync(join(to.once, "..")), realpathSync(join(root, ".git")));
  } finally {
    for (const name of names) delete process.env[name];
  }
});

test("a start that Docker refused doesn't use the one run up", async () => {
  const { to, root } = await chosen(OPEN, { root: repository() });
  await run(
    { errors: ["ports are not available"], code: 1 },
    { root, rig: false, to, firewall: async () => [] },
  );
  assert.deepEqual((await chosen(OPEN, { root })).to.udp, L);
});

test("Ctrl-C before the start starts nothing", async () => {
  const stopped = new AbortController();
  const firewall = async () => {
    stopped.abort();
    return [];
  };
  const { code, said, calls } = await run(
    { out: ["LISTENING", "WRITTEN"], report: "x" },
    { rig: false, to: { ...RIG, udp: V }, firewall, signal: stopped.signal },
  );
  assert.equal(code, 1);
  assert.ok(!calls.includes(" run "));
  assert.match(said, /Stopped\. Nothing was started\./);
});

test("Ctrl-C while the firewall is read doesn't wait for it, and the look after the run isn't cut short", async () => {
  const stopped = new AbortController();
  const signals = [];
  /** Like PowerShell's: it takes long, and ends early with nothing to say if it's stopped. */
  const firewall = (signal) => {
    signals.push(signal);
    setTimeout(() => stopped.abort(), 20);
    return new Promise((done) => {
      const long = setTimeout(() => done([]), 1000);
      signal?.addEventListener("abort", () => {
        clearTimeout(long);
        done("ended early");
      });
    });
  };
  const over = { rig: false, to: { ...RIG, udp: V }, firewall, signal: stopped.signal };
  const { calls, said } = await run({ out: ["LISTENING", "WRITTEN"], report: "x" }, over);
  assert.deepEqual(signals, [stopped.signal]);
  assert.ok(!calls.includes(" run "));
  assert.match(said, /Stopped\. Nothing was started\./);

  const later = new AbortController();
  const looks = [];
  await run(
    { out: ["LISTENING"], hold: true },
    {
      ...over,
      signal: later.signal,
      firewall: async (signal) => {
        looks.push(signal);
        return [];
      },
      say: (line) => line.startsWith("Ready") && later.abort(),
    },
  );
  assert.deepEqual(looks, [later.signal, undefined]);
});

test("Docker gets the address for the start alone, and nothing that is said or kept has it", async () => {
  for (const [args, address, minutes] of [
    [[], V, 30],
    [OPEN, L, 5],
  ]) {
    const { to } = await chosen(args);
    const { root, said, calls } = await run(
      { errors: [`ports are not available: ${address}:19132/udp is taken, ${address}`], code: 1 },
      { rig: false, to, firewall: async () => [] },
    );
    const [start, ...others] = [
      ...calls.split("\n").filter((line) => line.includes(" run ")),
      ...calls.split("\n").filter((line) => line && !line.includes(" run ")),
    ];
    assert.ok(start.endsWith(`UDP=${address} ADVERTISE=${address} MINUTES=${minutes}`), start);
    assert.ok(
      others.length >= 2 && others.every((line) => line.includes("UDP=127.0.0.1 ADVERTISE= ")),
      others.join("\n"),
    );
    assert.match(said, /ports are not available: \(this PC's address\):19132/);
    assert.ok(!said.includes(address));
    for (const file of readdirSync(join(root, "target"), {
      recursive: true,
      withFileTypes: true,
    }).filter((one) => one.isFile()))
      assert.ok(
        !readFileSync(join(file.parentPath, file.name), "utf8").includes(address),
        file.name,
      );
  }
});

test("when the time is over the container goes, also if it doesn't end by itself", async () => {
  const { calls, said, code } = await run(
    { out: ["LISTENING"], hold: true },
    { rig: false, to: { udp: L, advertise: L, minutes: 5 }, minute: 100, firewall: async () => [] },
  );
  assert.equal(code, 1);
  assert.match(calls, /^rm --force afkfleet-s7-claims-listener /m);
  assert.match(said, /The time is over\./);
});

test("a firewall rule that Windows made meanwhile is named with the way to remove it", async () => {
  const old = { action: "Allow", on: true, name: "old" };
  const made = { action: "Allow", on: true, name: "UDP Query User{1}C:\\it's" };
  const after = async (...answers) =>
    (
      await run(
        { out: ["LISTENING", "FAULT NOBODY"] },
        { rig: false, to: { ...RIG, udp: V }, firewall: async () => answers.shift() },
      )
    ).said;
  const said = await after([old], [old, made]);
  assert.match(said, /a new firewall rule for Docker/);
  assert.ok(said.includes("Remove-NetFirewallRule -Name 'UDP Query User{1}C:\\it''s'"));
  assert.ok(!said.includes("'old'"));
  assert.match(await after([old], [old]), /no new firewall rule/);
  assert.match(await after(null, [old]), /couldn't be read/);
  assert.match(await after([old], null), /couldn't be read/);
});

test("only the listener's own words are heard", () => {
  assert.equal(heard("LOGIN").word, "LOGIN");
  assert.equal(heard("FAULT PLACE").fault, "PLACE");
  for (const line of [
    "",
    "login",
    "LOGIN ",
    "FAULT",
    "FAULT ",
    "FAULT toString",
    "toString",
    "constructor",
    "__proto__",
  ])
    assert.equal(heard(line), null);
});

test("every word and every fault of the listener's has a sentence", () => {
  const java = (name) => readFileSync(join(import.meta.dirname, "src/s7/claims", name), "utf8");
  const words = java("Listen.java")
    .match(/enum Word \{([^}]*)\}/)[1]
    .split(",")
    .map((word) => word.trim());
  const faults = [...java("Fault.java").matchAll(/^ {4}([A-Z_]+)[,;]$/gm)].map((found) => found[1]);
  assert.equal(words.length, 9);
  assert.equal(faults.length, 12);
  for (const word of words) assert.ok(heard(word), word);
  for (const fault of faults) assert.ok(heard(`FAULT ${fault}`), fault);
});

test("the time in the name is two digits each", () => assert.equal(stamp(NOW), "20261228-090507"));

test("the compose file keeps the listener on this PC and out of every log", () => {
  const compose = readFileSync(join(import.meta.dirname, "compose.yaml"), "utf8");
  const ports = [...compose.matchAll(/^ {6}- "(.*:19132:19132.*)"$/gm)].map((found) => found[1]);
  assert.equal(ports.length, 2);
  assert.equal(ports[0], "127.0.0.1:19132:19132/tcp");
  assert.match(ports[1], /^\$\{S7_UDP:\?run\.mjs starts this\}:19132:19132\/udp$/);
  for (const line of [
    "driver: none",
    "read_only: true",
    "cap_drop: [ALL]",
    "core: 1",
    "DefaultGatewayIPv4: 10.213.77.14",
    "enable_ipv6: false",
    'dns: ["127.0.0.1"]',
    "no-new-privileges:true",
  ])
    assert.ok(compose.includes(line), line);
  assert.equal(compose.match(/mem_limit: (.*)/)[1], compose.match(/memswap_limit: (.*)/)[1]);
  assert.ok(existsSync(join(import.meta.dirname, "log4j2.xml")));
});
