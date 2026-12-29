// Spike S7 (Plan.md P18.45): takes one Bedrock login on this PC and writes down which claims it has, without
// their values. README.md says what the user does with it.
//   node spikes/s7-login/claims/run.mjs          the real game's login, into target/s7-claims/
//   node spikes/s7-login/claims/run.mjs --rig    a made-up one, into target/s7-claims-rig/ (rig/run.mjs)
// The user alone, once, and only if the first doesn't get the real game through (README.md):
//   node spikes/s7-login/claims/run.mjs --open-to-my-home-network-once
import { spawn, spawnSync } from "node:child_process";
import {
  closeSync,
  existsSync,
  mkdirSync,
  openSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { networkInterfaces } from "node:os";
import { join, resolve } from "node:path";
import { createInterface } from "node:readline";
import { changed, home, outward, physical, Refused, rules, wsl } from "./adapters.mjs";

export { Refused };

const HERE = import.meta.dirname;
const ROOT = resolve(HERE, "../../..");
export const ADDRESS = "127.0.0.1";
export const PORT = 19132;
/** The game this is for, as its title screen says it. The listener says that it's a server of this version. */
const GAME = "26.70";
/** Long on purpose: nobody types it by accident. Nothing else turns it on. */
const HOME = "--open-to-my-home-network-once";

/** The listener's words (Listen.java), and what they mean. It has no others, and no other line is shown. */
const WORDS = {
  LISTENING: `Ready. In Minecraft ${GAME}, add a server with the address ${ADDRESS} and the port ${PORT}, and join it.`,
  STATUS: "The game looked whether the server is there.",
  JOINING: "The game asks to join.",
  CLOCK:
    "The game's token isn't valid at this time by the clock in Docker. That clock can be wrong after the PC slept.",
  REFUSED:
    "The listener turned the game's offer for the connection down, so the game can't get in this time. Restart Docker Desktop and run this once more. The way over the home network doesn't help here.",
  CONNECTED: "The connection is up.",
  LOGIN: "The login arrived.",
  WRITTEN: "It was read. The game can be closed.",
  SECOND: "Another login came and wasn't read: one is all this takes.",
};

/** The kinds of fault (Fault.java). */
const FAULTS = {
  START: "the listener couldn't start",
  NOBODY: "nobody joined in time",
  RUBBISH: "what came wasn't Bedrock's packets",
  LENGTHS: "the login's parts are shorter than they say",
  ENVELOPE: "the part with the login's tokens isn't JSON",
  TOKEN: "the client data isn't a token",
  CLAIMS: "a token's claims aren't JSON, or are nested without end",
  MADE_UP: "that was the rig's made-up login, and this is a real run",
  NOT_MADE_UP: "that wasn't the rig's made-up login, and this is a run of the rig",
  PLACE: "the report's folder belongs to the other kind of run, or can't be written to",
  VALUE: "the finished report had a value in it that doesn't belong there, so it wasn't written",
  INSIDE: "the listener has a fault of its own",
};

export function read(args, env) {
  const rig = args.length === 1 && args[0] === "--rig";
  const open = args.length === 1 && args[0] === HOME;
  if (args.length && !rig && !open)
    throw new Refused("It takes no arguments. README.md says what else there is.");
  // The rig may put a compose file of its own over the listener's. A real run is only ever the plain one.
  if (!rig && Object.keys(env).some((name) => name.startsWith("S7_CLAIMS_")))
    throw new Refused(
      "There are settings of the rig in the environment (S7_CLAIMS_…), and this is a real run.",
    );
  return {
    rig,
    open,
    adapter: rig && env.S7_CLAIMS_ADAPTER === "1",
    over: rig ? env.S7_CLAIMS_OVER : undefined,
    raw: rig ? env.S7_CLAIMS_RAW : undefined,
  };
}

/**
 * The game runs on this PC, and Windows' firewall doesn't filter what a PC sends to itself, whichever of its
 * addresses it takes. So nobody has to be let in (README.md).
 */
const CANCEL =
  "If Windows asks whether Docker may be reached from networks, click Cancel: the game is on this PC, and nobody else has to get in.";

const spent = (note) =>
  `Nothing was started: this was allowed for one run, and that run was made or is still going. To allow it once more, delete ${note}`;

/** Without what could name another repository than the one git is started in. */
const plain = () =>
  Object.fromEntries(Object.entries(process.env).filter(([name]) => !/^GIT_/i.test(name)));

/**
 * The file that says the exception was used. It holds nothing but that, and lies in the git folder that all
 * worktrees of this repository share, so that the one run counts in each of them.
 */
function used(root) {
  const git = spawnSync("git", ["rev-parse", "--path-format=absolute", "--git-common-dir"], {
    cwd: root,
    env: plain(),
    encoding: "utf8",
    windowsHide: true,
  });
  const shared = git.status === 0 ? git.stdout.trim() : "";
  if (!shared)
    throw new Refused(
      "Nothing was started: git doesn't say where this repository keeps its own files, and this has to be noted there, as it's for one run.",
    );
  return join(shared, "afkfleet-s7-home-network-used");
}

/**
 * Where the connection's own part (UDP) listens, and for how long. The way in (TCP) is always `ADDRESS`.
 * @param pc what there is to know of this PC: its adapters, the address it reaches the outside from, and which
 *           adapters are real network cards
 * @param ask puts a question to whoever sits there, and gives the answer
 */
export async function choose({ rig, open, adapter }, { root, pc, ask, say }) {
  // One case of the rig's goes the user's own way instead (rig/run.mjs adapter).
  if (rig && !adapter) return { udp: ADDRESS, advertise: "", minutes: 30 };
  if (!open) {
    const udp = wsl(await pc.adapters(), await pc.outward());
    say(CANCEL);
    return { udp, advertise: udp, minutes: 30 };
  }
  const once = used(root);
  if (existsSync(once)) throw new Refused(spent(once));
  const { name, address: udp } = home(await pc.adapters(), await pc.outward(), await pc.physical());
  say(`This is the exception, allowed for ONE run because the real game didn't get through without it.

What opens: port ${PORT} over UDP, on one address of this PC, the one that its network adapter "${name}" has in your
home network. No other address, and nothing on your router. While it's open, every device in your home network can
reach that port. The way in (TCP) stays on ${ADDRESS}.
For how long: until one login arrived, and for five minutes at the most.
A VPN must be off: some pass for an ordinary network card, and the port would then be open in the VPN's network
instead. If one is on, answer no, switch it off and start again.
${CANCEL}
`);
  if ((await ask('Is every VPN off, and shall it open? Type "yes": ')) !== "yes")
    throw new Refused("Nothing was started.");
  return { udp, advertise: udp, minutes: 5, once };
}

export function place(root, rig) {
  return join(root, "target", rig ? "s7-claims-rig" : "s7-claims");
}

/** Makes the folder and lets it say its kind. One that says the other kind is refused; the listener looks too. */
export function prepare(folder, rig) {
  const kind = rig ? "rig" : "real";
  mkdirSync(folder, { recursive: true });
  const says = join(folder, "kind");
  try {
    writeFileSync(says, `${kind}\n`, { flag: "wx" });
  } catch (error) {
    if (error.code !== "EEXIST") throw error;
  }
  if (readFileSync(says, "utf8").trim() !== kind)
    throw new Refused(`${folder} isn't a folder for this kind of run.`);
}

/** What a line of the listener's means, or null for any other line. */
export function heard(line) {
  if (Object.hasOwn(WORDS, line)) return { word: line, says: WORDS[line] };
  const fault = line.startsWith("FAULT ") ? line.slice(6) : "";
  return Object.hasOwn(FAULTS, fault)
    ? { fault, says: `Nothing was written: ${FAULTS[fault]}.` }
    : null;
}

export function stamp(now) {
  const two = (number) => String(number).padStart(2, "0");
  return `${now.getFullYear()}${two(now.getMonth() + 1)}${two(now.getDate())}-${two(now.getHours())}${two(now.getMinutes())}${two(now.getSeconds())}`;
}

/**
 * One listener from its start to its end.
 * @param docker what `docker` is, as a program and its first arguments
 * @param say    where the sentences go
 * @param to     what {@link choose} chose
 * @param firewall reads the firewall's rules for Docker, until the signal it's given
 * @param folder where the report goes. The rig alone names one: the command line has no word for it
 * @returns the exit code: 0 only with a report
 */
export async function visit({
  docker,
  root,
  rig,
  over,
  raw,
  say,
  signal,
  to,
  firewall,
  folder = place(root, rig),
  now = new Date(),
  minute = 60_000,
}) {
  const without = (why) => {
    say(why);
    return 1;
  };
  prepare(folder, rig);
  const project = `afkfleet-s7-claims${rig ? "-rig" : ""}`;
  const container = `${project}-listener`;
  const report = `login-${stamp(now)}.${rig && process.env.S7_CLAIMS_MAIN === "Baseline" ? "json" : "md"}`;
  const files = ["-f", join(HERE, "compose.yaml"), ...(over ? ["-f", over] : [])];
  const [program, ...first] = docker;
  const start = (args, stdio, { udp, advertise } = { udp: ADDRESS, advertise: "" }) =>
    spawn(program, [...first, ...args], {
      stdio,
      windowsHide: true,
      env: {
        ...process.env,
        S7_KIND: rig ? "rig" : "real",
        S7_REPORT: report,
        S7_OUT: folder,
        S7_MINUTES: String(to.minutes),
        S7_UDP: udp,
        S7_ADVERTISE: advertise,
      },
    });
  // Docker gets the address for the one command that needs it, and no line that names it goes any further.
  const compose = (args, stdio, where) =>
    start(["compose", "-p", project, ...files, ...args], stdio, where);
  const hidden = (line) =>
    to.udp === ADDRESS ? line : line.replaceAll(to.udp, "(this PC's address)");
  const ended = (child) =>
    new Promise((done) => {
      child.on("error", () => done(-1));
      child.on("close", (code) => done(code ?? -1));
    });

  if (signal?.aborted) return without("Stopped. Nothing was started.");
  // No login exists yet, so what the build says goes into a file as it is.
  const logs = join(root, "target", "s7-claims-build");
  mkdirSync(logs, { recursive: true });
  const log = openSync(join(logs, "build.log"), "w");
  say("Building the listener (some minutes the first time) …");
  const building = compose(["build", "listener"], ["ignore", log, log]);
  const halt = () => end(building);
  signal?.addEventListener("abort", halt, { once: true });
  const built = await ended(building);
  signal?.removeEventListener("abort", halt);
  closeSync(log);
  if (signal?.aborted) return without("Stopped. Nothing was started.");
  if (built === -1) return without("`docker` can't be started: is Docker Desktop installed?");
  if (built !== 0)
    return without(`It can't be built: ${join(logs, "build.log")} says why (does Docker run?).`);

  const before = to.udp === ADDRESS ? null : await firewall(signal);
  if (signal?.aborted) return without("Stopped. Nothing was started.");
  if (to.once) {
    // Made here and by nobody else, or nothing opens: another window can have had its yes too.
    try {
      writeFileSync(to.once, "The one run on the home network's address was started.\n", {
        flag: "wx",
      });
    } catch (error) {
      if (error.code !== "EEXIST") throw error;
      return without(spent(to.once));
    }
  }
  const child = compose(
    ["run", "--rm", "-T", "--service-ports", "--name", container, "listener"],
    ["pipe", "pipe", "pipe"],
    to,
  );
  child.stdin.on("error", () => {});
  // The listener keeps the time itself. This is for the day it doesn't.
  const limit = setTimeout(() => {
    say("The time is over.");
    start(["rm", "--force", container], "ignore").on("error", () => {});
  }, to.minutes * minute);
  const stop = () => {
    child.stdin.end(); // the listener ends with its input (Listen.java)
    setTimeout(
      () => start(["rm", "--force", container], "ignore").on("error", () => {}),
      8000,
    ).unref();
  };
  signal?.addEventListener("abort", stop, { once: true });

  const rawly = raw ? openSync(raw, "a") : undefined;
  const early = [];
  const said = new Set();
  let held = 0;
  let last = null;
  const lines = (from) => {
    const reader = createInterface({ input: from });
    reader.on("line", (whole) => {
      const line = hidden(whole);
      if (rawly !== undefined) writeFileSync(rawly, `${line}\n`);
      const known = heard(line);
      if (known) {
        if (known.fault || known.word === "WRITTEN") last = known;
        if (!said.has(line)) say(known.says);
        said.add(line);
      } else if (said.has("LISTENING")) held++;
      else early.push(line); // before it listens, nobody can have sent anything
    });
    return new Promise((done) => reader.on("close", done));
  };
  const read = Promise.all([lines(child.stdout), lines(child.stderr)]);
  await ended(child);
  clearTimeout(limit);
  await read;
  if (rawly !== undefined) closeSync(rawly);
  if (to.once && !said.has("LISTENING")) rmSync(to.once, { force: true }); // ours, and it never listened
  await ended(compose(["down", "--remove-orphans"], "ignore"));

  if (to.udp !== ADDRESS) {
    const after = await firewall();
    const made = before && after && changed(before, after);
    if (!made)
      say(
        "Windows' firewall couldn't be read: README.md says how to look whether it made a rule for Docker.",
      );
    else if (made.length) {
      say(
        `Windows made ${made.length === 1 ? "a new firewall rule" : `${made.length} new firewall rules`} for Docker during this run. To remove ${made.length === 1 ? "it" : "them"}, open PowerShell as administrator and paste:`,
      );
      for (const { name } of made)
        say(`  Remove-NetFirewallRule -Name '${name.replaceAll("'", "''")}'`);
    } else say("Windows made no new firewall rule for Docker.");
  }
  if (held)
    say(`${held} other lines came out of the container. They aren't shown and weren't kept.`);
  if (last?.word === "WRITTEN" && existsSync(join(folder, report))) {
    say(
      `\nThe report: ${join(folder, report)}\nRead it yourself before you pass it on. Nothing of it is shown here.`,
    );
    return 0;
  }
  if (said.has("STATUS") && !said.has("JOINING") && !said.has("REFUSED"))
    say(
      `The game saw the listener and didn't ask to join. If you did join it: is the game still ${GAME}, or has it updated itself? The listener says that it's 1.${GAME}, and another version may call it outdated.`,
    );
  if (signal?.aborted) say("Stopped. Nothing was written.");
  else if (!last) {
    say("The listener ended without a report.");
    if (!said.has("LISTENING")) for (const line of early.slice(-5)) say(`  ${line}`);
  }
  return 1;
}

/** Ends a program of ours and all it started: `docker compose build` is several, and Windows ends only the one. */
function end(child) {
  if (process.platform === "win32")
    spawnSync("taskkill", ["/pid", String(child.pid), "/t", "/f"], {
      stdio: "ignore",
      windowsHide: true,
    });
  else child.kill();
}

/** Only somebody at a terminal can answer. */
function ask(question) {
  if (!process.stdin.isTTY)
    throw new Refused("Nothing was started: this has to be answered at a terminal.");
  const reader = createInterface({ input: process.stdin, output: process.stdout });
  return new Promise((done) => {
    reader.on("close", () => done(""));
    reader.question(question, (answer) => {
      done(answer);
      reader.close();
    });
  });
}

/**
 * One run, as the command line asks for it.
 * @param folder the rig's (rig/real.mjs). From the command line there's never one, and nothing else can be set
 */
export async function main(args, env, folder) {
  const stopped = new AbortController();
  process.on("SIGINT", () => stopped.abort());
  process.on("SIGTERM", () => stopped.abort());
  try {
    const run = read(args, env);
    console.log(
      run.rig
        ? "A run of the rig, with a made-up login."
        : "This takes ONE login of Minecraft's on this PC, writes down which claims it has, and ends. Ctrl-C stops it.",
    );
    const { signal } = stopped;
    const pc = { adapters: networkInterfaces, outward, physical: () => physical({ signal }) };
    const to = await choose(run, { root: ROOT, pc, ask, say: console.log });
    process.exitCode = await visit({
      ...run,
      to,
      firewall: (until) => rules({ signal: until }),
      docker: ["docker"],
      root: ROOT,
      say: console.log,
      signal,
      folder,
    });
  } catch (error) {
    if (!(error instanceof Refused)) throw error;
    console.error(error.message);
    process.exitCode = 2;
  }
}

if (import.meta.main) await main(process.argv.slice(2), process.env);
