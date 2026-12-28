// Spike S7 (Plan.md P18.45): takes one Bedrock login on this PC and writes down which claims it has, without
// their values. README.md says what the user does with it.
//   node spikes/s7-login/claims/run.mjs          the real game's login, into target/s7-claims/
//   node spikes/s7-login/claims/run.mjs --rig    a made-up one, into target/s7-claims-rig/ (rig/run.mjs)
import { spawn } from "node:child_process";
import { closeSync, existsSync, mkdirSync, openSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { createInterface } from "node:readline";

const HERE = import.meta.dirname;
const ROOT = resolve(HERE, "../../..");
export const ADDRESS = "127.0.0.1";
export const PORT = 19132;

/** The listener's words (Listen.java), and what they mean. It has no others, and no other line is shown. */
const WORDS = {
  LISTENING: `Ready. In Minecraft, add a server with the address ${ADDRESS} and the port ${PORT}, and join it.`,
  STATUS: "The game looked whether the server is there.",
  JOINING: "The game asks to join.",
  CONNECTED: "The connection is up.",
  LOGIN: "The login arrived.",
  WRITTEN: "It was read. The game can be closed.",
  SECOND: "Another login came and wasn't read: one is all this takes.",
};

/** The kinds of fault (Fault.java). */
const FAULTS = {
  START: "the listener couldn't start",
  NOBODY: "nobody joined within half an hour",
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

export class Refused extends Error {}

export function read(args, env) {
  const rig = args.length === 1 && args[0] === "--rig";
  if (args.length && !rig) throw new Refused("It takes no arguments but --rig, which is for the made-up login.");
  // The rig may put a compose file of its own over the listener's. A real run is only ever the plain one.
  if (!rig && Object.keys(env).some((name) => name.startsWith("S7_CLAIMS_")))
    throw new Refused("There are settings of the rig in the environment (S7_CLAIMS_…), and this is a real run.");
  return { rig, over: rig ? env.S7_CLAIMS_OVER : undefined, raw: rig ? env.S7_CLAIMS_RAW : undefined };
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
  return Object.hasOwn(FAULTS, fault) ? { fault, says: `Nothing was written: ${FAULTS[fault]}.` } : null;
}

export function stamp(now) {
  const two = (number) => String(number).padStart(2, "0");
  return `${now.getFullYear()}${two(now.getMonth() + 1)}${two(now.getDate())}-${two(now.getHours())}${two(now.getMinutes())}${two(now.getSeconds())}`;
}

/**
 * One listener from its start to its end.
 * @param docker what `docker` is, as a program and its first arguments
 * @param say    where the sentences go
 * @returns the exit code: 0 only with a report
 */
export async function visit({ docker, root, rig, over, raw, say, signal, now = new Date() }) {
  const folder = place(root, rig);
  prepare(folder, rig);
  const project = `afkfleet-s7-claims${rig ? "-rig" : ""}`;
  const container = `${project}-listener`;
  const report = `login-${stamp(now)}.${rig && process.env.S7_CLAIMS_MAIN === "Baseline" ? "json" : "md"}`;
  const files = ["-f", join(HERE, "compose.yaml"), ...(over ? ["-f", over] : [])];
  const [program, ...first] = docker;
  const start = (args, stdio) =>
    spawn(program, [...first, ...args], {
      stdio,
      windowsHide: true,
      env: { ...process.env, S7_KIND: rig ? "rig" : "real", S7_REPORT: report, S7_OUT: folder },
    });
  const compose = (args, stdio) => start(["compose", "-p", project, ...files, ...args], stdio);
  const ended = (child) =>
    new Promise((done) => {
      child.on("error", () => done(-1));
      child.on("close", (code) => done(code ?? -1));
    });

  // No login exists yet, so what the build says goes into a file as it is.
  const logs = join(root, "target", "s7-claims-build");
  mkdirSync(logs, { recursive: true });
  const log = openSync(join(logs, "build.log"), "w");
  say("Building the listener (some minutes the first time) …");
  const built = await ended(compose(["build", "listener"], ["ignore", log, log]));
  closeSync(log);
  if (built === -1) return say("`docker` can't be started: is Docker Desktop installed?"), 1;
  if (built !== 0) return say(`It can't be built: ${join(logs, "build.log")} says why (does Docker run?).`), 1;

  const child = compose(["run", "--rm", "-T", "--service-ports", "--name", container, "listener"], ["pipe", "pipe", "pipe"]);
  child.stdin.on("error", () => {});
  const stop = () => {
    child.stdin.end(); // the listener ends with its input (Listen.java)
    setTimeout(() => start(["rm", "--force", container], "ignore").on("error", () => {}), 8000).unref();
  };
  signal?.addEventListener("abort", stop, { once: true });

  const rawly = raw ? openSync(raw, "a") : undefined;
  const early = [];
  const said = new Set();
  let held = 0;
  let last = null;
  const lines = (from) => {
    const reader = createInterface({ input: from });
    reader.on("line", (line) => {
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
  await read;
  if (rawly !== undefined) closeSync(rawly);
  await ended(compose(["down", "--remove-orphans"], "ignore"));

  if (held) say(`${held} other lines came out of the container. They aren't shown and weren't kept.`);
  if (last?.word === "WRITTEN" && existsSync(join(folder, report))) {
    say(`\nThe report: ${join(folder, report)}\nRead it yourself before you pass it on. Nothing of it is shown here.`);
    return 0;
  }
  if (signal?.aborted) say("Stopped. Nothing was written.");
  else if (!last) {
    say("The listener ended without a report.");
    if (!said.has("LISTENING")) for (const line of early.slice(-5)) say(`  ${line}`);
  }
  return 1;
}

if (import.meta.main) {
  const stopped = new AbortController();
  process.on("SIGINT", () => stopped.abort());
  process.on("SIGTERM", () => stopped.abort());
  try {
    const run = read(process.argv.slice(2), process.env);
    console.log(run.rig ? "A run of the rig, with a made-up login." : "This takes ONE login of Minecraft's on this PC, writes down which claims it has, and ends. Ctrl-C stops it.");
    process.exitCode = await visit({ ...run, docker: ["docker"], root: ROOT, say: console.log, signal: stopped.signal });
  } catch (error) {
    if (!(error instanceof Refused)) throw error;
    console.error(error.message);
    process.exitCode = 2;
  }
}
