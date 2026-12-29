// Tries the listener with made-up logins, and with our own translator. Test-only.
//   node spikes/s7-login/claims/rig/run.mjs image | <case>... | all | points | label | ours | keep | compared | adapter | down
// It starts containers, so it refuses to run unless the orchestrator's lock names this work. The listener's
// reports go into target/s7-claims-rig/, everything else into a new folder under target/s7-claims-tests/.
// It never makes, lists or reads target/s7-claims/, which is the real run's.
import { spawn, spawnSync } from "node:child_process";
import { randomInt } from "node:crypto";
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { createConnection } from "node:net";
import { networkInterfaces } from "node:os";
import { dirname, join, resolve } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { outward, rules, wsl } from "../adapters.mjs";
import { merge } from "./baseline.mjs";
import { accountToken, login, search } from "./login.mjs";
import { apart, digest, NAMES, wrong } from "./points.mjs";
import { relay } from "./relay.mjs";

const HERE = import.meta.dirname;
const CLAIMS = resolve(HERE, "..");
const ROOT = resolve(HERE, "../../../..");
const LISTENER = "afkfleet-s7-claims-rig-listener";
const TRANSLATOR = "afkfleet-s7-claims-translator";
const GAME = "afkfleet-s7-claims-game";
const OTHER = "afkfleet-s7-claims-other";
const NOW = new Date().toISOString().replace(/[-:]/g, "").replace("T", "-").slice(0, 15);
const OUT = join(ROOT, "target", "s7-claims-tests", NOW);
const REPORTS = join(ROOT, "target", "s7-claims-rig");

const git = spawnSync("git", ["rev-parse", "--path-format=absolute", "--git-common-dir"], {
  cwd: HERE,
  encoding: "utf8",
});
const lock = join(dirname(git.stdout.trim()), "target", "heavy-run.lock");
if (!existsSync(lock) || readFileSync(lock, "utf8").trim() !== "s7-claims") {
  console.error(`The container slot isn't ours: ${lock} doesn't say s7-claims.`);
  process.exit(3);
}

let failed = 0;
const check = (what, right, more = "") => {
  if (!right) failed++;
  console.log(`  ${right ? "ok   " : "FAIL "} ${what}${right || !more ? "" : `: ${more}`}`);
  return right;
};

function docker(args, env = {}, input) {
  const done = spawnSync("docker", args, {
    encoding: "utf8",
    input,
    env: { ...process.env, ...env },
    timeout: 20 * 60_000,
    windowsHide: true,
    maxBuffer: 1 << 26,
  });
  return { code: done.status, text: `${done.stdout}${done.stderr}`, out: done.stdout };
}
const clients = (args, env) => docker(["compose", "-f", join(HERE, "clients.yaml"), ...args], env);

/** Dumps of crashed programs in Docker Desktop's folder, by name and size. */
function dumps() {
  const folder = process.env.TEMP && join(process.env.TEMP, "wsl-crashes");
  return folder && existsSync(folder)
    ? readdirSync(folder).map((name) => `${name} ${statSync(join(folder, name)).size}`)
    : [];
}
const reports = (folder) => (existsSync(folder) ? readdirSync(folder).sort() : []);

/** The tool as the user starts it, but for --rig, or as a real run into the given folder of the rig's (real.mjs). */
class Tool {
  constructor(name, { main, advertise, adapter, real } = {}) {
    this.folder = join(OUT, name);
    mkdirSync(this.folder, { recursive: true });
    this.reports = real ?? REPORTS;
    this.listener = real ? "afkfleet-s7-claims-listener" : LISTENER;
    this.before = { reports: reports(this.reports), dumps: dumps() };
    this.said = "";
    const env = { ...process.env };
    if (!real) {
      env.S7_CLAIMS_RAW = join(this.folder, "container.txt");
      writeFileSync(env.S7_CLAIMS_RAW, "");
    }
    if (adapter && !real) env.S7_CLAIMS_ADAPTER = "1";
    if (main || advertise) env.S7_CLAIMS_OVER = join(HERE, "listener.yaml");
    if (main) env.S7_CLAIMS_MAIN = main;
    if (advertise) env.S7_CLAIMS_ADVERTISE = advertise;
    this.child = spawn(
      process.execPath,
      real ? [join(HERE, "real.mjs"), real] : [join(CLAIMS, "run.mjs"), "--rig"],
      { env, windowsHide: true },
    );
    for (const from of [this.child.stdout, this.child.stderr])
      from.on("data", (data) => (this.said += data));
    this.end = new Promise((done) => this.child.on("close", (code) => done(code)));
  }

  /** Until it said this, or ended. */
  async until(words, seconds = 60) {
    let over = false;
    this.end.then(() => (over = true));
    for (let tenths = 0; tenths < seconds * 10 && !this.said.includes(words) && !over; tenths++)
      await sleep(100);
    if (!this.said.includes(words)) throw new Error(`it never said "${words}":\n${this.said}`);
  }

  /** What Docker keeps of the container's output, asked while it's there. */
  logs() {
    writeFileSync(join(this.folder, "docker-logs.txt"), docker(["logs", this.listener]).text);
  }

  async finish(seconds = 90) {
    const code = await Promise.race([this.end, sleep(seconds * 1000).then(() => "still running")]);
    if (code === "still running") {
      this.child.stdin.end();
      docker(["rm", "--force", this.listener]);
      await this.end;
    }
    this.code = code;
    writeFileSync(join(this.folder, "tool.txt"), this.said);
    this.fresh = reports(this.reports).filter(
      (name) => !this.before.reports.includes(name) && name !== "kind",
    );
    for (const name of this.fresh) copyFileSync(join(this.reports, name), join(this.folder, name));
    this.report =
      this.fresh.length === 1 ? readFileSync(join(this.folder, this.fresh[0]), "utf8") : "";
    let left = "";
    for (let tries = 0; tries < 10; tries++) {
      left = docker(["ps", "-aq", "--filter", `name=${this.listener}`]).out.trim();
      if (left === "") break;
      await sleep(1000);
    }
    check("the container is gone", left === "", left);
    check(
      "no dump of its memory",
      dumps().every((dump) => this.before.dumps.includes(dump)),
    );
    return this;
  }
}

/** The made-up game, beside the listener or elsewhere on this PC. Its own folder stays out of the search. */
function play(name, made, { files = {}, where = "beside", to = LISTENER } = {}) {
  const folder = join(OUT, `${name}.game`);
  mkdirSync(folder, { recursive: true });
  writeFileSync(join(folder, "name"), made.name);
  writeFileSync(join(folder, "xuid"), made.xuid);
  for (const [file, bytes] of Object.entries({ ...made.web, ...files }))
    writeFileSync(join(folder, file), bytes);
  const done = clients(["run", "--rm", "-T", where, "s7.claims.Client", to], { S7_CASE: folder });
  writeFileSync(join(folder, "said.txt"), done.text);
  const address = done.text.match(/^address (.*)$/m)?.[1];
  if (address) made.marks.push({ what: "the game's address", value: address, allowed: false });
  for (const [, what, value] of done.text.matchAll(/^mark (\S+) (.*)$/gm))
    made.marks.push({ what, value: value.trim(), allowed: false });
  return done.text;
}

/** Bytes to the listener's TCP port, through this PC's own side of it. */
function sent(bytes) {
  return new Promise((done) => {
    const socket = createConnection({ host: "127.0.0.1", port: 19132 }, () => socket.write(bytes));
    socket.on("error", () => {});
    socket.on("data", () => {});
    socket.on("close", done);
    setTimeout(() => socket.destroy(), 1500);
  });
}

/** The login as text, its tokens decoded: what the search has to be able to find. */
function readable(made) {
  const text = made.packet.toString("latin1");
  const parts = text.match(/[A-Za-z0-9_-]{20,}/g) ?? [];
  return `${text}\n${parts.map((part) => Buffer.from(part, "base64url").toString("latin1")).join("\n")}`;
}

/** The marks as they are, for a login that's broken or has a claim so huge that the others drown in it. */
const bare = (made) => made.marks.map((mark) => mark.value).join("\n");

/** @param control what the search has to be able to find: the login, or its bare marks */
function clean(tool, made, wanted = true, control = readable(made)) {
  const { found, allowed, bytes, marks, pieces } = search(
    made.marks,
    [tool.folder, ...tool.fresh.map((name) => join(tool.reports, name))],
    control,
  );
  const text = `${marks} marks, ${pieces} pieces, looked for in ${bytes} bytes`;
  if (wanted)
    check(
      `nothing of the login but the two values (${text})`,
      found.length === 0,
      found.join(", "),
    );
  const elsewhere = Object.entries(allowed).filter(
    ([where, times]) => times > 0 && !/login-[0-9-]+\.(md|json)$/.test(where),
  );
  check(
    "the two values are in the report alone",
    elsewhere.length === 0,
    JSON.stringify(elsewhere),
  );
  return { found, allowed };
}

/** A login that's read: the made-up game sends it, and a report comes out. */
async function taken(name, change, options = {}) {
  const made = login(change);
  const tool = new Tool(name, options);
  await tool.until("Ready.", 900);
  const told = play(name, made, {
    ...options,
    files: { "1.packet": made.packet, ...(options.files?.(made) ?? {}) },
  });
  tool.logs();
  await tool.finish();
  check(
    "it ended with a report",
    tool.code === 0 && tool.fresh.length === 1,
    `${tool.code} ${tool.fresh}\n${tool.said}\n${told}`,
  );
  check("the game was told", told.includes("told: Read. You can close this."), told);
  return { tool, made, told };
}

/** Anything else: no report, and the kind of fault in words. */
async function fault(name, sentence, files, change, options) {
  console.log(` ${name}`);
  const made = login(change);
  const tool = new Tool(`fault-${name}`, options);
  await tool.until("Ready.", 900);
  play(`fault-${name}`, made, { files: files(made) });
  tool.logs();
  await tool.finish();
  check(`it says "${sentence}"`, tool.code === 1 && tool.said.includes(sentence), tool.said);
  check("and writes no report", tool.fresh.length === 0, tool.fresh.join());
  clean(tool, made, true, bare(made));
}

const row = (report, claim) =>
  report.split("\n").find((line) => line.startsWith(`| ${claim} | `)) ?? "";
const verdict = (report, claim) => row(report, claim).split(" | ")[1];

const CASES = {
  /** The whole login with a mark in every value. */
  async marks() {
    const { tool, made } = await taken("marks");
    const { allowed } = clean(tool, made);
    for (const name of ["GameVersion", "ServerAddress"])
      check(
        `${name}'s value is in the report`,
        Object.entries(allowed).some(([where, times]) => where.startsWith(name) && times > 0),
      );
    for (const claim of [
      "UnknownText",
      "UnknownNested",
      "UnknownNested.Inner.Deep[].Deeper",
      "UnknownNested.GameVersion",
      "UnknownPeople",
    ])
      check(`${claim} is extra`, verdict(tool.report, claim) === "extra", row(tool.report, claim));
    const [web, steps] = [
      tool.report.slice(tool.report.indexOf("## 4."), tool.report.indexOf("## 5.")),
      tool.report.slice(tool.report.indexOf("## 5.")),
    ];
    check(
      "both of the game's requests are in it",
      web.includes("### `GET /v1/join`: ") && web.includes("### `POST /v1/join/…`: "),
      web,
    );
    check(
      "the headers stand there as they were written",
      web.includes(
        "`Host`, `USER-agent`, `Accept`, `Accept-Language`, `Connection`, `Cookie`, `Authorization`, `X-Unknown`\n",
      ),
      web,
    );
    check("the offer's lines too", /`v`, `o`, `s`, .*`a tool`, `a x-unknown`\n/.test(web), web);
    for (const field of [
      "header x-unknown",
      "header cookie",
      "query other",
      "query more",
      "body a x-unknown",
    ])
      check(`${field} is extra`, verdict(web, field) === "extra", row(web, field));
    check(
      "the marks of the requests were among those looked for",
      ["id", "offer2", "offer3", "offer4", "offer5", "offer6"].every((what) =>
        made.marks.some((mark) => mark.what === what),
      ),
    );
    check(
      "the way up to the login is in order",
      /status.*\n2\. .*asks to join.*\n3\. .*connection is up.*\n4\. .*RequestNetworkSettings.*2259.*\n5\. .*NetworkSettings.*\n6\. .*Login.*2259/.test(
        steps,
      ),
      steps,
    );
  },
  /** The control: a listener that lets one value through. The search has to find it. */
  async leak() {
    const { tool, made } = await taken("leak", undefined, { main: "Leak" });
    const { found } = clean(tool, made, false);
    check(
      "the search finds the value that was let through, and only that",
      found.length > 0 && found.every((one) => /^(DeviceModel|a mark) in /.test(one)),
      JSON.stringify(found),
    );
    console.log(`        ${found.join("\n        ")}`);
  },
  /** Claims of a wrong type, and a huge one. */
  async odd() {
    const { tool, made } = await taken("odd", (parts, { word, number }) => {
      parts.client.GameVersion = number("VersionAsNumber");
      parts.client.ServerAddress = [word("AddressInAList")];
      parts.client.SkinData = { inside: word("SkinAsObject") };
      parts.client.DeviceOS = word("OsAsText");
      parts.client.Huge = word("Huge").repeat(60_000);
    });
    clean(tool, made, true, bare(made));
    check(
      "a version that's a number isn't shown",
      tool.report.includes("| GameVersion | not a string: number |"),
    );
    check(
      "an address in a list isn't shown",
      tool.report.includes("| ServerAddress | not a string: array |"),
    );
    check(
      "the huge claim is one line",
      row(tool.report, "Huge").includes("more than 1000 characters"),
      row(tool.report, "Huge"),
    );
  },
  async faults() {
    const whole = (made) => ({ "1.packet": made.packet });
    // The listener's own last look: here a value got into the report, and the report isn't written.
    await fault("a-value", "a value in it that doesn't belong there", whole, undefined, {
      main: "Caught",
    });
    await fault(
      "no-token",
      "the client data isn't a token",
      whole,
      (parts) => (parts.clientToken = "S7MARKnotoken"),
    );
    await fault(
      "no-claims",
      "a token's claims aren't JSON",
      whole,
      (parts) => (parts.clientToken = `e30.${Buffer.from("S7MARK").toString("base64url")}.x`),
    );
    await fault(
      "no-envelope",
      "the part with the login's tokens isn't JSON",
      whole,
      (parts) => (parts.envelope = "S7MARK{"),
    );
    await fault(
      "cut-short",
      "the login's parts are shorter than they say",
      whole,
      (parts) => (parts.cut = 100),
    );
    await fault(
      "not-the-rigs",
      "that wasn't the rig's made-up login",
      whole,
      (parts) => (parts.playerHeader.kid = "another"),
    );
    await fault("rubbish", "what came wasn't Bedrock's packets", (made) => ({
      "1.packet": Buffer.concat([Buffer.alloc(8, 0xff), made.packet.subarray(9, 400)]),
    }));
    await fault("rubbish-batch", "what came wasn't Bedrock's packets", (made) => ({
      batch: Buffer.concat([Buffer.from([0]), made.packet.subarray(0, 400)]),
    }));
    await fault("another-packet", "what came wasn't Bedrock's packets", (made) => ({
      "1.packet": Buffer.concat([Buffer.from([9]), made.packet.subarray(9, 400)]),
      leave: "",
    }));
  },
  /** Two logins at once: the first is read, the second is only counted. */
  async second() {
    const other = login();
    const { tool, made } = await taken("second", undefined, {
      files: () => ({ "2.packet": other.packet }),
    });
    clean(tool, made);
    // Of the second not even its two values, by the part that no other login has.
    const its = other.marks.map((mark) =>
      mark.allowed ? { ...mark, value: mark.value.match(/[0-9a-f]{12}/)[0], allowed: false } : mark,
    );
    clean(tool, { ...other, marks: [...made.marks.filter((mark) => mark.allowed), ...its] });
    check(
      "it says that another came",
      tool.said.includes("Another login came and wasn't read"),
      tool.said,
    );
    const again = play("second-later", login(), { files: {} });
    check("after the end nobody gets in", !again.includes("told:"), again);
  },
  /** What isn't a game's on the TCP port, with marks in it: it's passed over, and the login after it is read. */
  async web() {
    const made = login();
    const tool = new Tool("web");
    await tool.until("Ready.", 900);
    const mark = `S7MARK${Date.now()}${process.pid}`;
    made.marks.push({ what: "what others sent", value: mark, allowed: false });
    const heads = [
      `${mark}\r\n\r\n`,
      `${mark} /v1/join HTTP/1.1\r\n\r\n`,
      `GET /${mark} HTTP/1.1\r\nHost: ${mark}\r\n${mark}: 1\r\n\r\n`,
      `GET /v1/join HTTP/1.1\r\nLong: ${mark.repeat(2000)}\r\n\r\n`,
      `POST /v1/join/${mark} HTTP/1.1\r\nContent-Length: ${mark.length}\r\n\r\n${mark}`,
      `POST /v1/join/1 HTTP/1.1\r\nContent-Length: 999999\r\n\r\n${mark}`,
      Buffer.concat([Buffer.from([0x16, 3, 1, 2, 0]), Buffer.from(mark)]),
    ];
    for (const head of heads) await sent(head);
    check(
      "an offer from nobody is turned down",
      tool.said.includes("turned the game's offer"),
      tool.said,
    );
    const told = play("web", made, { files: { "1.packet": made.packet } });
    tool.logs();
    await tool.finish();
    check(
      "the login after them is read",
      tool.code === 0 && told.includes("told: Read. You can close this."),
      `${tool.said}\n${told}`,
    );
    check("TLS is said to have been tried", tool.report.includes("The game tries HTTPS."));
    clean(tool, made);
  },
  /** A token that ran out, by the listener's clock: the offer is turned down with the reason, and the next gets in. */
  async late() {
    const made = login();
    const tool = new Tool("late");
    await tool.until("Ready.", 900);
    const turned = play("late", made, { files: { late: "" } });
    await sleep(500);
    check(
      "it says that the clock is why",
      /by the clock in Docker[\s\S]*turned the game's offer/.test(tool.said) &&
        turned.includes("turned down"),
      `${tool.said}\n${turned}`,
    );
    const told = play("late-again", made, { files: { "1.packet": made.packet } });
    tool.logs();
    await tool.finish();
    check(
      "the next offer gets in",
      tool.code === 0 && told.includes("told: Read. You can close this."),
      `${tool.said}\n${told}`,
    );
    check(
      "the way up to the login has it",
      /isn't valid at this time.*\n\d\. The listener turned the offer down/.test(tool.report),
      tool.report.slice(tool.report.indexOf("## 5.")),
    );
    clean(tool, made);
    // Without a second try: the last thing the user reads mustn't blame the game's version.
    const alone = new Tool("late-alone");
    await alone.until("Ready.", 900);
    play("late-alone", made, { files: { late: "" } });
    await sleep(500);
    docker(["rm", "--force", LISTENER]);
    await alone.finish();
    check(
      "where nothing comes after it, the closing line doesn't blame the game's version",
      alone.code === 1 &&
        alone.said.includes("looked whether") &&
        alone.said.includes("Restart Docker Desktop") &&
        !alone.said.includes("updated itself"),
      alone.said,
    );
    check("and there's no report", alone.fresh.length === 0, alone.fresh.join());
  },
  /** A real run refuses the made-up login, and a listener refuses the other kind's folder. */
  async places() {
    const made = login();
    const folder = join(OUT, "places");
    mkdirSync(folder, { recursive: true });
    writeFileSync(join(folder, "kind"), "real\n");
    const compose = ["compose", "-p", "afkfleet-s7-claims-rig", "-f", join(CLAIMS, "compose.yaml")];
    const env = {
      S7_REPORT: "login-20260101-000000.md",
      S7_OUT: folder,
      S7_MINUTES: "30",
      S7_UDP: "127.0.0.1",
    };
    const run = [...compose, "run", "--rm", "-T", "--name", LISTENER, "listener"];
    const wrong = docker(run, { ...env, S7_KIND: "rig" }, "");
    check(
      "a run of the rig refuses a real run's folder",
      wrong.out.trim() === "FAULT PLACE",
      wrong.text,
    );
    // As a real run, but into this case's own folder: the listener itself has to tell the login's kind.
    const child = spawn("docker", run, {
      env: { ...process.env, ...env, S7_KIND: "real" },
      windowsHide: true,
    });
    let said = "";
    for (const from of [child.stdout, child.stderr]) from.on("data", (data) => (said += data));
    const end = new Promise((done) => child.on("close", done));
    for (let tenths = 0; tenths < 600 && !said.includes("LISTENING"); tenths++) await sleep(100);
    play("places", made, { files: { "1.packet": made.packet } });
    await Promise.race([end, sleep(30_000)]);
    child.stdin.end();
    await end;
    check("a real run refuses the rig's made-up login", said.includes("FAULT MADE_UP"), said);
    check(
      "nothing but its kind is in the folder",
      readdirSync(folder).join() === "kind",
      readdirSync(folder).join(),
    );
  },
  /** Nobody comes, and nobody ends it from outside: after its minute it's gone. */
  async time() {
    const folder = join(OUT, "time");
    mkdirSync(folder, { recursive: true });
    writeFileSync(join(folder, "kind"), "rig\n");
    const env = {
      ...process.env,
      S7_KIND: "rig",
      S7_REPORT: "login-20260101-000000.md",
      S7_OUT: folder,
      S7_MINUTES: "1",
      S7_UDP: "127.0.0.1",
    };
    const child = spawn(
      "docker",
      [
        "compose",
        "-p",
        "afkfleet-s7-claims-rig",
        "-f",
        join(CLAIMS, "compose.yaml"),
        "run",
        "--rm",
        "-T",
        "--name",
        LISTENER,
        "listener",
      ],
      { env, windowsHide: true },
    );
    let said = "";
    let from = 0;
    child.stdout.on("data", (data) => {
      said += data;
      if (from === 0 && said.includes("LISTENING")) from = Date.now();
    });
    const end = new Promise((done) => child.on("close", done));
    await Promise.race([end, sleep(90_000)]);
    const seconds = (Date.now() - from) / 1000;
    check(
      "it says that nobody came, and ends within its minute",
      from > 0 && said.trim().endsWith("FAULT NOBODY") && seconds > 40 && seconds < 60,
      `${seconds} s: ${said}`,
    );
    child.stdin.end();
    docker(["rm", "--force", LISTENER]);
    await end;
    check(
      "nothing but its kind is in the folder",
      readdirSync(folder).join() === "kind",
      readdirSync(folder).join(),
    );
  },
  /** What holds the container, looked at from outside, and whether it gets out. */
  async held() {
    const tool = new Tool("held");
    await tool.until("Ready.", 900);
    const [container] = JSON.parse(docker(["inspect", LISTENER]).out);
    const host = container.HostConfig;
    tool.logs();
    const logs = readFileSync(join(tool.folder, "docker-logs.txt"), "utf8");
    check(
      "Docker keeps no log",
      host.LogConfig.Type === "none" && /does not support reading/.test(logs),
      `${host.LogConfig.Type}: ${logs}`,
    );
    check("a read-only file system", host.ReadonlyRootfs === true);
    check(
      "no capability",
      host.CapDrop?.join() === "ALL" && !host.CapAdd?.length,
      JSON.stringify(host.CapDrop),
    );
    check(
      "no new privileges",
      host.SecurityOpt?.includes("no-new-privileges:true"),
      JSON.stringify(host.SecurityOpt),
    );
    check(
      "no dump",
      host.Ulimits?.some((limit) => limit.Name === "core" && limit.Hard === 1 && limit.Soft === 1),
      JSON.stringify(host.Ulimits),
    );
    check(
      "no swap",
      host.Memory > 0 && host.Memory === host.MemorySwap,
      `${host.Memory} ${host.MemorySwap}`,
    );
    check("not root", container.Config.User === "1000:1000", container.Config.User);
    check(
      "one folder of the PC's",
      container.Mounts.length === 1 && container.Mounts[0].Destination === "/out",
      JSON.stringify(container.Mounts),
    );
    const ports = Object.entries(host.PortBindings)
      .flatMap(([port, to]) => to.map((one) => `${port} ${one.HostIp}:${one.HostPort}`))
      .sort();
    check(
      "its ports are open on 127.0.0.1 alone",
      ports.join() === "19132/tcp 127.0.0.1:19132,19132/udp 127.0.0.1:19132",
      ports.join(),
    );
    const program = docker([
      "exec",
      LISTENER,
      "sh",
      "-c",
      "tr '\\0' ' ' < /proc/1/cmdline; ls /claims /claims/classes/s7/claims",
    ]).text;
    check(
      "the user's image has none of the rig's programs",
      /s7\.claims\.Listen/.test(program) && !/rig|Leak|Baseline|Client|Out\.class/.test(program),
      program,
    );
    const status = await fetch("http://127.0.0.1:19132/v1/join").then(
      (answer) => answer.json(),
      (error) => ({ error: String(error) }),
    );
    check(
      "this PC reaches it on 127.0.0.1",
      status.version === "1.26.70" && status.onlineAuth === true,
      JSON.stringify(status),
    );
    // An address on the internet, and Docker Desktop's own fixed address for the PC, where the listener's port is.
    const there = [
      "tcp:1.1.1.1:443",
      "tcp:192.168.65.254:19132",
      "name:example.com",
      "dns:1.1.1.1",
    ];
    // In the listener's own network, with its addresses, its routes and its names.
    const inside = docker([
      "run",
      "--rm",
      "--network",
      `container:${LISTENER}`,
      "--cap-drop",
      "ALL",
      "--read-only",
      "afkfleet-s7-claims-rig:test",
      "s7.claims.Out",
      ...there,
    ]).text;
    check(
      "the listener gets nowhere",
      there.every((one) => inside.includes(`${one} not reached`)),
      inside,
    );
    const control = clients(["run", "--rm", "-T", "elsewhere", "s7.claims.Out", ...there]).text;
    check(
      "the control: another network reaches all of it",
      there.every((one) => control.includes(`${one} reached`)),
      control,
    );
    // What's left: Docker's own virtual machine, at the network's first address, and there a port that another
    // container publishes, on 127.0.0.1 as everything of the rig's. Whatever comes in through the listener's own ports comes from that address too.
    docker([
      "run",
      "-d",
      "--rm",
      "--name",
      OTHER,
      "-p",
      "127.0.0.1:25585:8000",
      "--cap-drop",
      "ALL",
      "--entrypoint",
      "jwebserver",
      "afkfleet-s7-claims-rig:test",
      "-b",
      "0.0.0.0",
      "-p",
      "8000",
      "-d",
      "/claims",
    ]);
    let up = false;
    for (let tries = 0; tries < 20 && !up; tries++)
      up = await fetch("http://127.0.0.1:25585/").then(
        (answer) => answer.ok,
        () => sleep(500).then(() => false),
      );
    check("the control: the other container's port is open on this PC", up);
    const [another] = JSON.parse(docker(["inspect", OTHER]).out);
    const vm = ["tcp:10.213.77.1:25585", "tcp:10.213.77.1:2375", "tcp:10.213.77.1:53"];
    const itself = `tcp:${Object.values(another.NetworkSettings.Networks)[0].IPAddress}:8000`;
    const beside = [
      "run",
      "--rm",
      "--network",
      `container:${LISTENER}`,
      "--cap-drop",
      "ALL",
      "--read-only",
    ];
    const near = docker([
      ...beside,
      "afkfleet-s7-claims-rig:test",
      "s7.claims.Out",
      ...vm,
      itself,
    ]).text;
    check(
      "Docker's own virtual machine answers, and refuses that port and two of its own",
      vm.every((one) => near.includes(`${one} not reached (refused)`)),
      near,
    );
    check(
      "nor is the other container itself in reach",
      near.includes(`${itself} not reached`),
      near,
    );
    docker(["rm", "--force", OTHER]);
    tool.child.kill("SIGINT"); // Windows ends it at once, so nobody holds the listener's input any more
    await tool.finish();
    check("without the tool the listener ends", tool.fresh.length === 0, tool.fresh.join());
  },
  /** Through the published ports, TCP and UDP, from outside its network. */
  async door() {
    const names = clients([
      "run",
      "--rm",
      "-T",
      "--entrypoint",
      "getent",
      "elsewhere",
      "ahostsv4",
      "host.docker.internal",
    ]).out;
    const pc = names.match(/^(\d+(?:\.\d+){3})/m)?.[1];
    if (!check("this PC has an address for containers", pc !== undefined, names)) return;
    const { tool, made } = await taken("door", undefined, {
      advertise: pc,
      where: "elsewhere",
      to: "host.docker.internal",
    });
    clean(tool, made);
  },
};

/**
 * One login of our own translator's, into the given listener.
 * @param adapter the address the tool opens UDP on, if it's to go the user's own way. Every word that would name it
 *                is masked.
 * @param real    the folder of a real run's report, as {@link Tool} takes it
 * @param port    a port of this PC's, if the translator is to come from outside the listener's network
 * @param label   whether the device's name says that it's the bot, as the login tool's switch has it
 */
async function translated(name, account, { main, adapter, real, port, label = true } = {}) {
  const bare = (text) => (adapter ? text.replaceAll(adapter, "(this PC's address)") : text);
  const tool = new Tool(name, { main, adapter: adapter !== undefined, real });
  await tool.until("Ready.", 900);
  const [container] = JSON.parse(docker(["inspect", tool.listener]).out);
  const [network] = Object.values(container.NetworkSettings.Networks);
  if (adapter) {
    const open = Object.entries(container.NetworkSettings.Ports)
      .map(([port, to]) => `${port} ${(to ?? []).map((one) => `${one.HostIp}:${one.HostPort}`)}`)
      .sort();
    check(
      "Docker published TCP on 127.0.0.1 and UDP on that address, and nothing else",
      open.join() === `19132/tcp 127.0.0.1:19132,19132/udp ${adapter}:19132`,
      bare(open.join()),
    );
    const [udp, tcp] = ["udp", "tcp"].map((kind) =>
      windows().filter((one) => one.startsWith(kind)),
    );
    check(
      "Windows itself has exactly one UDP port open there, on that address",
      udp.join() === `udp ${adapter}`,
      `${udp.length} of them`,
    );
    check(
      "and exactly one TCP port, on 127.0.0.1",
      tcp.join() === "tcp 127.0.0.1",
      `${tcp.length} of them`,
    );
  }
  const compose = [
    "compose",
    "-p",
    GAME,
    "--project-directory",
    resolve(CLAIMS, ".."),
    "-f",
    resolve(CLAIMS, "../compose.yaml"),
    "-f",
    join(HERE, "translator.yaml"),
    ...(port ? ["-f", join(HERE, "outside.yaml")] : []),
  ];
  const env = {
    ...process.env,
    S7_ACCOUNT: account,
    S7_HOST: "mc.example.com",
    S7_PORT: String(port ?? 19132),
    S7_WORD: "0",
    S7_KEEP: "1",
    S7_LABEL: label ? "1" : "0",
    S7_CLAIMS_LISTENER: network.IPAddress,
  };
  const built = docker([...compose, "build", "translator"], env);
  if (built.code !== 0) throw new Error(built.text);
  const child = spawn(
    "docker",
    [...compose, "run", "--rm", "-T", "--service-ports", "--name", TRANSLATOR, "translator"],
    { env, windowsHide: true },
  );
  let said = "";
  for (const from of [child.stdout, child.stderr]) from.on("data", (data) => (said += data));
  const until = async (words) => {
    for (let tenths = 0; tenths < 1200 && !said.includes(words); tenths++) await sleep(100);
    if (!said.includes(words))
      throw new Error(bare(`the translator never said "${words}":\n${said}`));
  };
  try {
    await until("Binding proxy server to");
    child.stdin.write("account select 0\n");
    await until("Selected account 0");
    joined("127.0.0.1", 25583, (words) => (said += `${words}\n`));
    await tool.finish(60);
  } finally {
    child.stdin.end();
    await Promise.race([new Promise((done) => child.on("close", done)), sleep(20_000)]);
    docker(["rm", "--force", TRANSLATOR]);
    writeFileSync(join(OUT, `${name}.translator.txt`), bare(said));
  }
  check(
    "our translator's login was read",
    tool.code === 0 && tool.fresh.length === 1,
    bare(`${tool.said}\n${said.slice(-3000)}`),
  );
  return tool;
}

/**
 * The start of a Java 26.4.1 client's join, which is all it takes for ViaProxy to dial the server. ViaProxy says
 * that it binds its port before it has, so a join that's closed without a byte is made again.
 */
function joined(host, port, note, more = 10) {
  const varint = (value) => {
    const bytes = [];
    for (; value > 0x7f; value >>>= 7) bytes.push((value & 0x7f) | 0x80);
    return Buffer.from([...bytes, value]);
  };
  const text = (value) => Buffer.concat([varint(Buffer.byteLength(value)), Buffer.from(value)]);
  const frame = (...parts) => {
    const body = Buffer.concat(parts);
    return Buffer.concat([varint(body.length), body]);
  };
  const socket = createConnection({ host, port });
  let answered = false;
  let given = false;
  socket.on("error", (error) => note(`the join: ${error.code}`));
  socket.on("data", (data) => {
    answered = true;
    note(
      `the join got ${data.length} bytes: ${data
        .subarray(0, 300)
        .toString("latin1")
        .replace(/[^ -~]/g, ".")}`,
    );
  });
  socket.on("close", () => {
    note("the join was closed");
    if (!answered && !given && more > 0) setTimeout(() => joined(host, port, note, more - 1), 1000);
  });
  socket.on("connect", () => {
    note("the join is through");
    socket.write(
      frame(
        varint(0),
        varint(779),
        text("127.0.0.1"),
        Buffer.from([port >> 8, port & 0xff]),
        varint(2),
      ),
    );
    socket.write(frame(varint(0), text("AfkBot1"), Buffer.alloc(16, 1)));
  });
  setTimeout(() => {
    given = true;
    socket.destroy();
  }, 40_000).unref();
}

/**
 * A made-up saved account, planted as the login tool's own rig does it, but each with a number and a name of its own.
 * @param kid the key its token names. The rig's own is the default, and a real run refuses that one
 */
function account(name, kid) {
  const folder = join(OUT, `${name}.account`);
  mkdirSync(folder, { recursive: true });
  const planted = spawnSync(
    process.execPath,
    [resolve(CLAIMS, "../rig/secrets.mjs"), "plant", folder],
    { encoding: "utf8" },
  );
  if (planted.status !== 0) throw new Error(planted.stderr);
  const file = join(folder, "saves.json");
  const saves = JSON.parse(readFileSync(file, "utf8"));
  const token = saves.accountsV4[0].minecraftMultiplayerToken;
  token.token = accountToken(
    token.token,
    { xid: `2535${String(randomInt(1e12)).padStart(12, "0")}`, xname: `Marked ${randomInt(1e6)}` },
    kid,
  );
  writeFileSync(file, JSON.stringify(saves));
  return folder;
}

/** One login of our translator's against the game's own form, point by point (points.json). */
async function points() {
  const tool = await translated("points", account("points"), { main: "Baseline" });
  if (!tool.report) return;
  const said = JSON.parse(tool.report);
  for (const name of NAMES) {
    const why = wrong(name, said);
    check(`${name} has the game's form`, why === "", why);
  }
}

/** The login tool's --no-device-label: the device's name is ViaBedrock's own then, and nothing else is another. */
async function label() {
  const tool = await translated("label", account("label"), { main: "Baseline", label: false });
  if (!tool.report) return;
  const [said, ours] = [
    JSON.parse(tool.report),
    JSON.parse(readFileSync(join(CLAIMS, "baseline.json"), "utf8")),
  ].map(({ envelope, client, names }) => ({ envelope, client, names }));
  // One login has a digest of everything. The baseline has none of what each login has of its own.
  for (const part of ["envelope", "client"])
    for (const [name, claim] of Object.entries(said[part]))
      if (!ours[part][name]?.digest) delete claim.digest;
  const others = apart(ours, said);
  check(
    "only the device's name is another",
    others.join() === "client > DeviceModel",
    others.join(),
  );
  check(
    "it's ViaBedrock's own (SkinProvider.java)",
    said.client.DeviceModel.digest ===
      digest("MS-7E51 Micro-Star International Co., Ltd. (Unknown)"),
  );
}

const MERGED = join(OUT, "baseline.json");

/** Three logins of our translator's, two with one account and one with another, into one baseline. */
async function ours() {
  const [one, other] = [account("one"), account("other")];
  const logins = [];
  for (const [name, saved] of [
    ["ours-1", one],
    ["ours-2", one],
    ["ours-3", other],
  ]) {
    console.log(` ${name}`);
    const tool = await translated(name, saved, { main: "Baseline" });
    if (!tool.report) return;
    logins.push(JSON.parse(tool.report));
  }
  const merged = merge(logins);
  const theirs = ["ThirdPartyName", "ClientRandomId", "DeviceId", "SkinId"].filter(
    (claim) => merged.client[claim].digest !== undefined,
  );
  check(
    "no digest of what an account or a login has of its own",
    theirs.length === 0,
    theirs.join(),
  );
  writeFileSync(MERGED, `${JSON.stringify(merged, null, 1)}\n`);
  console.log(`  the baseline: ${MERGED} ("keep" puts it into place, and then: just fmt)`);
}

/** With the baseline in the image: another login of ours has to come out as nothing but the same. */
async function compared() {
  const tool = await translated("compared", account("third"));
  const verdicts = tool.report
    .split("\n")
    .filter((line) => /^\| .* \| (missing|extra|different) \| /.test(line));
  check(
    "nothing of our own is missing, extra or different",
    tool.report !== "" && verdicts.length === 0,
    verdicts.join("\n"),
  );
  check("and something is the same", (tool.report.match(/ \| same \| /g) ?? []).length > 40);
  const forms = tool.report
    .split("\n")
    .filter((line) => line.startsWith("- **Another type or format:**"));
  check(
    "no type or format is another, in the login or in the two requests",
    forms.length === 3 && forms.every((line) => line.endsWith(" none")),
    forms.join("\n"),
  );
  check(
    "no request is only ours or only the game's",
    !tool.report.includes("sends no such request") && !tool.report.includes("sent no such request"),
  );
}

/** The text files under a folder that name this address. */
function naming(address, folder) {
  return readdirSync(folder, { recursive: true, withFileTypes: true })
    .filter(
      (one) =>
        one.isFile() && readFileSync(join(one.parentPath, one.name), "latin1").includes(address),
    )
    .map((one) => one.name);
}

/** The relay's. If something else has it, the case ends with that error. */
const RELAY = 25584;

/** What Windows has open on the listener's port, as "udp" or "tcp" and the address. */
function windows() {
  const asked = `Get-NetUDPEndpoint -LocalPort 19132 -ErrorAction SilentlyContinue | ForEach-Object { 'udp ' + $_.LocalAddress }
Get-NetTCPConnection -LocalPort 19132 -State Listen -ErrorAction SilentlyContinue | ForEach-Object { 'tcp ' + $_.LocalAddress }`;
  return spawnSync("powershell.exe", ["-NoProfile", "-NonInteractive", "-Command", asked], {
    encoding: "utf8",
    windowsHide: true,
    timeout: 60_000,
  })
    .stdout.split(/\r?\n/)
    .filter(Boolean);
}

/** Our translator's login over that address, with the relay between the two. */
async function passage(name, saved, address, real) {
  check(
    "before, Windows has nothing open on the port",
    windows().length === 0,
    "is Minecraft running?",
  );
  const between = await relay({
    port: RELAY,
    to: address,
    listener: 19132,
    address: "192.168.65.254",
  });
  let tool;
  try {
    tool = await translated(name, saved, { adapter: address, port: RELAY, real });
  } finally {
    between.close();
  }
  const { there, back } = between.count;
  check(
    `its connection went from a program on Windows to that address and back (${there} and ${back} datagrams)`,
    there > 0 && back > 0,
  );
  check(
    "the login got through, and its steps are in order",
    /1\. .*HTTPS.*\n2\. .*status.*\n3\. .*asks to join.*\n4\. .*connection is up.*\n5\. .*RequestNetworkSettings.*\n6\. .*\n7\. .*Login/.test(
      tool.report,
    ),
    tool.report.slice(tool.report.indexOf("## 5.")),
  );
  check(
    "the tool compared the firewall's rules",
    /no new firewall rule|new firewall rules? for Docker/.test(tool.said),
    tool.said.replaceAll(address, "(this PC's address)"),
  );
  return tool;
}

/**
 * The whole way as the user's run goes it: the tool finds the address of Docker's and WSL's own adapter by itself,
 * TCP is on 127.0.0.1 and UDP on that address, and our translator's made-up login comes through both. Once as a
 * run of the rig, and once as a real one (real.mjs). What stands in for the game's own network part is relay.mjs,
 * the one way to the listener that the translator is told. It isn't part of "all", so that nothing but this name
 * ever opens a port on an address of this PC's. The address is in this program's memory alone, also to look
 * whether anything it leaves behind has it.
 */
async function adapter() {
  let address;
  try {
    address = wsl(networkInterfaces(), await outward());
  } catch (error) {
    return check("the one address is found", false, error.message);
  }
  check("the one address is found", true);
  const before = await rules();
  await passage("adapter", account("adapter"), address);

  console.log(" as a real run, by the user's own start, into a folder of the rig's");
  const folder = join(OUT, "real", "reports");
  const saved = account("real", "another");
  const tool = await passage("real", saved, address, folder);
  check(
    "the report says that it's a real run",
    tool.report.includes("**A real run:**") && !tool.report.includes("made up"),
    tool.report.slice(0, 300),
  );
  check(
    "its folder says so too, and has the one report",
    readFileSync(join(folder, "kind"), "utf8") === "real\n" && readdirSync(folder).length === 2,
    readdirSync(folder).join(),
  );
  const { xid, xname } = JSON.parse(
    Buffer.from(
      JSON.parse(
        readFileSync(join(saved, "saves.json"), "utf8"),
      ).accountsV4[0].minecraftMultiplayerToken.token.split(".")[1],
      "base64url",
    ).toString(),
  );
  check(
    "the account's name and number are in nothing it left",
    [xid, xname].every((value) => [tool.report, tool.said].every((text) => !text.includes(value))),
  );

  const after = await rules();
  const [had, has] = [before, after].map((all) =>
    all
      ?.map((rule) => `${rule.action} ${rule.on} ${rule.name}`)
      .sort()
      .join("\n"),
  );
  check(
    "Windows has the same rules for Docker as before",
    had !== undefined && had === has,
    "they changed, or can't be read",
  );
  const left = [
    ...naming(address, OUT),
    ...naming(address, REPORTS),
    ...naming(address, join(ROOT, "target", "s7-claims-build")),
  ];
  check("nothing it left behind names the address", left.length === 0, left.join());
}

function down() {
  docker(["rm", "--force", OTHER]);
  docker(["compose", "-p", GAME, "-f", join(HERE, "clients.yaml"), "down", "--remove-orphans"]);
  docker(
    [
      "compose",
      "-p",
      "afkfleet-s7-claims-rig",
      "-f",
      join(CLAIMS, "compose.yaml"),
      "down",
      "--remove-orphans",
    ],
    { S7_KIND: "rig", S7_REPORT: "x", S7_OUT: OUT, S7_MINUTES: "1", S7_UDP: "127.0.0.1" },
  );
  const left =
    docker(["ps", "-a", "--filter", "name=afkfleet-s7-claims", "--format", "{{.Names}}"]).out +
    docker(["network", "ls", "--filter", "name=afkfleet-s7-claims", "--format", "{{.Name}}"]).out;
  check("no container and no network is left", left.trim() === "", left);
}

mkdirSync(OUT, { recursive: true });
for (const what of process.argv.slice(2)) {
  console.log(`== ${what}`);
  if (what === "image") {
    const built = clients(["build", "--progress", "plain", "beside"]);
    writeFileSync(join(OUT, "image.log"), built.text);
    console.log(
      built.text
        .split("\n")
        .filter((line) => /warning|error|FAIL|tests, /i.test(line))
        .join("\n"),
    );
    if (
      !check("it builds, with the reducer's tests in it", built.code === 0, join(OUT, "image.log"))
    )
      break;
  } else if (what === "all") {
    for (const [name, run] of Object.entries(CASES)) {
      console.log(`== ${name}`);
      await run();
    }
  } else if (what === "points") await points();
  else if (what === "label") await label();
  else if (what === "ours") await ours();
  else if (what === "keep") copyFileSync(MERGED, join(CLAIMS, "baseline.json"));
  else if (what === "compared") await compared();
  else if (what === "adapter") await adapter();
  else if (what === "down") down();
  else if (Object.hasOwn(CASES, what)) await CASES[what]();
  else throw new Error(`no ${what}`);
}
console.log(failed ? `${failed} THINGS FAILED (${OUT})` : `all of it passed (${OUT})`);
process.exitCode = failed ? 1 : 0;
