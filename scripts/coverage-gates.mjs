// Checks the coverage gates from Plan.md §8 against a `cargo llvm-cov --json` export.
//
//   node scripts/coverage-gates.mjs [--report desktop] <coverage.json>
//
// Every gate belongs to one report: `workspace` (the default, `just cov` on Linux) or
// `desktop` (`just cov-desktop` on Windows, the desktop crate alone; ADR-0017). Only the
// named report's gates run. Every gate is measured in lines, summed over all files its
// pattern or its prefixes match. A gate whose files don't exist yet is skipped, unless
// it's `required`; a gate with prefixes fails when any one of them matches no file, or
// when any file it matches has executable lines but not one covered: most likely a test
// binary that wasn't instrumented, as cargo-llvm-cov's rustc wrapper left the desktop
// lib's on Windows (ADR-0017).
// Exits with 1 if any gate fails, 2 on wrong arguments. Tests:
// scripts/coverage-gates.test.mjs.
import { readFileSync } from "node:fs";
import path from "node:path";
import process from "node:process";
import { fileURLToPath, pathToFileURL } from "node:url";

/**
 * The gates from Plan.md §8, over repository-relative paths with `/`.
 *
 * - A `pattern` gate sums every file its regex matches.
 * - A `prefixes` gate lists its modules (ADR-0016): an entry ending in `/` is a folder,
 *   any other entry exactly one file. A listed entry that matches no file in the report
 *   fails the gate, so a typo or a rename can't drop a module to the workspace gate. Each
 *   Phase 7 group adds the modules it creates; a file without executable lines (a plain
 *   `mod` list) never appears in the report, so it isn't listed. ADR-0016 confirms these
 *   paths for the auth and vault gates, required from Phase 7's group A on, and ADR-0017
 *   the fleet-client gate's, required from Phase 8's group A on.
 */
export const GATES = [
  { name: "workspace", min: 80, pattern: /^/, required: true },
  { name: "fleet-core", min: 90, pattern: /^crates\/fleet-core\// },
  { name: "fleet-runtime", min: 85, pattern: /^crates\/fleet-runtime\// },
  // The script engine: a sandbox is new code that a program of someone's own reaches
  // (ADR-0036, D2). Required, so a report without the crate fails.
  { name: "fleet-script", min: 90, pattern: /^crates\/fleet-script\//, required: true },
  // Reads a file from outside the app, and its checks and bounds are the point of it
  // (ADR-0077). Required, like the script engine's.
  { name: "fleet-textures", min: 90, pattern: /^crates\/fleet-textures\//, required: true },
  {
    name: "auth",
    min: 90,
    required: true,
    prefixes: [
      "crates/fleet-core/src/auth/",
      "crates/fleet-server/src/app/auth.rs",
      "crates/fleet-server/src/app/users.rs",
      "crates/fleet-server/src/infra/crypto/passwords.rs",
      "crates/fleet-server/src/http/extractors/",
      "crates/fleet-server/src/infra/crypto/tokens.rs",
      "crates/fleet-server/src/ports/tokens.rs",
      "crates/fleet-server/src/http/routes.rs",
      "crates/fleet-server/src/http/rate_limit/",
      "crates/fleet-server/src/app/lockout.rs",
      "crates/fleet-server/src/infra/crypto/attempt_keys.rs",
      "crates/fleet-server/src/ports/login_attempts.rs",
      "crates/fleet-server/src/app/challenges.rs",
      // The live events socket's tickets and transport (P11.5; ADR-0020, U14),
      // and its handlers.
      "crates/fleet-server/src/app/event_tickets.rs",
      "crates/fleet-server/src/http/ws.rs",
      "crates/fleet-server/src/http/handlers/events.rs",
      // A bot's live view: its places and tickets, its socket and its handlers
      // (P18.9; ADR-0081).
      "crates/fleet-server/src/app/live_view/",
      "crates/fleet-server/src/http/view_socket.rs",
      "crates/fleet-server/src/http/handlers/live_view.rs",
      // The bus and the rights every socket judges its events on (P11.5;
      // ADR-0020, U16).
      "crates/fleet-server/src/app/events.rs",
      "crates/fleet-server/src/app/mfa.rs",
      "crates/fleet-server/src/app/login.rs",
      "crates/fleet-server/src/app/invites.rs",
      "crates/fleet-server/src/infra/crypto/totp.rs",
      "crates/fleet-server/src/infra/crypto/recovery_codes.rs",
      "crates/fleet-server/src/ports/totp.rs",
      "crates/fleet-server/src/ports/recovery_codes.rs",
      "crates/fleet-api-types/src/secret.rs",
    ],
  },
  {
    name: "vault",
    min: 90,
    required: true,
    prefixes: [
      "crates/fleet-server/src/infra/crypto/vault.rs",
      "crates/fleet-server/src/ports/vault.rs",
      "crates/fleet-startup/src/secret_file.rs",
      // vault status and rotate-key (P9.2, ADR-0018): the service, and the
      // database layer's swap, count and envelope listing in their own files.
      "crates/fleet-server/src/app/vault.rs",
      "crates/fleet-server/src/ports/envelopes.rs",
      "crates/fleet-server/src/infra/sqlite/envelopes.rs",
    ],
  },
  {
    // Microsoft accounts (P9.3, ADR-0018): the port and its adapter, which
    // handle the refresh tokens and every answer Microsoft sends, the
    // session-token service (P9.5), which refreshes and stores them, and the
    // link flows (P9.4), which poll the device code and store the first
    // token. Later Phase 9 groups add their account services. The port of a
    // Bedrock account's sign-in (P18.54) handles its keys and its tokens and
    // checks the one a bot logs in with; its adapter lies in infra/msauth/.
    name: "msauth",
    min: 90,
    required: true,
    prefixes: [
      "crates/fleet-server/src/ports/msauth.rs",
      "crates/fleet-server/src/ports/bedrock_auth.rs",
      "crates/fleet-server/src/ports/bedrock_auth/",
      "crates/fleet-server/src/infra/msauth/",
      "crates/fleet-server/src/app/session_tokens/",
      "crates/fleet-server/src/app/link_flows/",
    ],
  },
  {
    // The control plane (Phase 10, the user's choice U9, ADR-0019): the PKI
    // and the enrollment, which hand out the agents' identities, the agents'
    // services, which admit their certificates and disable them, and the
    // gRPC port with its gates, sessions and registry. Later groups' code in
    // these paths joins the gate.
    name: "control-plane",
    min: 90,
    required: true,
    prefixes: [
      "crates/fleet-server/src/infra/pki/",
      "crates/fleet-server/src/app/enrollment.rs",
      "crates/fleet-server/src/app/agents/",
      "crates/fleet-server/src/grpc/",
    ],
  },
  {
    // The agent's control plane (Phase 10, group G, the user's choice U20, ADR-0019):
    // its identity, the enrollment that makes it, and the managed mode's credentials,
    // outbox, conductor and link, apart from the server's gate, so well-covered server
    // code can't hide the agent's gaps. Set after a measurement (93.8 %), never reached by
    // excluding code.
    name: "agent-control-plane",
    min: 90,
    required: true,
    prefixes: [
      "crates/fleet-agent/src/managed/",
      "crates/fleet-agent/src/enroll/",
      // What judges the addresses a Bedrock server names (ADR-0067, C1).
      "crates/fleet-agent/src/gate/",
      // It reads the bytes that hold a Bedrock login, for the gate (ADR-0073).
      "crates/fleet-agent/src/http_head.rs",
    ],
  },
  {
    // The desktop app's client: the refresh, the session's end and the
    // certificate checks are security code (ADR-0017).
    name: "fleet-client",
    min: 90,
    required: true,
    prefixes: ["crates/fleet-client/src/"],
  },
  {
    // The desktop app's Rust side, measured on Windows only, since Linux never builds it:
    // the switch rules, the keychain, the profile file, the error mapping and the window's
    // reveal and colours. lib.rs's `run` and main.rs start the real event loop, which no test
    // reaches: `run`'s lines count against the gate's total, and main.rs stays out of it
    // (ADR-0017; ADR-0020, U89).
    name: "desktop",
    report: "desktop",
    min: 90,
    required: true,
    prefixes: [
      "apps/desktop/src-tauri/src/commands/",
      "apps/desktop/src-tauri/src/endpoints.rs",
      "apps/desktop/src-tauri/src/error.rs",
      "apps/desktop/src-tauri/src/focus.rs",
      "apps/desktop/src-tauri/src/keychain.rs",
      "apps/desktop/src-tauri/src/lib.rs",
      "apps/desktop/src-tauri/src/navigation.rs",
      "apps/desktop/src-tauri/src/profile.rs",
      "apps/desktop/src-tauri/src/startup.rs",
      "apps/desktop/src-tauri/src/state.rs",
      "apps/desktop/src-tauri/src/window_theme.rs",
    ],
  },
];

/** The reports a gate can belong to. */
const REPORTS = ["workspace", "desktop"];

const USAGE = "usage: node scripts/coverage-gates.mjs [--report desktop] <coverage.json>";

/** The gates of `report`: a gate without one belongs to `workspace`. */
export function gatesFor(report, gates = GATES) {
  return gates.filter((gate) => (gate.report ?? "workspace") === report);
}

/**
 * Reads the command line: `[--report <name>] <coverage.json>`. Throws the usage on
 * anything else.
 */
export function parseArgs(args) {
  let report = "workspace";
  let rest = args;
  if (rest[0] === "--report") {
    report = rest[1];
    rest = rest.slice(2);
  }
  if (!REPORTS.includes(report) || rest.length !== 1) {
    throw new Error(USAGE);
  }
  return { report, reportPath: rest[0] };
}

/** Whether `path` falls under the prefix `entry`: below it if it's a folder, equal otherwise. */
function underPrefix(path, entry) {
  return entry.endsWith("/") ? path.startsWith(entry) : path === entry;
}

/**
 * Evaluates `gates` against an llvm-cov JSON export.
 * Returns one `{ name, min, status: "pass" | "fail" | "skip", percent, covered, count }` per
 * gate, plus, for a gate with prefixes, `missing` (the prefixes that matched no file) and
 * `uncovered` (the matched files with executable lines but none covered).
 * Throws if `report` isn't an llvm-cov JSON export.
 */
export function evaluateGates(report, repoRoot, gates) {
  const files = report?.data?.[0]?.files;
  if (!Array.isArray(files)) {
    throw new Error("not an llvm-cov JSON export: `data[0].files` is missing");
  }

  const lines = files.flatMap((file) => {
    const relative = relativeToRoot(file.filename, repoRoot);
    return relative === null
      ? []
      : [{ path: relative, covered: file.summary.lines.covered, count: file.summary.lines.count }];
  });

  return gates.map(({ name, min, pattern, prefixes, required = false }) => {
    const matches = (path) =>
      prefixes === undefined
        ? pattern.test(path)
        : prefixes.some((entry) => underPrefix(path, entry));
    const missing =
      prefixes === undefined
        ? undefined
        : prefixes.filter((entry) => !lines.some((line) => underPrefix(line.path, entry)));
    const matched = lines.filter((line) => matches(line.path));
    const uncovered =
      prefixes === undefined
        ? undefined
        : matched.filter((line) => line.count > 0 && line.covered === 0).map((line) => line.path);
    const extra = missing === undefined ? {} : { missing, uncovered };
    if (matched.length === 0) {
      const status = required ? "fail" : "skip";
      return { name, min, status, percent: null, covered: 0, count: 0, ...extra };
    }
    const covered = matched.reduce((sum, line) => sum + line.covered, 0);
    const count = matched.reduce((sum, line) => sum + line.count, 0);
    const percent = count === 0 ? 100 : (covered * 100) / count;
    const complete = missing === undefined || missing.length === 0;
    const instrumented = uncovered === undefined || uncovered.length === 0;
    const status = complete && instrumented && percent >= min ? "pass" : "fail";
    return { name, min, status, percent, covered, count, ...extra };
  });
}

/** Returns `filename` relative to `repoRoot` with `/` separators, or null if it's outside. */
function relativeToRoot(filename, repoRoot) {
  // A Windows path may come in its verbatim form, `\\?\C:\…`.
  const file = filename.replace(/^\\\\\?\\/, "").replaceAll("\\", "/");
  const root = `${repoRoot.replaceAll("\\", "/").replace(/\/+$/, "")}/`;
  // Windows paths are case-insensitive, and drive letters come in either case.
  const inside = /^[A-Za-z]:\//.test(root)
    ? file.toLowerCase().startsWith(root.toLowerCase())
    : file.startsWith(root);
  return inside ? file.slice(root.length) : null;
}

export function describeResult(result) {
  const label = `${result.status.toUpperCase().padEnd(4)}  ${result.name.padEnd(14)}`;
  const missing =
    result.missing === undefined || result.missing.length === 0
      ? ""
      : `; no file under ${result.missing.join(", ")}`;
  const uncovered =
    result.uncovered === undefined || result.uncovered.length === 0
      ? ""
      : `; no covered line in ${result.uncovered.join(", ")} (uninstrumented test binary?)`;
  if (result.percent === null) {
    return `${label}no files yet (min ${result.min} %)${missing}`;
  }
  return `${label}${result.percent.toFixed(2).padStart(6)} %  (min ${result.min} %, ${result.covered}/${result.count} lines)${missing}${uncovered}`;
}

function main(args) {
  let parsed;
  try {
    parsed = parseArgs(args);
  } catch (error) {
    console.error(error.message);
    return 2;
  }
  const report = JSON.parse(readFileSync(parsed.reportPath, "utf8"));
  const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
  const results = evaluateGates(report, repoRoot, gatesFor(parsed.report));
  for (const result of results) {
    console.log(describeResult(result));
  }
  const failed = results.filter((result) => result.status === "fail");
  if (failed.length > 0) {
    console.error(`coverage gates failed: ${failed.map((result) => result.name).join(", ")}`);
    return 1;
  }
  return 0;
}

if (process.argv[1] !== undefined && import.meta.url === pathToFileURL(process.argv[1]).href) {
  process.exitCode = main(process.argv.slice(2));
}
