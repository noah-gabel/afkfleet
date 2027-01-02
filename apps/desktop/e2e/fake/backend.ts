// The e2e suite's fake backend (Plan.md P8.9, ADR-0017): the desktop app's Rust side and the
// server in one, answering the commands of src-tauri/tests/ipc-contract.json with the
// generated types, the Rust side's fixed `CommandError` messages and the server's error
// codes. It keeps the state one test needs, fresh per test: users with their passwords and
// authenticators, invites, the one session the app holds, the pending login or setup step,
// the session's step-up (only a new password and a new authenticator need one, ADR-0028), the
// Microsoft accounts with their grants and the one link flow, and
// each account's bot, as the server makes one with every account, and the modes: the two
// built-in ones and another user's shared `warp`, which sends a command off the allowlist.
// The bot writes follow the server's simplest answers (ADR-0019, S50; ADR-0020, S73), and so
// does the chat: each bot's lines, a line sent only to an online bot, a command off the
// allowlist only through `/command` (S4, S8), answered `sent` or, by
// `chatOutcome`, `pending` (S5); `addChat` keeps a spec's pushed line in REST too.
// The servers' settings are an Admin's or the Owner's to write, as the
// server keeps them (ADR-0020, S74, S77, S78): a server keyed lowercase with its port always
// written (25565 when none is given), its texts sorted and counted once, answered as their
// lines; a stale version is 409 `server_settings_changed`, a server that has settings 422
// at `server`, the hundred and first 409 `conflict`, and an ID it doesn't hold 404. Its
// chat formats are read by a small matcher of its own (`senderOf`): the preview answers
// with it, and a bot's chat reads each system line with its server's formats then, so a
// deleted format shows the line as the server's again.
// A flow reads `waiting` once, then `linked`, its account pending unless the Owner linked
// it, or whatever end a spec gave it (`endLinkWith`).
//
// Its host allows no Bedrock accounts until a spec says which servers they may join
// (`allowBedrock`; ADR-0074): till then, and for a Member always, a Bedrock link is a 404 and
// `/me` says nothing of it. A Bedrock account is the Owner's or an Admin's to link, is shared
// with nobody, and its bot joins only those servers.
//
// A live events watch (`watch_events`) is held open until a newer one starts (`Ok`) or the
// session ends (`no_session`), as the Rust side holds it; a spec pushes updates into the page
// through the e2e build's hook, after changing the fake (`setBot`) so REST answers the same. A bot's
// live facts (`watch_facts`, ADR-0063) are what `setBot` gave it, nothing known at first;
// `tellFacts` changes them and answers the `bot_facts` event to push.
//
// An authenticator here has one valid code at a time (`code(username)`), which a successful
// use replaces, like a TOTP code that can't be used twice. A pending setup expects
// `setupCode()`. Everything is a placeholder (CLAUDE.md).
import { readFileSync } from "node:fs";

import type { AccountKind } from "@afkfleet/ui/generated/AccountKind";
import type { AccountPage } from "@afkfleet/ui/generated/AccountPage";
import type { AccountResponse } from "@afkfleet/ui/generated/AccountResponse";
import type { AccountStatus } from "@afkfleet/ui/generated/AccountStatus";
import type { AgentPage } from "@afkfleet/ui/generated/AgentPage";
import type { AgentResponse } from "@afkfleet/ui/generated/AgentResponse";
import type { ApiErrorDetails } from "@afkfleet/ui/generated/ApiErrorDetails";
import type { AuditEntryResponse } from "@afkfleet/ui/generated/AuditEntryResponse";
import type { AuditPage } from "@afkfleet/ui/generated/AuditPage";
import type { BotAgent } from "@afkfleet/ui/generated/BotAgent";
import type { BotCommandResponse } from "@afkfleet/ui/generated/BotCommandResponse";
import type { BotFacts } from "@afkfleet/ui/generated/BotFacts";
import type { BotPage } from "@afkfleet/ui/generated/BotPage";
import type { BotResponse } from "@afkfleet/ui/generated/BotResponse";
import type { BotStatus } from "@afkfleet/ui/generated/BotStatus";
import type { ChatLine } from "@afkfleet/ui/generated/ChatLine";
import type { ChatPage } from "@afkfleet/ui/generated/ChatPage";
import type { ChatSendOutcome } from "@afkfleet/ui/generated/ChatSendOutcome";
import type { ChatSendResponse } from "@afkfleet/ui/generated/ChatSendResponse";
import type { CommandError } from "@afkfleet/ui/generated/CommandError";
import type { CommandErrorCode } from "@afkfleet/ui/generated/CommandErrorCode";
import type { CreatedInviteResponse } from "@afkfleet/ui/generated/CreatedInviteResponse";
import type { CreatedOfflineAccountResponse } from "@afkfleet/ui/generated/CreatedOfflineAccountResponse";
import type { Edition } from "@afkfleet/ui/generated/Edition";
import type { ErrorCode } from "@afkfleet/ui/generated/ErrorCode";
import type { GrantLevel } from "@afkfleet/ui/generated/GrantLevel";
import type { GrantPage } from "@afkfleet/ui/generated/GrantPage";
import type { GrantResponse } from "@afkfleet/ui/generated/GrantResponse";
import type { HeldGrantPage } from "@afkfleet/ui/generated/HeldGrantPage";
import type { HeldGrantResponse } from "@afkfleet/ui/generated/HeldGrantResponse";
import type { InvitePage } from "@afkfleet/ui/generated/InvitePage";
import type { InviteResponse } from "@afkfleet/ui/generated/InviteResponse";
import type { LinkFlowResponse } from "@afkfleet/ui/generated/LinkFlowResponse";
import type { LinkStartedResponse } from "@afkfleet/ui/generated/LinkStartedResponse";
import type { LiveUpdateMessage } from "@afkfleet/ui/generated/LiveUpdateMessage";
import type { LiveViewAct } from "@afkfleet/ui/generated/LiveViewAct";
import type { LiveViewNews } from "@afkfleet/ui/generated/LiveViewNews";
import type { LoginStepResponse } from "@afkfleet/ui/generated/LoginStepResponse";
import type { LogoutResponse } from "@afkfleet/ui/generated/LogoutResponse";
import type { MeResponse } from "@afkfleet/ui/generated/MeResponse";
import type { MfaConfirmResponse } from "@afkfleet/ui/generated/MfaConfirmResponse";
import type { MfaEnrollResponse } from "@afkfleet/ui/generated/MfaEnrollResponse";
import type { ModeActionKind } from "@afkfleet/ui/generated/ModeActionKind";
import type { ModeActionRequest } from "@afkfleet/ui/generated/ModeActionRequest";
import type { ModePage } from "@afkfleet/ui/generated/ModePage";
import type { ModeResponse } from "@afkfleet/ui/generated/ModeResponse";
import type { ModeScript } from "@afkfleet/ui/generated/ModeScript";
import type { ModeScriptRequest } from "@afkfleet/ui/generated/ModeScriptRequest";
import type { ModeStepRequest } from "@afkfleet/ui/generated/ModeStepRequest";
import type { ModeVisibility } from "@afkfleet/ui/generated/ModeVisibility";
import type { PreviewChatFormatsResponse } from "@afkfleet/ui/generated/PreviewChatFormatsResponse";
import type { RefusalReason } from "@afkfleet/ui/generated/RefusalReason";
import type { RegisterResponse } from "@afkfleet/ui/generated/RegisterResponse";
import type { ScriptCheck } from "@afkfleet/ui/generated/ScriptCheck";
import type { ScriptConversion } from "@afkfleet/ui/generated/ScriptConversion";
import type { ScriptNeed } from "@afkfleet/ui/generated/ScriptNeed";
import type { ServerProfileState } from "@afkfleet/ui/generated/ServerProfileState";
import type { ServerSettingsPage } from "@afkfleet/ui/generated/ServerSettingsPage";
import type { ServerSettingsResponse } from "@afkfleet/ui/generated/ServerSettingsResponse";
import type { SessionPage } from "@afkfleet/ui/generated/SessionPage";
import type { SetupStepResponse } from "@afkfleet/ui/generated/SetupStepResponse";
import type { TexturesStatus } from "@afkfleet/ui/generated/TexturesStatus";
import type { UpdateCheck } from "@afkfleet/ui/generated/UpdateCheck";
import type { UserPage } from "@afkfleet/ui/generated/UserPage";
import type { UserResponse } from "@afkfleet/ui/generated/UserResponse";
import type { UserRole } from "@afkfleet/ui/generated/UserRole";
import type { WatchBotRequest } from "@afkfleet/ui/generated/WatchBotRequest";
import type { WatchedBot } from "@afkfleet/ui/generated/WatchedBot";
import type { WatchRequest } from "@afkfleet/ui/generated/WatchRequest";
import type { WatchResponse } from "@afkfleet/ui/generated/WatchResponse";

import { after, asked, type LiveFacts } from "./facts";
import { AUCTION_HOUSE } from "./screen";

/** The Owner's username and every user's password. */
export const OWNER = "afkowner";
export const PASSWORD = "placeholder password";
/** A user who registered and never set up 2FA. */
export const NEW_USER = "afkbot1";
/** A Member with 2FA. */
export const MEMBER = "afkmember";
/** An Admin a spec adds with `addAdmin`. */
export const ADMIN = "afkadmin";
/** Every link flow's user code. */
export const LINK_CODE = "B7X4-KDLQ";
/** The server's 422 for a name that can't be given a grant (U4 in ADR-0018). */
const UNGRANTABLE =
  "can't be given a grant: unknown, disabled, or already has access; check the name";
/** The name of a Bedrock account linked here: a made-up gamertag, with a space and a `#`. */
export const BEDROCK_NAME = "Afk Bot#1234";
/** The server's 422 for a server a Bedrock bot may not join (ADR-0074). */
const UNLISTED_SERVER = "This host allows Bedrock bots only on the servers in its configuration.";
/** The levels of a grant, the lowest first. */
const LEVELS: readonly GrantLevel[] = ["view", "control", "manage"];
/** A Member invite's code that registration accepts. */
export const INVITE_CODE = "afk_iv_placeholderplaceholderplaceholder01";
/** The server the app is set up for. */
export const SERVER = "https://example.com/";

/** Every command the fake answers: ipc-contract.json's, checked by unit/fake.spec.ts. */
export const COMMANDS = [
  "server_profile",
  "set_server_profile",
  "check_server",
  "login",
  "login_mfa",
  "logout",
  "register",
  "step_up",
  "mfa_enroll",
  "mfa_confirm",
  "mfa_reset",
  "me",
  "change_password",
  "sessions",
  "revoke_session",
  "users",
  "patch_user",
  "invites",
  "create_invite",
  "revoke_invite",
  "start_link",
  "start_bedrock_link",
  "link_status",
  "create_offline_account",
  "accounts",
  "accounts_awaiting_approval",
  "account",
  "delete_account",
  "approve_account",
  "refuse_account",
  "relink_account",
  "account_grants",
  "grant_candidates",
  "create_grant",
  "change_grant",
  "revoke_grant",
  "open_verification_link",
  "watch_events",
  "watch_facts",
  "live_view",
  "bots",
  "bot",
  "modes",
  "create_mode",
  "create_mode_with_commands",
  "update_mode",
  "update_mode_with_commands",
  "delete_mode",
  "patch_bot",
  "set_bot_mode",
  "set_bot_running",
  "send_bot_lifecycle",
  "bot_chat",
  "bot_screen",
  "send_chat",
  "send_command",
  "server_settings",
  "create_server_settings",
  "update_server_settings",
  "delete_server_settings",
  "preview_chat_formats",
  "audit",
  "agents",
  "disable_agent",
  "release_agent",
  "user_grants",
  "shared_accounts",
  "leave_account",
  "set_window_theme",
  "check_update",
  "install_update",
  "app_version",
  "check_script",
  "convert_to_script",
  "textures",
  "change_textures",
  "texture_pack",
] as const;

/** One command. */
export type Command = (typeof COMMANDS)[number];

/** The commands on a bot that are one of several acts, with each one's words. */
const ACTS = {
  set_bot_running: ["start", "stop"],
  send_bot_lifecycle: ["restart", "reset", "resume"],
} as const;
type Acts = typeof ACTS;

/**
 * How a spec names a call: its command, and for one of several acts the act too, as in
 * `set_bot_running start`. So a stop is never counted, held or refused as a start.
 */
export type CallName =
  | Exclude<Command, keyof Acts>
  | { [C in keyof Acts]: `${C} ${Acts[C][number]}` }[keyof Acts];

/** The name of the call of `command` with `args`. */
export function callName(command: string, args: Record<string, unknown>): string {
  return Object.hasOwn(ACTS, command) ? `${command} ${String(args.act)}` : command;
}

/** Whether `command` is about the textures on this PC (ADR-0079). */
function isAboutTextures(command: string): boolean {
  return command.includes("texture");
}

/**
 * What makes a text need level 2 or 3, as the fake guesses it from names alone (Plan.md P16.15,
 * P17.25): the real check is the compiler's, at the lowest level that runs the text.
 */
function needsOf(source: string): ScriptNeed[] {
  const found: [ScriptNeed, RegExp][] = [
    ["menus", /\b(?:menu|inventory)\./],
    ["signs", /\bsign\./],
    ["clock", /\bclock\./],
    ["bot_name", /\bbot\.name\b/],
    ["shift_click_all", /\bshift_click_all\b/],
  ];
  return found.filter(([, pattern]) => pattern.test(source)).map(([need]) => need);
}

/** The level a text with `needs` runs at, `signs` declared beside it: 3 for a batch of shift-clicks. */
function levelOf(needs: readonly ScriptNeed[], signs: number): number {
  if (needs.includes("shift_click_all")) {
    return 3;
  }
  return signs > 0 || needs.length > 0 ? 2 : 1;
}

/**
 * The fake's stand-in for the app's compiler (ADR-0045): the first `kees`, a misspelled `keys`, is
 * an undefined name at its place, in the compiler's words; any other text is clean, at the level
 * `needsOf` guesses. The real check is the desktop crate's, against fleet-script; this only lets
 * a flow show a mark.
 */
function checkedScript(source: string): ScriptCheck {
  const lines = source.split("\n");
  for (const [index, line] of lines.entries()) {
    const at = line.indexOf("kees");
    if (at !== -1) {
      return {
        problem: {
          path: "script.source",
          message: "`kees` isn't defined",
          line: index + 1,
          column: at + 1,
        },
        level: 0,
        needs: [],
      };
    }
  }
  const needs = needsOf(source);
  return { level: levelOf(needs, 0), needs };
}

/** The conversion story's steps and the real converter's answer for them (converted.json). */
const CONVERTED: {
  readonly request: { readonly steps: unknown };
  readonly answer: ScriptConversion;
} = JSON.parse(readFileSync(new URL("./converted.json", import.meta.url), "utf8"));

/** Whether two values read from JSON are the same, whatever the order of an object's keys. */
function sameJson(left: unknown, right: unknown): boolean {
  if (Array.isArray(left) || Array.isArray(right)) {
    return (
      Array.isArray(left) &&
      Array.isArray(right) &&
      left.length === right.length &&
      left.every((item, index) => sameJson(item, right[index]))
    );
  }
  if (typeof left === "object" && left !== null && typeof right === "object" && right !== null) {
    const keys = Object.keys(left);
    return (
      keys.length === Object.keys(right).length &&
      keys.every((key) =>
        sameJson((left as Record<string, unknown>)[key], (right as Record<string, unknown>)[key]),
      )
    );
  }
  return left === right;
}

/**
 * The app's conversion to a script, stood in for (ADR-0046): the story's steps get the real
 * converter's answer, which the desktop crate's test holds equal; any other steps a problem.
 */
function convertedSteps(steps: unknown): ScriptConversion {
  if (sameJson(steps, CONVERTED.request.steps)) {
    return CONVERTED.answer;
  }
  return {
    notes: [],
    problem: { path: "steps", message: "the e2e fake converts only its story's steps" },
  };
}

/** What a command does: its value, or a refusal. */
export type Outcome =
  | { readonly ok: true; readonly value?: unknown }
  | { readonly ok: false; readonly error: CommandError };

/** The Rust side's fixed messages (fleet-api-types' `app`). */
const MESSAGES: Partial<Record<CommandErrorCode, string>> = {
  api: "The server refused the request.",
  no_session: "You're not logged in.",
  no_pending_step: "No login or 2FA step is pending. Start again.",
  already_logged_in: "You're already logged in. Log out first.",
  no_verification_link: "There's no Microsoft page to open.",
  update_unreachable: "GitHub can't be reached to get the update.",
  update_manifest: "The update information from GitHub couldn't be read.",
  update_invalid: "The download couldn't be verified.",
  update_install: "The installer couldn't be started.",
  no_update: "There's no update to install. Check again.",
  update_busy: "An update check or install is already running.",
};

/** The server's messages (fleet-api-types' `ErrorCode::message`). */
const API_MESSAGES: Partial<Record<ErrorCode, string>> = {
  agent_not_disabled: "Only a disabled agent's bots can be released. Disable the agent first.",
  invalid_credentials: "The username, password or code is wrong.",
  forbidden: "You don't have permission to do this.",
  step_up_required: "Enter your password again to do this.",
  not_found: "The resource doesn't exist.",
  conflict: "The request conflicts with the current state.",
  validation_failed: "Some fields are invalid.",
  bot_not_online: "Only an online bot can send chat.",
  command_needs_step_up: "This command isn't on the server's list: send it as a command.",
  server_settings_changed:
    "These settings changed since you opened them. Load them again to see the change.",
  mode_needs_step_up:
    "This mode holds a command that isn't on the server's list: save it with its commands.",
  mode_changed: "This mode changed since you opened it. Load it again to see the change.",
  mode_in_use_by_others: "A bot you can't set this mode on uses it, so this change can't be saved.",
  mode_in_use:
    "A bot uses this mode, so it can't be deleted. Switch every bot to another mode first.",
};

/** A refusal of the Rust side. */
function refused(code: CommandErrorCode): Extract<Outcome, { ok: false }> {
  return { ok: false, error: { code, message: MESSAGES[code] ?? code } };
}

/** A refusal of the server. */
function api(status: number, code: ErrorCode, fields?: ApiErrorDetails["fields"]): Outcome {
  const details: ApiErrorDetails = {
    status,
    code,
    message: API_MESSAGES[code] ?? code,
    request_id: "01900000-0000-7000-8000-0000000000ee",
    ...(fields === undefined ? {} : { fields }),
  };
  return { ok: false, error: { code: "api", message: MESSAGES.api ?? "", api: details } };
}

/** An answer. */
function value(answer?: unknown): Outcome {
  return { ok: true, value: answer };
}

/** A version 7 ID's text, numbered `n`. */
function id(n: number): string {
  return `01900000-0000-7000-8000-${String(n).padStart(12, "0")}`;
}

/** A user the fake keeps. */
interface User {
  readonly id: string;
  readonly username: string;
  role: UserRole;
  password: string;
  disabled: boolean;
  readonly created_at: string;
  /** The authenticator's one valid code, or null before 2FA is set up. */
  code: string | null;
  recovery: string[];
  mfaConfirmedAt?: string;
}

/** An invite the fake keeps, with its code. */
interface Invite {
  readonly response: InviteResponse;
  readonly code: string;
}

/** The one session the app holds. */
interface Session {
  readonly id: string;
  readonly user: User;
  steppedUp: boolean;
}

/** A Microsoft or offline account the fake keeps, with its grants and its bot. */
interface Account {
  readonly id: string;
  name: string;
  readonly kind: AccountKind;
  readonly edition: Edition;
  status: AccountStatus;
  /** Why it's `refused`. */
  reason?: RefusalReason;
  readonly ownerId: string;
  readonly linkedAt: string;
  readonly grants: Map<string, { level: GrantLevel; readonly by: string }>;
  readonly bot: Bot;
}

/** An account's bot: what the server keeps and reports of it. */
interface Bot {
  readonly id: string;
  modeId: string;
  serverAddress?: string;
  desiredState: BotResponse["desired_state"];
  status: BotStatus;
  /** The agent it's tied to, which the server names only to Admins and the Owner. */
  agent?: BotAgent;
  /** Its chat, oldest first, as the server keeps it: the whole line, every field. */
  readonly chat: ChatLine[];
  /** What's known of its live facts, and whether they come. */
  live: LiveFacts;
}

/** Who owns the shared `warp`: a user who never logs in. */
const WARP_OWNER = "01900000-0000-7000-8000-0000000000fa";

/** A mode the fake keeps, whole; what a viewer sees of it is `modeResponse`'s. */
interface StoredMode {
  readonly id: string;
  name: string;
  visibility: ModeVisibility;
  /** Its owner; none for a built-in mode. */
  readonly ownerId: string | null;
  version: number;
  readonly created_at: string;
  updated_at: string;
  steps: ModeStepRequest[];
  /** A scripted mode's body, as its request sent it (P15.25). */
  script?: ModeScriptRequest;
}

/**
 * A scripted body as an editor of its mode reads it (ADR-0044, E6), at the level the server would
 * stamp: 3 when its text names a batch of shift-clicks, 2 when it declares signs or its text needs
 * level 2 (Plan.md P16.15, P17.25).
 */
function shownScript(body: ModeScriptRequest): ModeScript {
  const signs = body.signs ?? [];
  return {
    api: levelOf(needsOf(body.source), signs.length),
    source: body.source,
    leash: body.leash,
    tool_guard: body.tool_guard,
    block_guard: body.block_guard.map((block) =>
      block.includes(":") ? block : `minecraft:${block}`,
    ),
    messages: body.messages.map((message) => ({ ...message, arguments_hidden: false })),
    patterns: body.patterns,
    any_time_chat: body.patterns.some((pattern) => pattern.when === "any_time"),
    signs,
  };
}

/** A stored mode's dates. */
const MODE_TIME = "2026-10-13T08:00:00.000Z";

/**
 * How long an agent's certificate has left: ten minutes short of 61 days, which on the
 * screenshots' fixed clock is 2026-12-13T12:00:00.000Z, the end their baselines were shot with.
 */
const CERTIFICATE_LEFT_MS = 61 * 86_400_000 - 600_000;

/** The modes, newest first: another user's shared `warp`, then the built-in ones with the IDs
 * the server's seeds give them. */
function storedModes(): StoredMode[] {
  const stored = (id: string, name: string, ownerId: string | null, steps: ModeStepRequest[]) => ({
    id,
    name,
    visibility: "shared" as const,
    ownerId,
    version: 1,
    created_at: MODE_TIME,
    updated_at: MODE_TIME,
    steps,
  });
  return [
    stored("01a14202-2800-7000-8000-000000000003", "warp", WARP_OWNER, [
      {
        action: { type: "send_chat", message: "/warp farm" },
        schedule: { type: "at_start" },
        probability: 100,
      },
    ]),
    stored("01a14202-2800-7000-8000-000000000002", "farm", null, [
      {
        action: { type: "attack_facing_entity" },
        schedule: { type: "every", interval_ms: 1_000, jitter_ms: 0 },
        probability: 100,
      },
    ]),
    stored("01a14202-2800-7000-8000-000000000001", "afk", null, [
      {
        action: { type: "rotate_random", max_yaw: 30, max_pitch: 10 },
        schedule: { type: "every", interval_ms: 45_000, jitter_ms: 75_000 },
        probability: 100,
      },
    ]),
  ];
}

/** The server's `[chat] command_allowlist`: commands a Control holder may send. */
const ALLOWLIST: readonly string[] = ["/spawn"];

/** The mode a new bot runs: `afk`. */
const AFK = "01a14202-2800-7000-8000-000000000001";

/** Whether `steps` send a command off the allowlist (S16). */
function holdsUnlisted(steps: readonly ModeStepRequest[]): boolean {
  return steps.some((step) => {
    const message = step.action.message?.trim() ?? "";
    return message.startsWith("/") && !ALLOWLIST.includes(message.split(/\s/, 1)[0] ?? "");
  });
}

/** The fields each action type needs (S12). */
const ACTION_NEEDS: Partial<Record<ModeActionKind, readonly (keyof ModeActionRequest)[]>> = {
  look: ["yaw", "pitch"],
  rotate_random: ["max_yaw", "max_pitch"],
  sneak: ["on"],
  hold_use: ["on"],
  select_hotbar_slot: ["slot"],
  send_chat: ["message"],
};

/** A limited step's words in the server's refusal of a second one; other kinds repeat freely. */
function limitedStep(step: ModeStepRequest): string | undefined {
  const what =
    step.action.type === "send_chat"
      ? "chat step"
      : step.action.type === "attack_facing_entity"
        ? "attack step"
        : undefined;
  if (what === undefined) {
    return undefined;
  }
  switch (step.schedule.type) {
    case "at_start":
      return `${what} at start`;
    case "every":
      return `repeating ${what}`;
    default:
      return `${what} on respawn`;
  }
}

/**
 * The first rule `steps` break, in step order, at its own path, as `ModeSteps::definition` says
 * it, in small: the fields a type needs, the chance, the shortest waits, a second limited step.
 */
function stepsRefused(steps: readonly ModeStepRequest[]): ApiErrorDetails["fields"] | undefined {
  const seen = new Set<string>();
  for (const [index, step] of steps.entries()) {
    const at = `steps[${index}]`;
    for (const field of ACTION_NEEDS[step.action.type] ?? []) {
      if (step.action[field] === undefined) {
        return [{ path: `${at}.action.${field}`, message: "is required for this type" }];
      }
    }
    if (step.schedule.type === "every") {
      const { interval_ms: interval, jitter_ms: jitter } = step.schedule;
      if (interval === undefined || jitter === undefined) {
        const field = interval === undefined ? "interval_ms" : "jitter_ms";
        return [{ path: `${at}.schedule.${field}`, message: "is required for this type" }];
      }
      const path = `${at}.schedule.interval_ms`;
      if (step.action.type === "send_chat" && interval < 30_000) {
        return [{ path, message: "must be at least 30 seconds for chat" }];
      }
      if (step.action.type === "use_item") {
        if (interval < 200) {
          return [{ path, message: "must be at least 200 ms for using an item" }];
        }
      } else if (interval < 250) {
        return [{ path, message: "must be at least 250 ms" }];
      }
    }
    if (step.probability < 1 || step.probability > 100) {
      return [{ path: `${at}.probability`, message: "must be from 1 to 100 percent" }];
    }
    const limited = limitedStep(step);
    if (limited !== undefined && seen.has(limited)) {
      return [{ path: at, message: `is a second ${limited}; a mode can have only one` }];
    }
    if (limited !== undefined) {
      seen.add(limited);
    }
  }
  return undefined;
}

/** A body's rules, as the extractor checks them before anything is read (R3). */
function modeBodyRefused(request: Record<string, unknown>): Outcome | undefined {
  const name = String(request.name).trim().toLowerCase();
  if (name === "afk" || name === "farm") {
    return api(422, "validation_failed", [{ path: "name", message: "is a built-in mode's name" }]);
  }
  const fields = stepsRefused(request.steps as ModeStepRequest[]);
  return fields === undefined ? undefined : api(422, "validation_failed", fields);
}

/** The one link flow: its user, the account it links again, and its reads. */
interface Flow {
  readonly id: string;
  readonly userId: string;
  readonly again: string | null;
  readonly edition: Edition;
  reads: number;
  linked?: Account;
}

/** A server's settings the fake keeps. */
interface Settings {
  readonly id: string;
  server: string;
  texts: string[];
  /** The chat formats as written, in order, duplicates kept (ADR-0020, R139). */
  formats: string[];
  version: number;
}

/** The key the server answers for `server`: lowercase, the port always written. */
function keyOf(server: string): string {
  const lower = server.toLowerCase();
  return lower.includes(":") ? lower : `${lower}:25565`;
}

/** A request's texts as the server keeps them: sorted, each once. */
function textsOf(texts: unknown): string[] {
  return [...new Set(Array.isArray(texts) ? texts.map(String) : [])].sort();
}

/** A request's chat formats as the server keeps them: as written, in order. */
function formatsOf(formats: unknown): string[] {
  return Array.isArray(formats) ? formats.map(String) : [];
}

/** A chat format's start: each piece of text, and whether an `{any}` comes before it. */
interface Part {
  readonly any: boolean;
  readonly text: string;
}

/** A format's parts before `{sender}` and its text after, braces read; none for a format
 * the server would refuse in a way the fake needs to see. */
function partsOf(format: string): { head: Part[]; separator: string } | undefined {
  const head: Part[] = [];
  let text = "";
  let any = false;
  let sender = false;
  let separator = "";
  let rest = format;
  while (rest.length > 0) {
    if (rest.startsWith(SENDER) || rest.startsWith(ANY)) {
      if (sender || (any && text === "")) {
        return undefined;
      }
      if (text !== "") {
        head.push({ any, text });
      }
      text = "";
      any = rest.startsWith(ANY);
      sender = rest.startsWith(SENDER);
      rest = rest.slice(sender ? SENDER.length : ANY.length);
      continue;
    }
    const escaped = rest.startsWith("{{") || rest.startsWith("}}");
    const piece = escaped ? rest.charAt(0) : String.fromCodePoint(rest.codePointAt(0) ?? 0);
    rest = rest.slice(escaped ? 2 : piece.length);
    if (sender) {
      separator += piece;
    } else {
      text += piece;
    }
  }
  return sender && separator !== "" ? { head, separator } : undefined;
}

/** `{sender}` and `{any}`, as a format writes them. */
const SENDER = "{sender}";
const ANY = "{any}";

/**
 * The name `format` reads from `line`'s start, as the server's matcher does it in small
 * (ADR-0020, S80): its text compared exactly, an `{any}` taking up to 32 characters until the
 * first place its text starts, never across a line break, then a name of 3 to 16 of
 * `[A-Za-z0-9_]` right before the format's text after it.
 */
function senderOf(format: string, line: string): string | undefined {
  const parts = partsOf(format);
  if (parts === undefined) {
    return undefined;
  }
  let rest = line;
  for (const part of parts.head) {
    if (part.any) {
      let skipped = 0;
      while (!rest.startsWith(part.text)) {
        if (skipped === 32 || rest === "" || rest.startsWith("\n")) {
          return undefined;
        }
        rest = rest.slice(String.fromCodePoint(rest.codePointAt(0) ?? 0).length);
        skipped += 1;
      }
    } else if (!rest.startsWith(part.text)) {
      return undefined;
    }
    rest = rest.slice(part.text.length);
  }
  const name = /^[A-Za-z0-9_]{1,17}/.exec(rest)?.[0];
  if (name === undefined || name.length < 3 || name.length > 16) {
    return undefined;
  }
  return rest.slice(name.length).startsWith(parts.separator) ? name : undefined;
}

/** The texts of what the server refuses a format for (ADR-0020's table, H7). */
const FORMAT_RULE = {
  empty: "must not be empty",
  long: "must be at most 64 characters",
  line: "must be one line, without control characters, formatting codes, text-direction marks or invisible characters",
  brace: "can hold only {sender} and {any}; write a brace as {{ or }}",
  sender: "must hold {sender} exactly once",
  twice: "can hold {any} at most twice",
  after: "can hold {any} only before {sender}",
  text: "must have text right after each {any}",
  separator: "must have text after {sender} that doesn't start with a letter, a digit or _",
} as const;

/**
 * What the server refuses `written` for, in the order `ChatFormats::try_new` checks it, as the
 * real app answers a preview (PR #83's review); nothing for a format it takes.
 */
function formatRefused(written: string): string | undefined {
  if (written === "") {
    return FORMAT_RULE.empty;
  }
  if ([...written].length > 64) {
    return FORMAT_RULE.long;
  }
  if (/[\p{Cc}\p{Cf}\u00a7]/u.test(written)) {
    return FORMAT_RULE.line;
  }
  let sender = false;
  let separator = "";
  let pendingAny = false;
  let wildcards = 0;
  let rest = written;
  while (rest !== "") {
    if (rest.startsWith(SENDER)) {
      if (pendingAny) {
        return FORMAT_RULE.text;
      }
      if (sender) {
        return FORMAT_RULE.sender;
      }
      sender = true;
      rest = rest.slice(SENDER.length);
    } else if (rest.startsWith(ANY)) {
      if (pendingAny) {
        return FORMAT_RULE.text;
      }
      if (sender) {
        return FORMAT_RULE.after;
      }
      if (wildcards === 2) {
        return FORMAT_RULE.twice;
      }
      wildcards += 1;
      pendingAny = true;
      rest = rest.slice(ANY.length);
    } else {
      const escaped = rest.startsWith("{{") || rest.startsWith("}}");
      const piece = String.fromCodePoint(rest.codePointAt(0) ?? 0);
      if (!escaped && (piece === "{" || piece === "}")) {
        return pendingAny ? FORMAT_RULE.text : FORMAT_RULE.brace;
      }
      pendingAny = false;
      if (sender) {
        if (separator === "" && /^[A-Za-z0-9_]$/.test(piece)) {
          return FORMAT_RULE.separator;
        }
        separator += piece;
      }
      rest = rest.slice(escaped ? 2 : piece.length);
    }
  }
  if (pendingAny) {
    return FORMAT_RULE.text;
  }
  if (!sender) {
    return FORMAT_RULE.sender;
  }
  return separator === "" ? FORMAT_RULE.separator : undefined;
}

/** The refusal of the first of `formats` the server wouldn't take, at its own path. */
function formatsRefused(formats: readonly string[]): Outcome | undefined {
  if (formats.length > 8) {
    return api(422, "validation_failed", [
      { path: "chat_formats", message: "must hold at most 8 formats" },
    ]);
  }
  for (const [index, written] of formats.entries()) {
    const message = formatRefused(written);
    if (message !== undefined) {
      return api(422, "validation_failed", [{ path: `chat_formats[${index}]`, message }]);
    }
  }
  return undefined;
}

/** What the first of `formats` that fits reads from `line`, and its place from 0. */
function preview(formats: readonly string[], line: string): PreviewChatFormatsResponse {
  for (const [format, written] of formats.entries()) {
    const sender = senderOf(written, line);
    if (sender !== undefined) {
      return { sender, format };
    }
  }
  return {};
}

/** The cross-field rule's refusal: a row holds a text unless it holds a format (R140). */
function holdsNothing(): Outcome {
  return api(422, "validation_failed", [
    {
      path: "conflict_texts",
      message: "must hold at least one text, unless a chat format is set",
    },
  ]);
}

/** `settings` as the server answers them: each text as its lines. */
function settingsResponse(settings: Settings): ServerSettingsResponse {
  return {
    id: settings.id,
    server: settings.server,
    conflict_texts: settings.texts.map((text) => ({ lines: text.split("\n") })),
    chat_formats: [...settings.formats],
    version: settings.version,
    created_at: "2026-10-28T08:00:00.000Z",
    updated_at: "2026-10-28T08:00:00.000Z",
  };
}

/** A pending login or setup step. */
type Pending =
  | { readonly kind: "mfa"; readonly user: User; tries: number }
  | { readonly kind: "setup"; readonly user: User; readonly replace: boolean; enrolled: boolean };

/** The fake backend of one test; see the module comment. */
export class FakeBackend {
  readonly #users: User[] = [];
  readonly #invites: Invite[] = [];
  #session: Session | null = null;
  /** How the live events watch the app holds open ends: settled by a newer one or a logout. */
  #watch: ((outcome: Outcome) => void) | null = null;
  #pending: Pending | null = null;
  readonly #accounts: Account[] = [];
  #modes: StoredMode[] = storedModes();
  /** The modes a bot of another user uses, one this fake doesn't keep (`usedByOthers`). */
  readonly #usedByOthers = new Set<string>();
  /** The servers' settings, newest first. */
  #settings: Settings[] = [];
  /** The agents, newest first. */
  readonly #agents: AgentResponse[] = [];
  /** The audit log, oldest first, and the IDs of its rows that don't read back. */
  readonly #audit: AuditEntryResponse[] = [];
  readonly #unreadable: number[] = [];
  #auditEntries = 0;
  #flow: Flow | null = null;
  /** How the next flows end instead of `linked` (`endLinkWith`). */
  #flowEnd: LinkFlowResponse | null = null;
  /** The servers a Bedrock bot may join; `null` while the host allows no Bedrock accounts. */
  #bedrock: readonly string[] | null = null;
  #opened = 0;
  #accountNames = 0;
  #ids = 100;
  #codes = 0;
  #lines = 0;
  /** What a line sent to an online bot answers: `sent` (200), or `pending` (202). */
  chatOutcome: ChatSendOutcome = "sent";
  /** The last line sent, with its request, for a spec to push its `chat` and `chat_sent`. */
  lastSend: { readonly request: string; readonly line: ChatLine } | null = null;

  #refusing: CommandErrorCode | null = null;
  /** What `check_update` answers: up to date unless a spec says otherwise (ADR-0022, S27). */
  #update: UpdateCheck | CommandErrorCode = { state: "up_to_date", current: "0.1.0" };
  /** What `install_update` refuses with; `null`: it starts, as far as the fake goes. */
  #install: CommandErrorCode | null = null;
  readonly #held = new Set<string>();
  readonly #called = new Map<string, number>();
  readonly #refuseNext = new Map<string, Outcome>();
  readonly #refusingCommand = new Map<string, Outcome>();
  readonly #waiting: (() => void)[] = [];
  /** The time a state's `since` and a sent line's `at` take: fixed in the screenshots (S131). */
  readonly #now: () => Date;

  constructor(options: { readonly now?: () => Date } = {}) {
    this.#now = options.now ?? (() => new Date());
    this.#addUser(OWNER, "owner", true);
    this.#addUser(NEW_USER, "member", false);
    this.#addUser(MEMBER, "member", true);
    this.#invites.push({
      code: INVITE_CODE,
      response: {
        id: id(this.#next()),
        role: "member",
        state: "pending",
        created_by: { id: this.#user(OWNER).id, username: OWNER },
        created_at: "2026-10-13T08:00:00.000Z",
        expires_at: "2026-10-16T08:00:00.000Z",
      },
    });
  }

  #next(): number {
    this.#ids += 1;
    return this.#ids;
  }

  /** A new 6-digit code, never the same twice. */
  #newCode(): string {
    this.#codes += 1;
    return String(100_000 + this.#codes);
  }

  #addUser(username: string, role: UserRole, withMfa: boolean): User {
    const user: User = {
      id: id(this.#next()),
      username,
      role,
      password: PASSWORD,
      disabled: false,
      created_at: "2026-10-13T08:00:00.000Z",
      code: withMfa ? this.#newCode() : null,
      recovery: [],
      ...(withMfa ? { mfaConfirmedAt: "2026-10-13T08:05:00.000Z" } : {}),
    };
    this.#users.push(user);
    return user;
  }

  #user(username: string): User {
    const user = this.#users.find((one) => one.username.toLowerCase() === username.toLowerCase());
    if (user === undefined) {
      throw new Error(`the fake has no user ${username}`);
    }
    return user;
  }

  /** `username`'s authenticator's current code. */
  code(username: string): string {
    const code = this.#user(username).code;
    if (code === null) {
      throw new Error(`${username} has no authenticator`);
    }
    return code;
  }

  /** The code that confirms a pending setup. */
  setupCode(): string {
    return "424242";
  }

  /** Whether `username` exists with 2FA set up. */
  hasMfa(username: string): boolean {
    return this.#users.some((user) => user.username === username && user.code !== null);
  }

  /** The newest invite's code. */
  newestInviteCode(): string | undefined {
    return this.#invites.at(-1)?.code;
  }

  /**
   * Runs `command` with `args`, as the app's Rust side and the server would: at once, but a
   * live events watch, which answers when it ends.
   */
  handle(command: string, args: Record<string, unknown>): Outcome | Promise<Outcome> {
    const name = callName(command, args);
    this.#called.set(name, (this.#called.get(name) ?? 0) + 1);
    const refusal = this.#refuseNext.get(name);
    if (refusal !== undefined) {
      this.#refuseNext.delete(name);
      return refusal;
    }
    const lasting = this.#refusingCommand.get(name);
    if (lasting !== undefined) {
      return lasting;
    }
    // Not the theme's, which reaches no server, nor the profile, which only the app holds,
    // nor the updater's, which ask GitHub (ADR-0022, S27), nor the app's version (U37), nor a
    // script's check and a conversion to one, which the app answers itself (ADR-0045, ADR-0046),
    // nor the textures on this PC (ADR-0079).
    if (
      this.#refusing !== null &&
      command !== "set_window_theme" &&
      command !== "server_profile" &&
      command !== "check_update" &&
      command !== "install_update" &&
      command !== "app_version" &&
      command !== "check_script" &&
      command !== "convert_to_script" &&
      !isAboutTextures(command)
    ) {
      // The real logout ends the session in the app whatever the server does, and answers
      // that the server wasn't told (ADR-0022, S1).
      if (command === "logout") {
        return this.#logOut({ server: "unconfirmed", error: refused(this.#refusing).error });
      }
      return refused(this.#refusing);
    }
    if (this.#held.has(name)) {
      return new Promise<void>((resolve) => this.#waiting.push(resolve)).then(() =>
        this.#answer(command, args),
      );
    }
    return this.#answer(command, args);
  }

  /** The next `command` answers `status` and `code`, with `retryAfter` seconds to wait if given. */
  refuseNext(command: CallName, status: number, code: ErrorCode, retryAfter?: number): void {
    const outcome = api(status, code) as Extract<Outcome, { ok: false }>;
    this.#refuseNext.set(
      command,
      retryAfter === undefined || outcome.error.api === undefined
        ? outcome
        : {
            ...outcome,
            error: {
              ...outcome.error,
              api: { ...outcome.error.api, retry_after_secs: retryAfter },
            },
          },
    );
  }

  /**
   * Every `command` answers `status` and `code` until `refuse(command, null)`: for a screen's failed
   * state, which a read on mount would otherwise retry past (L4).
   */
  refuse(
    command: CallName,
    refusal: { readonly status: number; readonly code: ErrorCode } | null,
  ): void {
    if (refusal === null) {
      this.#refusingCommand.delete(command);
    } else {
      this.#refusingCommand.set(command, api(refusal.status, refusal.code));
    }
  }

  /** How many times `command` reached the fake. Names only: arguments may hold a secret. */
  timesCalled(command: CallName): number {
    return this.#called.get(command) ?? 0;
  }

  /** Every command but the profile's and the theme's fails as `code`, until `null` (S96). */
  refuseAll(code: CommandErrorCode | null): void {
    this.#refusing = code;
  }

  /** What `check_update` answers from now on: a check, or a refusal's code (ADR-0022, S27). */
  answerUpdate(answer: UpdateCheck | CommandErrorCode): void {
    this.#update = answer;
  }

  /** What `install_update` answers from now on: `null` starts it, a code refuses it. */
  answerInstall(code: CommandErrorCode | null): void {
    this.#install = code;
  }

  /** `command` waits unanswered, for a screen's loading state, until `release` (S96). */
  hold(command: CallName): void {
    this.#held.add(command);
  }

  /**
   * Whether the call `name` (`callName`) is unanswered on purpose right now: held back (`hold`),
   * or the live events watch, which stays open while its session lasts.
   */
  keepsOpen(name: string): boolean {
    return name === "watch_events" || this.#held.has(name);
  }

  /** Answers every call `hold` kept waiting, and holds nothing more. */
  release(): void {
    this.#held.clear();
    for (const resolve of this.#waiting.splice(0)) {
      resolve();
    }
  }

  /** A logout: the session ends here, and `answer` says whether the server was told. */
  #logOut(answer: LogoutResponse): Outcome {
    this.#endWatch(refused("no_session"));
    this.#session = null;
    return value(answer);
  }

  #answer(command: string, args: Record<string, unknown>): Outcome | Promise<Outcome> {
    const request = (args.request ?? {}) as Record<string, unknown>;
    switch (command as Command) {
      case "server_profile":
        return value({ state: "set", profile: { url: SERVER } } satisfies ServerProfileState);
      case "set_server_profile":
        return refused("invalid_server_url");
      case "check_server":
        return value();
      case "login":
        return this.#login(String(request.username), String(request.password));
      case "login_mfa":
        return this.#loginMfa(String(args.code));
      case "logout":
        return this.#logOut({ server: "ended" });
      case "register":
        return this.#register(
          String(request.invite),
          String(request.username),
          String(request.password),
        );
      case "step_up":
        return this.#stepUp(String(request.password));
      case "mfa_enroll":
        return this.#enroll();
      case "mfa_confirm":
        return this.#confirm(String(args.code));
      case "mfa_reset":
        return this.#reset();
      case "me":
        return this.#signedIn((session) => value(this.#me(session.user)));
      case "change_password":
        return this.#steppedUp((session) => {
          session.user.password = String(request.new_password);
          session.steppedUp = false;
          return value();
        });
      case "sessions":
        return this.#signedIn((session) =>
          value({
            items: [
              {
                id: session.id,
                created_at: "2026-10-13T09:00:00.000Z",
                last_used_at: "2026-10-13T09:00:00.000Z",
                expires_at: "2026-10-20T09:00:00.000Z",
                current: true,
              },
            ],
          } satisfies SessionPage),
        );
      case "revoke_session":
        return api(409, "conflict");
      case "users":
        return this.#admin(() =>
          value({
            items: [...this.#users].reverse().map((user) => this.#userResponse(user)),
          } satisfies UserPage),
        );
      case "patch_user":
        return this.#patch(String(args.id), request);
      case "invites":
        return this.#admin(() =>
          value({
            items: [...this.#invites].reverse().map((one) => one.response),
          } satisfies InvitePage),
        );
      case "create_invite":
        return this.#createInvite(String(request.role));
      case "revoke_invite":
        return this.#revokeInvite(String(args.id));
      case "watch_events":
        return this.#startWatch();
      case "watch_facts":
        return this.#signedIn((session) =>
          this.#watchFacts(session.user, (request as Partial<WatchRequest>).bots ?? []),
        );
      // No agent here sends a view, until a screen's own specs need one: its messages are bytes,
      // which this fake's JSON can't carry.
      case "live_view":
        return this.#liveView((args.act ?? {}) as Partial<LiveViewAct>);
      case "server_settings":
        return this.#admin(() =>
          value({ items: this.#settings.map(settingsResponse) } satisfies ServerSettingsPage),
        );
      case "create_server_settings":
        return this.#signedIn(() => this.#admin(() => this.#createSettings(request)));
      case "update_server_settings":
        return this.#signedIn(() =>
          this.#admin(() => this.#updateSettings(String(args.id), request)),
        );
      case "delete_server_settings":
        return this.#signedIn(() =>
          this.#admin(() => {
            const kept = this.#settings.filter((one) => one.id !== String(args.id));
            if (kept.length === this.#settings.length) {
              return api(404, "not_found");
            }
            this.#settings = kept;
            return value();
          }),
        );
      case "preview_chat_formats":
        return this.#admin(() => {
          const formats = formatsOf(request.chat_formats);
          return formatsRefused(formats) ?? value(preview(formats, String(request.line ?? "")));
        });
      case "audit":
        return this.#admin(() => this.#auditPage(args));
      case "agents":
        return this.#admin(() => value({ items: [...this.#agents] } satisfies AgentPage));
      case "disable_agent":
        return this.#signedIn((session) =>
          this.#admin(() => this.#disableAgent(session, String(args.id))),
        );
      case "release_agent":
        return this.#signedIn((session) =>
          this.#admin(() => this.#releaseAgent(session, String(args.id))),
        );
      case "user_grants":
        return this.#reviewOf(args.id, (user) =>
          value({
            items: this.#accounts
              .filter((account) => account.grants.has(user.id))
              .map((account) => this.#heldGrant(user, account)),
          } satisfies HeldGrantPage),
        );
      case "shared_accounts":
        return this.#reviewOf(args.id, (user, session) =>
          value({
            items: this.#accounts
              .filter((account) => account.ownerId === user.id && account.grants.size > 0)
              .map((account) => this.#accountResponse(session.user, account)),
          } satisfies AccountPage),
        );
      case "leave_account":
        return this.#signedIn((session) => this.#leave(session, String(args.id)));
      default:
        return this.#accountCommand(command as Command, args);
    }
  }

  /**
   * An agent named `name`, enabled and online unless `changes` say otherwise; newest first. Its
   * certificate ends {@link CERTIFICATE_LEFT_MS} after the fake's clock, never on a fixed day: a
   * fixed one came within the page's 14-day warning as the calendar reached it.
   */
  addAgent(name: string, changes: Partial<AgentResponse> = {}): string {
    const agentId = id(this.#next());
    this.#agents.unshift({
      id: agentId,
      name,
      enabled: true,
      status: "online",
      bots: 0,
      capacity: 10,
      version: "0.1.0",
      last_seen_at: "2026-10-13T12:00:00.000Z",
      not_after: new Date(this.#now().getTime() + CERTIFICATE_LEFT_MS).toISOString(),
      created_at: "2026-10-13T11:00:00.000Z",
      ...changes,
    });
    return agentId;
  }

  /** An audit entry as the server would list it, its ID the next one. */
  addAuditEntry(entry: Partial<Omit<AuditEntryResponse, "id">>): number {
    this.#auditEntries += 1;
    this.#audit.push({
      id: this.#auditEntries,
      at: "2026-10-13T12:00:00.000Z",
      action: "auth.login",
      outcome: "success",
      metadata: [],
      ...entry,
    });
    return this.#auditEntries;
  }

  /** The next audit ID as a row that doesn't read back (ADR-0020, S52). */
  addUnreadableEntry(): number {
    this.#auditEntries += 1;
    this.#unreadable.push(this.#auditEntries);
    return this.#auditEntries;
  }

  /** A new Admin `username` with 2FA, and their ID. */
  addAdmin(username: string): string {
    return this.#addUser(username, "admin", true).id;
  }

  /** An invite `creator` made, used by `user` if given, else pending: for the long lists (L4). */
  addInvite(creator: string, user?: string): string {
    const response: InviteResponse = {
      id: id(this.#next()),
      role: "member",
      state: user === undefined ? "pending" : "used",
      created_by: { id: this.#user(creator).id, username: creator },
      created_at: "2026-10-13T08:00:00.000Z",
      expires_at: "2026-10-16T08:00:00.000Z",
      ...(user === undefined ? {} : { used_by: { id: this.#user(user).id, username: user } }),
    };
    this.#invites.push({ code: this.#newCode(), response });
    return response.id;
  }

  /** A Member named `username`, never logged in and disabled if asked: for the long lists (L4). */
  addMember(username: string, options: { readonly disabled?: boolean } = {}): string {
    const user = this.#addUser(username, "member", false);
    user.disabled = options.disabled === true;
    return user.id;
  }

  /** The ID of the user named `username`. */
  userId(username: string): string {
    return this.#user(username).id;
  }

  /** Gives `username` a grant at `level` on `accountId`, from its owner. */
  share(accountId: string, username: string, level: GrantLevel): void {
    const account = this.#accounts.find((one) => one.id === accountId);
    if (account === undefined) {
      throw new Error(`the fake has no account ${accountId}`);
    }
    account.grants.set(this.#user(username).id, { level, by: account.ownerId });
  }

  /** One page of the audit log, newest first, narrowed to its target (ADR-0020, S89). */
  #auditPage(args: Record<string, unknown>): Outcome {
    const kind = args.targetKind;
    const target = args.targetId;
    const before = typeof args.before === "number" ? args.before : Number.MAX_SAFE_INTEGER;
    const limit = typeof args.limit === "number" ? args.limit : 50;
    const entries = this.#audit
      .filter(
        (entry) =>
          kind === undefined || (entry.target?.kind === kind && entry.target.id === target),
      )
      .map((entry) => entry.id);
    const ids = [...entries, ...(kind === undefined ? this.#unreadable : [])]
      .filter((one) => one < before)
      .sort((a, b) => b - a);
    const page = ids.slice(0, limit);
    const last = page.at(-1);
    return value({
      items: page.flatMap((one) => this.#audit.filter((entry) => entry.id === one)),
      unreadable: page.filter((one) => this.#unreadable.includes(one)),
      ...(ids.length > limit && last !== undefined ? { next: last } : {}),
    } satisfies AuditPage);
  }

  #disableAgent(session: Session, agentId: string): Outcome {
    const agent = this.#agents.find((one) => one.id === agentId);
    if (agent === undefined) {
      return api(404, "not_found");
    }
    if (agent.enabled) {
      agent.enabled = false;
      agent.status = "disabled";
      this.addAuditEntry({
        actor: session.user.id,
        ip: "192.0.2.10",
        action: "agent.disable",
        target: { kind: "agent", id: agent.id },
        metadata: [
          { key: "name", text: agent.name },
          { key: "via", text: "http" },
        ],
      });
    }
    return value({ ...agent });
  }

  #releaseAgent(session: Session, agentId: string): Outcome {
    const agent = this.#agents.find((one) => one.id === agentId);
    if (agent === undefined) {
      return api(404, "not_found");
    }
    if (agent.enabled) {
      return api(409, "agent_not_disabled");
    }
    if (agent.bots > 0) {
      this.addAuditEntry({
        actor: session.user.id,
        ip: "192.0.2.10",
        action: "agent.release",
        target: { kind: "agent", id: agent.id },
        metadata: [
          { key: "count", int: agent.bots },
          { key: "via", text: "http" },
        ],
      });
      agent.bots = 0;
    }
    return value({ ...agent });
  }

  /**
   * The Owner's review of the user `target` (ADR-0020, S50), in the server's order: an unknown
   * user first, then `ReviewUserGrants`' cells of the matrix. Nobody reviews themselves.
   */
  #reviewOf(target: unknown, then: (user: User, session: Session) => Outcome): Outcome {
    return this.#signedIn((session) => {
      const user = this.#users.find((one) => one.id === target);
      if (user === undefined) {
        return api(404, "not_found");
      }
      if (session.user.role === "owner" && user.id !== session.user.id) {
        return then(user, session);
      }
      if (session.user.role === "member" && user.id !== session.user.id) {
        return api(404, "not_found");
      }
      return api(403, "forbidden");
    });
  }

  #heldGrant(user: User, account: Account): HeldGrantResponse {
    const grant = account.grants.get(user.id);
    const label = (userId: string | undefined) => ({
      id: userId ?? "",
      username: this.#users.find((one) => one.id === userId)?.username ?? "",
    });
    return {
      account: { id: account.id, name: account.name, edition: account.edition },
      owner: label(account.ownerId),
      level: grant?.level ?? "view",
      granted_by: label(grant?.by),
      granted_at: "2026-10-13T12:30:00.000Z",
      dormant: this.#implicitManage(user, account),
    };
  }

  /** Gives up the caller's grant on `accountId` (ADR-0020, S51). */
  #leave(session: Session, accountId: string): Outcome {
    const account = this.#accounts.find((one) => one.id === accountId);
    if (account === undefined || this.#level(session.user, account) === null) {
      return api(404, "not_found");
    }
    if (this.#implicitManage(session.user, account)) {
      return api(403, "forbidden");
    }
    const grant = account.grants.get(session.user.id);
    account.grants.delete(session.user.id);
    this.addAuditEntry({
      actor: session.user.id,
      ip: "192.0.2.10",
      action: "grant.revoke",
      target: { kind: "account", id: account.id },
      metadata: [
        { key: "grantee", text: session.user.id },
        { key: "level", text: grant?.level ?? "view" },
        { key: "via", text: "leave" },
      ],
    });
    return value();
  }

  /** A new watch: held until a newer one starts or the session ends, which stops the older. */
  #startWatch(): Outcome | Promise<Outcome> {
    if (this.#session === null) {
      return refused("no_session");
    }
    this.#endWatch(value());
    return new Promise((resolve) => {
      this.#watch = resolve;
    });
  }

  /** Ends the page's live watch by itself, while its session goes on: the hint's stopped row. */
  stopWatch(): void {
    this.#endWatch(value());
  }

  /** Ends the held watch, if there is one, with `outcome`. */
  #endWatch(outcome: Outcome): void {
    this.#watch?.(outcome);
    this.#watch = null;
  }

  #signedIn(then: (session: Session) => Outcome): Outcome {
    return this.#session === null ? refused("no_session") : then(this.#session);
  }

  #steppedUp(then: (session: Session) => Outcome): Outcome {
    return this.#signedIn((session) =>
      session.steppedUp ? then(session) : api(403, "step_up_required"),
    );
  }

  #admin(then: (session: Session) => Outcome): Outcome {
    return this.#signedIn((session) =>
      session.user.role === "member" ? api(403, "forbidden") : then(session),
    );
  }

  #login(username: string, password: string): Outcome {
    if (this.#session !== null) {
      return refused("already_logged_in");
    }
    const user = this.#users.find((one) => one.username.toLowerCase() === username.toLowerCase());
    if (user === undefined || user.password !== password || user.disabled) {
      return api(401, "invalid_credentials");
    }
    if (user.code === null) {
      this.#pending = { kind: "setup", user, replace: false, enrolled: false };
      return value({ step: "setup_required", expires_in: 600 } satisfies LoginStepResponse);
    }
    this.#pending = { kind: "mfa", user, tries: 3 };
    return value({ step: "mfa_required", expires_in: 300 } satisfies LoginStepResponse);
  }

  #loginMfa(code: string): Outcome {
    const pending = this.#pending;
    if (pending?.kind !== "mfa") {
      return refused("no_pending_step");
    }
    const user = pending.user;
    const recovery = user.recovery.indexOf(code);
    if (code === user.code || recovery >= 0) {
      if (recovery >= 0) {
        user.recovery.splice(recovery, 1);
      } else {
        user.code = this.#newCode();
      }
      this.#pending = null;
      this.#session = { id: id(this.#next()), user, steppedUp: false };
      return value();
    }
    pending.tries -= 1;
    if (pending.tries === 0) {
      this.#pending = null;
    }
    return api(401, "invalid_credentials");
  }

  #register(invite: string, username: string, password: string): Outcome {
    const found = this.#invites.find(
      (one) => one.code === invite && one.response.state === "pending",
    );
    if (found === undefined) {
      return api(422, "validation_failed", [{ path: "invite", message: "can't be used" }]);
    }
    if (this.#users.some((user) => user.username.toLowerCase() === username.toLowerCase())) {
      return api(422, "validation_failed", [{ path: "username", message: "is taken" }]);
    }
    const user = this.#addUser(username, found.response.role, false);
    user.password = password;
    const index = this.#invites.indexOf(found);
    this.#invites[index] = {
      code: found.code,
      response: {
        ...found.response,
        state: "used",
        used_by: { id: user.id, username },
        used_at: "2026-10-13T10:00:00.000Z",
      },
    };
    return value({ id: user.id, username, role: user.role } satisfies RegisterResponse);
  }

  #stepUp(password: string): Outcome {
    return this.#signedIn((session) => {
      if (password !== session.user.password) {
        return api(403, "forbidden");
      }
      session.steppedUp = true;
      return value();
    });
  }

  #enroll(): Outcome {
    const pending = this.#pending;
    if (pending?.kind !== "setup") {
      return refused("no_pending_step");
    }
    pending.enrolled = true;
    const secret = "JBSWY3DPEHPK3PXP";
    return value({
      otpauth_uri: `otpauth://totp/afkfleet:${pending.user.username}?secret=${secret}&issuer=afkfleet`,
      qr_svg: `data:image/svg+xml;base64,${btoa('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><rect width="8" height="8"/></svg>')}`,
      secret,
    } satisfies MfaEnrollResponse);
  }

  #confirm(code: string): Outcome {
    const pending = this.#pending;
    if (pending?.kind !== "setup" || !pending.enrolled) {
      return refused("no_pending_step");
    }
    if (code !== this.setupCode()) {
      return api(422, "validation_failed", [{ path: "code", message: "doesn't match" }]);
    }
    const user = pending.user;
    user.code = this.#newCode();
    user.mfaConfirmedAt = "2026-10-13T10:05:00.000Z";
    user.recovery = Array.from({ length: 10 }, (_, n) => `rcvr-${user.username}-${n}`);
    this.#pending = null;
    return value({ recovery_codes: [...user.recovery] } satisfies MfaConfirmResponse);
  }

  #reset(): Outcome {
    return this.#steppedUp((session) => {
      this.#pending = { kind: "setup", user: session.user, replace: true, enrolled: false };
      return value({ expires_in: 600 } satisfies SetupStepResponse);
    });
  }

  #me(user: User): MeResponse {
    return {
      id: user.id,
      username: user.username,
      role: user.role,
      created_at: user.created_at,
      password_changed_at: user.created_at,
      ...(user.mfaConfirmedAt === undefined ? {} : { mfa_confirmed_at: user.mfaConfirmedAt }),
      recovery_codes_left: user.recovery.length,
      failed_code_attempts: { count: 0 },
      ...(this.#linksBedrock(user) ? { may_link_bedrock: true } : {}),
    };
  }

  #userResponse(user: User): UserResponse {
    return {
      id: user.id,
      username: user.username,
      role: user.role,
      disabled: user.disabled,
      created_at: user.created_at,
      mfa_enrolled: user.code !== null,
    };
  }

  #patch(target: string, request: Record<string, unknown>): Outcome {
    return this.#signedIn((session) => {
      const user = this.#users.find((one) => one.id === target);
      if (user === undefined) {
        return api(404, "not_found");
      }
      if (session.user.role !== "owner" && user.role !== "member") {
        return api(403, "forbidden");
      }
      if (request.role === "member" || request.role === "admin") {
        user.role = request.role;
      }
      if (typeof request.disabled === "boolean") {
        user.disabled = request.disabled;
      }
      return value(this.#userResponse(user));
    });
  }

  #createInvite(role: string): Outcome {
    return this.#signedIn((session) => {
      if (role !== "member" && role !== "admin") {
        return api(403, "forbidden");
      }
      const n = this.#next();
      const invite: Invite = {
        code: `afk_iv_placeholderplaceholderplaceholder${String(n).padStart(3, "0")}`,
        response: {
          id: id(n),
          role,
          state: "pending",
          created_by: { id: session.user.id, username: session.user.username },
          created_at: "2026-10-13T11:00:00.000Z",
          expires_at: "2026-10-16T11:00:00.000Z",
        },
      };
      this.#invites.push(invite);
      return value({ code: invite.code, invite: invite.response } satisfies CreatedInviteResponse);
    });
  }

  /** A server's new settings, as the server's create answers them. */
  #createSettings(request: Record<string, unknown>): Outcome {
    const server = keyOf(String(request.server));
    const texts = textsOf(request.conflict_texts);
    const formats = formatsOf(request.chat_formats);
    if (texts.length === 0 && formats.length === 0) {
      return holdsNothing();
    }
    // The server's order: the cap, then a taken server.
    if (this.#settings.length >= 100) {
      return api(409, "conflict");
    }
    if (this.#settings.some((one) => one.server === server)) {
      return api(422, "validation_failed", [{ path: "server", message: "already has settings" }]);
    }
    const settings: Settings = { id: id(this.#next()), server, texts, formats, version: 1 };
    this.#settings = [settings, ...this.#settings];
    return value(settingsResponse(settings));
  }

  /** Settings `target` as an edit leaves them, at the version it read. */
  #updateSettings(target: string, request: Record<string, unknown>): Outcome {
    const server = keyOf(String(request.server));
    const texts = textsOf(request.conflict_texts);
    const formats = formatsOf(request.chat_formats);
    // The server's order: its extractor's rules, then the lookup, then the version.
    if (texts.length === 0 && formats.length === 0) {
      return holdsNothing();
    }
    const settings = this.#settings.find((one) => one.id === target);
    if (settings === undefined) {
      return api(404, "not_found");
    }
    if (
      server === settings.server &&
      texts.join("\0") === settings.texts.join("\0") &&
      formats.join("\0") === settings.formats.join("\0") &&
      formats.length === settings.formats.length
    ) {
      return value(settingsResponse(settings));
    }
    if (Number(request.version) !== settings.version) {
      return api(409, "server_settings_changed");
    }
    if (this.#settings.some((one) => one.id !== target && one.server === server)) {
      return api(422, "validation_failed", [{ path: "server", message: "already has settings" }]);
    }
    settings.server = server;
    settings.texts = texts;
    settings.formats = formats;
    settings.version += 1;
    return value(settingsResponse(settings));
  }

  #revokeInvite(target: string): Outcome {
    return this.#signedIn(() => {
      const index = this.#invites.findIndex((one) => one.response.id === target);
      const found = this.#invites[index];
      if (found === undefined) {
        return api(404, "not_found");
      }
      if (found.response.state === "used") {
        return api(409, "conflict");
      }
      this.#invites[index] = {
        code: found.code,
        response: { ...found.response, state: "revoked", revoked_at: "2026-10-13T12:00:00.000Z" },
      };
      return value();
    });
  }

  // ---- Microsoft accounts (P9.8) ----

  /** How many times the app asked to open Microsoft's page. */
  opened(): number {
    return this.#opened;
  }

  /** An account of `username`'s, named `AfkBot<n>`, for a test to start from. */
  addAccount(username: string, status: AccountStatus = "active"): string {
    return this.#addAccount(this.#user(username), "microsoft", status).id;
  }

  /**
   * A Bedrock account of `username`'s, by default the made-up gamertag `BEDROCK_NAME`, for a test to
   * start from; whether the host allows one is `allowBedrock`'s.
   */
  addBedrockAccount(
    username: string,
    options: {
      readonly name?: string;
      readonly status?: AccountStatus;
      readonly reason?: RefusalReason;
    } = {},
  ): string {
    const account = this.#addAccount(
      this.#user(username),
      "microsoft",
      options.status ?? "active",
      options.name ?? BEDROCK_NAME,
      "bedrock",
    );
    if (options.reason !== undefined) {
      account.reason = options.reason;
    }
    return account.id;
  }

  /** The host allows Bedrock accounts from now on, whose bots may join `servers` (ADR-0074). */
  allowBedrock(...servers: string[]): void {
    this.#bedrock = servers;
  }

  /** The host allows no Bedrock accounts any more: those there are stay. */
  forbidBedrock(): void {
    this.#bedrock = null;
  }

  /** Whether `user` may link a Bedrock account: an Admin or the Owner, while the host allows it. */
  #linksBedrock(user: User): boolean {
    return this.#bedrock !== null && user.role !== "member";
  }

  #addAccount(
    owner: User,
    kind: AccountKind,
    status: AccountStatus,
    name?: string,
    edition: Edition = "java",
  ): Account {
    this.#accountNames += 1;
    const accountId = id(this.#next());
    const account: Account = {
      id: accountId,
      name: name ?? `AfkBot${this.#accountNames}`,
      kind,
      edition,
      status,
      ownerId: owner.id,
      linkedAt: "2026-10-13T12:00:00.000Z",
      grants: new Map(),
      bot: {
        id: id(this.#next()),
        modeId: AFK,
        desiredState: "stopped",
        status: { kind: "unplaced", why: "stopped" },
        chat: [],
        live: { status: "watching", facts: {} },
      },
    };
    this.#accounts.push(account);
    return account;
  }

  /** Whether `user` manages `account` by owning it or through their role. */
  #implicitManage(user: User, account: Account): boolean {
    const owner = this.#users.find((one) => one.id === account.ownerId);
    return (
      account.ownerId === user.id ||
      user.role === "owner" ||
      (user.role === "admin" && owner?.role === "member")
    );
  }

  /** What `user` holds on `account`: their grant or their implicit Manage, or nothing. */
  #level(user: User, account: Account): GrantLevel | null {
    return this.#implicitManage(user, account)
      ? "manage"
      : (account.grants.get(user.id)?.level ?? null);
  }

  /** Whether `user` manages a private mode of `owner`: their own, the Owner, or an Admin's Member. */
  #managesMode(user: User, ownerId: string): boolean {
    const owner = this.#users.find((one) => one.id === ownerId);
    return (
      ownerId === user.id ||
      user.role === "owner" ||
      (user.role === "admin" && owner?.role === "member")
    );
  }

  /** Whether `user` sees `mode`. */
  #seesMode(user: User, mode: StoredMode): boolean {
    return (
      mode.visibility === "shared" ||
      (mode.ownerId !== null && this.#managesMode(user, mode.ownerId))
    );
  }

  /** Whether `user` may edit `mode` if it had `visibility`, as `authorize()` says it (S14). */
  #editsMode(user: User, mode: StoredMode, visibility: ModeVisibility): boolean {
    if (mode.ownerId === null) {
      return false;
    }
    return visibility === "private"
      ? this.#managesMode(user, mode.ownerId)
      : user.role === "owner" || (mode.ownerId === user.id && user.role === "admin");
  }

  /** `mode` as `user` sees it (S14, S15, S68). */
  #modeResponse(user: User, mode: StoredMode): ModeResponse {
    const editable = this.#editsMode(user, mode, mode.visibility);
    const other = mode.visibility === "private" ? "shared" : "private";
    const owner = this.#users.find((one) => one.id === mode.ownerId);
    return {
      id: mode.id,
      name: mode.name,
      visibility: mode.visibility,
      ownership:
        mode.ownerId === null ? "built_in" : mode.ownerId === user.id ? "mine" : "someone_else",
      ...(owner !== undefined && user.role !== "member"
        ? { owner: { id: owner.id, username: owner.username } }
        : {}),
      editable,
      deletable: editable,
      visibility_editable: editable && this.#editsMode(user, mode, other),
      unlisted_command: holdsUnlisted(mode.steps),
      version: mode.version,
      created_at: mode.created_at,
      updated_at: mode.updated_at,
      ...(mode.script === undefined ? {} : { script: shownScript(mode.script) }),
      steps: mode.steps.map((step) => {
        const message = step.action.message ?? "";
        // As the server's `without_arguments`: a bare command has nothing to cut.
        const cut = !editable && message.startsWith("/") && /\s/.test(message);
        return {
          ...step,
          action: {
            ...step.action,
            ...(cut ? { message: message.split(/\s/, 1)[0] ?? "" } : {}),
            arguments_hidden: cut,
          },
        };
      }),
    };
  }

  /** Whether a mode called `name` clashes, `except` itself (S13). */
  #modeNameTaken(
    ownerId: string,
    name: string,
    visibility: ModeVisibility,
    except?: string,
  ): boolean {
    const wanted = name.trim().toLowerCase();
    return this.#modes.some(
      (one) =>
        one.id !== except &&
        one.name.toLowerCase() === wanted &&
        (one.ownerId === ownerId || (visibility === "shared" && one.visibility === "shared")),
    );
  }

  /** A new mode, in the server's order (R3); `twin` is the `/with-commands` route. */
  #createMode(user: User, request: Record<string, unknown>, twin: boolean): Outcome {
    const body = modeBodyRefused(request);
    if (body !== undefined) {
      return body;
    }
    const visibility = request.visibility as ModeVisibility;
    const script = request.script as ModeScriptRequest | undefined;
    if ((visibility === "shared" || script !== undefined) && user.role === "member") {
      return api(403, "forbidden");
    }
    const steps = request.steps as ModeStepRequest[];
    if (holdsUnlisted(steps) && !twin) {
      return api(403, "mode_needs_step_up");
    }
    if (this.#modes.filter((one) => one.ownerId === user.id).length >= 50) {
      return api(409, "conflict");
    }
    const name = String(request.name).trim();
    if (this.#modeNameTaken(user.id, name, visibility)) {
      return api(422, "validation_failed", [
        { path: "name", message: "is already another mode's name" },
      ]);
    }
    const mode: StoredMode = {
      id: `01b00000-0000-7000-8000-${String(this.#next()).padStart(12, "0")}`,
      name,
      visibility,
      ownerId: user.id,
      version: 1,
      created_at: MODE_TIME,
      updated_at: MODE_TIME,
      steps,
      ...(script === undefined ? {} : { script }),
    };
    this.#modes = [mode, ...this.#modes];
    return value(this.#modeResponse(user, mode));
  }

  /** Whether `user` couldn't set `mode`'s new `steps` on a bot that uses it (S17). */
  #blockedByABot(user: User, mode: StoredMode, steps: readonly ModeStepRequest[]): boolean {
    const needed: GrantLevel = holdsUnlisted(steps) ? "manage" : "control";
    return (
      this.#usedByOthers.has(mode.id) ||
      this.#accounts.some((account) => {
        if (account.bot.modeId !== mode.id) {
          return false;
        }
        const level = this.#level(user, account);
        return level !== "manage" && (needed === "manage" || level !== "control");
      })
    );
  }

  /** Mode `target` as an edit leaves it, in the server's order (R3). */
  #updateMode(
    user: User,
    target: string,
    request: Record<string, unknown>,
    twin: boolean,
  ): Outcome {
    const body = modeBodyRefused(request);
    if (body !== undefined) {
      return body;
    }
    const mode = this.#modes.find((one) => one.id === target);
    if (mode === undefined || !this.#seesMode(user, mode)) {
      return api(404, "not_found");
    }
    const visibility = request.visibility as ModeVisibility;
    if (!this.#editsMode(user, mode, mode.visibility) || !this.#editsMode(user, mode, visibility)) {
      return api(403, "forbidden");
    }
    const steps = request.steps as ModeStepRequest[];
    const script = request.script as ModeScriptRequest | undefined;
    if ((script !== undefined || mode.script !== undefined) && user.role === "member") {
      return api(403, "forbidden");
    }
    if (holdsUnlisted(steps) && !twin) {
      return api(403, "mode_needs_step_up");
    }
    const name = String(request.name).trim();
    if (
      name === mode.name &&
      visibility === mode.visibility &&
      JSON.stringify(steps) === JSON.stringify(mode.steps) &&
      JSON.stringify(script) === JSON.stringify(mode.script)
    ) {
      return value(this.#modeResponse(user, mode));
    }
    if (request.version !== mode.version) {
      return api(409, "mode_changed");
    }
    if (mode.ownerId !== null && this.#modeNameTaken(mode.ownerId, name, visibility, mode.id)) {
      return api(422, "validation_failed", [
        { path: "name", message: "is already another mode's name" },
      ]);
    }
    if (this.#blockedByABot(user, mode, steps)) {
      return api(409, "mode_in_use_by_others");
    }
    mode.name = name;
    mode.visibility = visibility;
    mode.steps = steps;
    if (script === undefined) {
      delete mode.script;
    } else {
      mode.script = script;
    }
    mode.version += 1;
    return value(this.#modeResponse(user, mode));
  }

  /** Deletes mode `target`: never one in use, whoever's bot it is (S17). */
  #deleteMode(user: User, target: string): Outcome {
    const mode = this.#modes.find((one) => one.id === target);
    if (mode === undefined || !this.#seesMode(user, mode)) {
      return api(404, "not_found");
    }
    if (!this.#editsMode(user, mode, mode.visibility)) {
      return api(403, "forbidden");
    }
    if (
      this.#usedByOthers.has(mode.id) ||
      this.#accounts.some((account) => account.bot.modeId === mode.id)
    ) {
      return api(409, "mode_in_use");
    }
    this.#modes = this.#modes.filter((one) => one !== mode);
    return value();
  }

  /** Settings for `server`, newest, with `texts` and `formats`: for the long lists and editors (L4). */
  addServerSettings(
    server: string,
    texts: readonly string[],
    formats: readonly string[] = [],
  ): string {
    const settings: Settings = {
      id: id(this.#next()),
      server: keyOf(server),
      texts: [...texts],
      formats: [...formats],
      version: 1,
    };
    this.#settings = [settings, ...this.#settings];
    return settings.id;
  }

  /** `server`'s settings changed by another device: the next edit at its old version is stale. */
  changeServerSettings(server: string): void {
    const settings = this.#settings.find((one) => one.server === keyOf(server));
    if (settings === undefined) {
      throw new Error(`no settings for ${server}`);
    }
    settings.version += 1;
  }

  /** No mode at all, built-in ones included: for the list's empty state (L4). */
  clearModes(): void {
    this.#modes = [];
  }

  /** A scripted mode of `owner`'s, newest, `visibility` as given: for the script's screens (P15.25). */
  addScriptedMode(
    owner: string,
    name: string,
    script: ModeScriptRequest,
    visibility: ModeVisibility = "private",
  ): string {
    const id = this.addMode(owner, name);
    const mode = this.#modes.find((one) => one.id === id);
    if (mode !== undefined) {
      mode.script = script;
      mode.visibility = visibility;
    }
    return id;
  }

  /** A private mode of `owner`'s, newest, with `steps`: for the long lists and editors (L4). */
  addMode(owner: string, name: string, steps: readonly ModeStepRequest[] = []): string {
    const id = `01b00000-0000-7000-8000-${String(this.#next()).padStart(12, "0")}`;
    this.#modes = [
      {
        id,
        name,
        visibility: "private",
        ownerId: this.#user(owner).id,
        version: 1,
        created_at: MODE_TIME,
        updated_at: MODE_TIME,
        steps: [...steps],
      },
      ...this.#modes,
    ];
    return id;
  }

  /** Mode `name` changed by another device (R166): the next edit at its old version is stale. */
  changeMode(name: string, change: { readonly name?: string }): void {
    const mode = this.#modes.find((one) => one.name === name);
    if (mode === undefined) {
      throw new Error(`no mode ${name}`);
    }
    mode.name = change.name ?? mode.name;
    mode.version += 1;
  }

  /** Mode `name` now also runs on another user's bot, one this fake doesn't keep (R166). */
  usedByOthers(name: string): void {
    const mode = this.#modes.find((one) => one.name === name);
    if (mode === undefined) {
      throw new Error(`no mode ${name}`);
    }
    this.#usedByOthers.add(mode.id);
  }

  /** Whether `user` may review `account`: someone above its owner, never its owner. */
  #reviews(user: User, account: Account): boolean {
    const owner = this.#users.find((one) => one.id === account.ownerId);
    if (account.status !== "pending" || owner === undefined || owner.id === user.id) {
      return false;
    }
    return user.role === "owner" || (user.role === "admin" && owner.role === "member");
  }

  #accountResponse(user: User, account: Account): AccountResponse {
    const level = this.#level(user, account) ?? "view";
    const owner = this.#users.find((one) => one.id === account.ownerId);
    return {
      id: account.id,
      name: account.name,
      kind: account.kind,
      edition: account.edition,
      status: account.status,
      ...(account.reason === undefined ? {} : { reason: account.reason }),
      level,
      leavable: account.grants.has(user.id) && !this.#implicitManage(user, account),
      ...(level === "manage" && owner !== undefined
        ? { owner: { id: owner.id, username: owner.username }, linked_at: account.linkedAt }
        : {}),
    };
  }

  /** `account`'s bot as `user` sees it: the address for Control and above. */
  #botResponse(user: User, account: Account): BotResponse {
    const level = this.#level(user, account) ?? "view";
    const bot = account.bot;
    return {
      id: bot.id,
      account: this.#accountResponse(user, account),
      ...(level !== "view" && bot.serverAddress !== undefined
        ? { server_address: bot.serverAddress }
        : {}),
      mode_id: bot.modeId,
      desired_state: bot.desiredState,
      status: bot.status,
      ...(bot.agent !== undefined && user.role !== "member" ? { agent: bot.agent } : {}),
    };
  }

  /**
   * The bot `id` for a write that needs `least`: 404 when `session`'s user can't see it,
   * 403 below `least`; otherwise `then` with its account and the user's level.
   */
  #botWrite(
    session: Session,
    id: unknown,
    least: "control" | "manage",
    then: (account: Account, level: GrantLevel) => Outcome,
  ): Outcome {
    const account = this.#accounts.find((one) => one.bot.id === String(id));
    const level = account === undefined ? null : this.#level(session.user, account);
    if (account === undefined || level === null) {
      return api(404, "not_found");
    }
    const enough = level === "manage" || (least === "control" && level === "control");
    return enough ? then(account, level) : api(403, "forbidden");
  }

  /** `bot` wanted running or stopped: a paused or failed one keeps its state (S51). */
  #want(bot: Bot, running: boolean): void {
    bot.desiredState = running ? "running" : "stopped";
    // Start and stop only write the wish: a bot stays tied to an agent that can't be reached (S125).
    if (bot.status.kind === "unknown") {
      return;
    }
    const { state, reason } = bot.status;
    const resting =
      (state === "paused" || state === "failed") && reason !== undefined ? { state, reason } : {};
    if (!running) {
      bot.status = { kind: "unplaced", why: "stopped", ...resting };
    } else if (bot.serverAddress === undefined) {
      bot.status = { kind: "unplaced", why: "no_server", ...resting };
    } else {
      bot.status = { kind: "awaiting_report", since: this.#now().toISOString() };
    }
  }

  /**
   * A restart, a reset or a resume (S50, S73): sent to a reported bot in the state it needs,
   * cleared for a resting bot that runs nowhere, otherwise the server's 409.
   */
  #command(user: User, account: Account, act: Acts["send_bot_lifecycle"][number]): Outcome {
    const { status } = account.bot;
    const needs = act === "reset" ? "failed" : "paused";
    const answer = (effect: BotCommandResponse["effect"]) =>
      value({ bot: this.#botResponse(user, account), effect } satisfies BotCommandResponse);
    if (act === "restart") {
      const running = ["online", "connecting", "awaiting_session", "backoff"];
      return status.kind === "reported" && running.includes(String(status.state))
        ? answer("sent")
        : api(409, "bot_not_running");
    }
    if (status.state !== needs) {
      return api(409, needs === "failed" ? "bot_not_failed" : "bot_not_paused");
    }
    if (status.kind === "unplaced") {
      account.bot.status = { kind: "unplaced", why: status.why ?? "stopped" };
      return answer("cleared");
    }
    return answer("sent");
  }

  /**
   * A line `user` at `level` has the bot send through `route` (ADR-0020, S4, S5, S8): a
   * command off the allowlist only through `/command` and for Manage (`/chat` points a
   * manager there), an online bot only; then the line is kept and answered with
   * `chatOutcome`.
   */
  #send(
    user: User,
    account: Account,
    level: GrantLevel,
    message: string,
    route: "chat" | "command",
  ): Outcome {
    const line = message.trim();
    if (route === "command" && !line.startsWith("/")) {
      return api(422, "validation_failed", [
        { path: "message", message: "must be a command, starting with /" },
      ]);
    }
    const name = line.split(/\s/u)[0] ?? "";
    if (line.startsWith("/") && !ALLOWLIST.includes(name)) {
      if (level !== "manage") {
        return api(403, "forbidden");
      }
      if (route === "chat") {
        return api(403, "command_needs_step_up");
      }
    }
    const { status } = account.bot;
    if (status.kind !== "reported" || status.state !== "online") {
      return api(409, "bot_not_online");
    }
    const kept: ChatLine = {
      id: this.#nextLine(),
      at: this.#now().toISOString(),
      direction: "out",
      kind: "user",
      text: line,
      truncated: false,
      arguments_hidden: false,
      sent_by: { id: user.id, username: user.username },
      mine: true,
    };
    account.bot.chat.push(kept);
    const answer: ChatSendResponse = {
      request_id: id(this.#next()),
      message_id: kept.id,
      outcome: this.chatOutcome,
    };
    this.lastSend = { request: answer.request_id, line: kept };
    return value(answer);
  }

  /**
   * A page of `account`'s chat as `user` at `level` reads it, newest first, older than
   * `before`: a command a user or a mode sent shows only its name below Manage (S9), and
   * who sent a user's line only to Manage (U3).
   */
  #chatPage(
    user: User,
    account: Account,
    level: GrantLevel,
    before: unknown,
    limit: unknown,
  ): ChatPage {
    const size = typeof limit === "number" ? limit : 50;
    const formats = this.#formatsOf(account.bot.serverAddress);
    const older = [...account.bot.chat]
      .reverse()
      .filter((line) => typeof before !== "number" || line.id < before);
    const items = older.slice(0, size).map((line): ChatLine => {
      const mine = line.sent_by?.id === user.id;
      const { sent_by: sentBy, parsed_sender: _stored, ...read } = line;
      // Read now, from the formats of the bot's server as it is now (ADR-0020, S79, R146).
      const parsed =
        line.kind === "system" && line.sender === undefined
          ? preview(formats, line.text).sender
          : undefined;
      const rest = parsed === undefined ? read : { ...read, parsed_sender: parsed };
      const sent = level === "manage" && sentBy !== undefined ? { sent_by: sentBy } : {};
      const cut =
        level !== "manage" && (line.kind === "user" || line.kind === "mode")
          ? line.text.match(/^(\/\S*)\s+\S/u)?.[1]
          : undefined;
      return cut === undefined
        ? { ...rest, ...sent, mine }
        : { ...rest, ...sent, text: cut, arguments_hidden: true, mine };
    });
    const last = items.at(-1);
    return older.length > size && last !== undefined ? { items, next: last.id } : { items };
  }

  /** The chat formats of `server`'s settings, by its key; none without either. */
  #formatsOf(server: string | undefined): readonly string[] {
    return server === undefined
      ? []
      : (this.#settings.find((one) => one.server === keyOf(server))?.formats ?? []);
  }

  /** The next chat line's ID: a newer line has a greater one. */
  #nextLine(): number {
    this.#lines += 1;
    return this.#lines;
  }

  /**
   * Adds `line` to the chat of the bot of the account named `name`, as its agent would
   * report it; returns the line with its ID, for a spec to push as the `chat` frame.
   */
  addChat(name: string, line: Omit<ChatLine, "id">): ChatLine {
    const account = this.#accounts.find((one) => one.name === name);
    if (account === undefined) {
      throw new Error(`the fake has no account ${name}`);
    }
    const kept: ChatLine = { ...line, id: this.#nextLine() };
    account.bot.chat.push(kept);
    return kept;
  }

  /** Changes the bot of the account named `name`, as its agent's reports or a write would. */
  setBot(name: string, changes: Partial<Omit<Bot, "id">>): void {
    const account = this.#accounts.find((one) => one.name === name);
    if (account === undefined) {
      throw new Error(`the fake has no account ${name}`);
    }
    Object.assign(account.bot, changes);
  }

  /**
   * What became of the live facts of the bot of the account named `name`: the fake answers them from
   * now on, and the event to push into the page says so (`steps.ts`'s `push`).
   */
  tellFacts(name: string, facts: BotFacts): LiveUpdateMessage {
    const account = this.#accounts.find((one) => one.name === name);
    if (account === undefined) {
      throw new Error(`the fake has no account ${name}`);
    }
    const { bot } = account;
    bot.live = { ...bot.live, facts: after(bot.live.facts, facts) };
    return { update: "event", event: { type: "bot_facts", bot_id: bot.id, facts } };
  }

  /** A bot's live view: nobody gets one, as from an agent older than it. */
  #liveView(act: Partial<LiveViewAct>): Outcome {
    switch (act.act) {
      case "open":
        return this.#signedIn(({ user }) => {
          const account = this.#accounts.find((one) => one.bot.id === act.bot_id);
          const level = account === undefined ? null : this.#level(user, account);
          if (level === null) {
            return api(404, "not_found");
          }
          return level === "manage"
            ? value({ news: "refused", why: "agent_too_old" } satisfies LiveViewNews)
            : api(403, "forbidden");
        });
      case "next":
        return value({ news: "ended", why: "closed" } satisfies LiveViewNews);
      default:
        return value({ news: "done" } satisfies LiveViewNews);
    }
  }

  /** What a watch of `bots` answers `user`, as the server judges it (ADR-0063, F6, F8). */
  #watchFacts(user: User, bots: readonly WatchBotRequest[]): Outcome {
    const watched: WatchedBot[] = [];
    let refusedPlace = false;
    for (const { bot_id, parts } of bots) {
      const account = this.#accounts.find((one) => one.bot.id === bot_id);
      const level = account === undefined ? null : this.#level(user, account);
      if (account === undefined || level === null) {
        return api(404, "not_found");
      }
      refusedPlace ||= parts.includes("place") && level !== "manage";
      const { status, facts } = account.bot.live;
      watched.push({ bot_id, status, facts: asked(facts, parts) });
    }
    return refusedPlace
      ? api(403, "forbidden")
      : value({ expires_in: 30, bots: watched } satisfies WatchResponse);
  }

  /** The bot of the account named `name`, as the Owner sees it. */
  bot(name: string): BotResponse {
    const account = this.#accounts.find((one) => one.name === name);
    if (account === undefined) {
      throw new Error(`the fake has no account ${name}`);
    }
    return this.#botResponse(this.#user(OWNER), account);
  }

  /** Removes the account named `name`, and its bot with it. */
  removeAccount(name: string): void {
    const at = this.#accounts.findIndex((one) => one.name === name);
    if (at < 0) {
      throw new Error(`the fake has no account ${name}`);
    }
    this.#accounts.splice(at, 1);
  }

  /** `account`, if `user` may see it, with what they hold on it. */
  #seen(user: User, target: unknown): { account: Account; level: GrantLevel } | null {
    const account = this.#accounts.find((one) => one.id === String(target));
    if (account === undefined) {
      return null;
    }
    const level = this.#level(user, account);
    return level === null ? null : { account, level };
  }

  /** `then` on an account the session's user manages; 404 or 403 otherwise. */
  #managed(session: Session, target: unknown, then: (account: Account) => Outcome): Outcome {
    const seen = this.#seen(session.user, target);
    if (seen === null) {
      return api(404, "not_found");
    }
    return seen.level === "manage" ? then(seen.account) : api(403, "forbidden");
  }

  /** The next flows end as `end` at their second read; `null`: `linked` again. */
  endLinkWith(end: LinkFlowResponse | null): void {
    this.#flowEnd = end;
  }

  /** A new Bedrock link: a 404 for a Member and while the host allows none, one like the other. */
  #startBedrockLink(): Outcome {
    return this.#signedIn((session) =>
      this.#linksBedrock(session.user)
        ? this.#startLink(undefined, "bedrock")
        : api(404, "not_found"),
    );
  }

  #startLink(again: unknown, newEdition: Edition = "java"): Outcome {
    return this.#signedIn((session) => {
      let relinked: string | null = null;
      let edition = newEdition;
      if (again !== undefined) {
        const seen = this.#seen(session.user, again);
        if (seen === null) {
          return api(404, "not_found");
        }
        if (seen.level !== "manage") {
          return api(403, "forbidden");
        }
        edition = seen.account.edition;
        // Who may is asked before whether the host does (ADR-0074, E14).
        if (edition === "bedrock" && session.user.role === "member") {
          return api(403, "forbidden");
        }
        if (seen.account.status === "pending" || seen.account.kind === "offline") {
          return api(409, "conflict");
        }
        if (edition === "bedrock" && this.#bedrock === null) {
          return api(409, "conflict");
        }
        relinked = seen.account.id;
      }
      this.#flow = {
        id: id(this.#next()),
        userId: session.user.id,
        again: relinked,
        edition,
        reads: 0,
      };
      return value({
        flow_id: this.#flow.id,
        user_code: LINK_CODE,
        verification_uri: "https://www.microsoft.com/link",
        expires_at: "2026-10-13T12:15:00.000Z",
      } satisfies LinkStartedResponse);
    });
  }

  /** The flow's state: waiting at its first read, then linked, or the end a spec gave it. */
  #linkStatus(target: unknown): Outcome {
    return this.#signedIn((session) => {
      const flow = this.#flow;
      if (flow === null || flow.id !== String(target) || flow.userId !== session.user.id) {
        return api(404, "not_found");
      }
      flow.reads += 1;
      if (flow.reads === 1) {
        return value({
          status: "waiting",
          expires_at: "2026-10-13T12:15:00.000Z",
        } satisfies LinkFlowResponse);
      }
      if (this.#flowEnd !== null) {
        return value(this.#flowEnd);
      }
      flow.linked ??= this.#commit(session.user, flow);
      return value({
        status: "linked",
        account_id: flow.linked.id,
        account_status: flow.linked.status,
        name: flow.linked.name,
        edition: flow.linked.edition,
      } satisfies LinkFlowResponse);
    });
  }

  /** A flow's commit: a new account, pending unless the Owner linked it, or one linked again. */
  #commit(user: User, { again, edition }: Flow): Account {
    const relinked = this.#accounts.find((one) => one.id === again);
    if (relinked !== undefined) {
      relinked.status = "active";
      delete relinked.reason;
      return relinked;
    }
    const status = user.role === "owner" ? "active" : "pending";
    const name = edition === "bedrock" ? BEDROCK_NAME : undefined;
    return this.#addAccount(user, "microsoft", status, name, edition);
  }

  /** `grant` as `session`'s user lists it: `dormant` for who may review the owner (S90). */
  #asSeen(session: Session, account: Account, grant: GrantResponse): GrantResponse {
    const holder = this.#users.find((one) => one.id === grant.user.id);
    if (session.user.role !== "owner" || account.ownerId === session.user.id || !holder) {
      return grant;
    }
    return { ...grant, dormant: this.#implicitManage(holder, account) };
  }

  #grantsOf(account: Account): GrantResponse[] {
    return [...account.grants.entries()].map(([userId, grant]) => {
      const user = this.#users.find((one) => one.id === userId);
      const by = this.#users.find((one) => one.id === grant.by);
      return {
        user: { id: userId, username: user?.username ?? "" },
        level: grant.level,
        granted_by: { id: grant.by, username: by?.username ?? "" },
        granted_at: "2026-10-13T12:30:00.000Z",
      };
    });
  }

  /** Who could be given a grant on `account`, by the start of their name: at most 8, in order. */
  #candidates(caller: User, account: Account, q: string): string[] {
    const start = q.toLowerCase();
    return this.#users
      .filter(
        (user) =>
          user.username.startsWith(start) &&
          !user.disabled &&
          user.id !== caller.id &&
          !this.#implicitManage(user, account) &&
          !account.grants.has(user.id),
      )
      .map((user) => user.username)
      .sort()
      .slice(0, 8);
  }

  #createGrant(target: unknown, request: Record<string, unknown>): Outcome {
    return this.#signedIn((session) =>
      this.#managed(session, target, (account) => {
        const grantee = this.#users.find(
          (one) => one.username === String(request.username) && !one.disabled,
        );
        if (grantee === undefined || this.#level(grantee, account) === "manage") {
          return api(422, "validation_failed", [{ path: "username", message: UNGRANTABLE }]);
        }
        if (
          account.grants.has(grantee.id) ||
          account.status === "pending" ||
          account.edition === "bedrock"
        ) {
          return api(409, "conflict");
        }
        const level = String(request.level) as GrantLevel;
        account.grants.set(grantee.id, { level, by: session.user.id });
        return value(this.#grantsOf(account).find((grant) => grant.user.id === grantee.id));
      }),
    );
  }

  #changeGrant(target: unknown, user: unknown, request: Record<string, unknown>): Outcome {
    return this.#signedIn((session) =>
      this.#managed(session, target, (account) => {
        if (String(user) === session.user.id) {
          return api(403, "forbidden");
        }
        const grant = account.grants.get(String(user));
        if (grant === undefined) {
          return api(404, "not_found");
        }
        const level = String(request.level) as GrantLevel;
        if (account.edition === "bedrock" && LEVELS.indexOf(level) > LEVELS.indexOf(grant.level)) {
          return api(409, "conflict");
        }
        grant.level = level;
        return value(this.#grantsOf(account).find((one) => one.user.id === String(user)));
      }),
    );
  }

  #review(target: unknown, approve: boolean): Outcome {
    return this.#signedIn((session) => {
      const seen = this.#seen(session.user, target);
      if (seen === null) {
        return api(404, "not_found");
      }
      if (seen.account.status !== "pending") {
        return api(409, "conflict");
      }
      if (!this.#reviews(session.user, seen.account)) {
        return api(403, "forbidden");
      }
      if (!approve) {
        this.#accounts.splice(this.#accounts.indexOf(seen.account), 1);
        return value();
      }
      seen.account.status = "active";
      return value(this.#accountResponse(session.user, seen.account));
    });
  }

  #accountCommand(command: Command, args: Record<string, unknown>): Outcome {
    const request = (args.request ?? {}) as Record<string, unknown>;
    switch (command) {
      case "start_link":
        return this.#startLink(undefined);
      case "start_bedrock_link":
        return this.#startBedrockLink();
      case "relink_account":
        return this.#startLink(args.id);
      case "link_status":
        return this.#linkStatus(args.id);
      case "set_window_theme":
        return value();
      case "check_update":
        return typeof this.#update === "string" ? refused(this.#update) : value(this.#update);
      case "install_update":
        return this.#install === null ? value() : refused(this.#install);
      case "app_version":
        return value({ version: "0.1.0" });
      case "check_script":
        return value(checkedScript(String(request.source ?? "")));
      case "convert_to_script":
        return value(convertedSteps(request.steps));
      // A PC whose person doesn't want them, until a screen's own specs need more.
      case "textures":
      case "change_textures":
        return value({
          minecraft: "26.4.1",
          download_bytes: 42629497,
          now: { state: "declined" },
        } satisfies TexturesStatus);
      // Its answer is bytes, which this fake's JSON can't carry.
      case "texture_pack":
        return refused("interrupted");
      case "open_verification_link":
        if (this.#flow === null) {
          return refused("no_verification_link");
        }
        this.#opened += 1;
        return value();
      case "create_offline_account":
        return this.#signedIn((session) => {
          const account = this.#addAccount(session.user, "offline", "active", String(request.name));
          return value({
            id: account.id,
            name: account.name,
            kind: "offline",
            edition: "java",
            status: "active",
          } satisfies CreatedOfflineAccountResponse);
        });
      case "accounts":
        return this.#signedIn((session) =>
          value({
            items: [...this.#accounts]
              .reverse()
              .filter((account) => this.#level(session.user, account) !== null)
              .map((account) => this.#accountResponse(session.user, account)),
          } satisfies AccountPage),
        );
      case "accounts_awaiting_approval":
        return this.#signedIn((session) =>
          value({
            items: this.#accounts
              .filter((account) => this.#reviews(session.user, account))
              .map((account) => this.#accountResponse(session.user, account)),
          } satisfies AccountPage),
        );
      case "account":
        return this.#signedIn((session) => {
          const seen = this.#seen(session.user, args.id);
          return seen === null
            ? api(404, "not_found")
            : value(this.#accountResponse(session.user, seen.account));
        });
      case "delete_account":
        return this.#signedIn((session) =>
          this.#managed(session, args.id, (account) => {
            this.#accounts.splice(this.#accounts.indexOf(account), 1);
            return value();
          }),
        );
      case "bots":
        return this.#signedIn((session) =>
          value({
            items: [...this.#accounts]
              .reverse()
              .filter((account) => this.#level(session.user, account) !== null)
              .map((account) => this.#botResponse(session.user, account)),
          } satisfies BotPage),
        );
      case "bot":
        return this.#signedIn((session) => {
          const account = this.#accounts.find((one) => one.bot.id === String(args.id));
          return account === undefined || this.#level(session.user, account) === null
            ? api(404, "not_found")
            : value(this.#botResponse(session.user, account));
        });
      case "modes":
        return this.#signedIn((session) =>
          value({
            items: this.#modes
              .filter((mode) => this.#seesMode(session.user, mode))
              .map((mode) => this.#modeResponse(session.user, mode)),
          } satisfies ModePage),
        );
      case "create_mode":
        return this.#signedIn((session) => this.#createMode(session.user, request, false));
      case "create_mode_with_commands":
        return this.#signedIn((session) => this.#createMode(session.user, request, true));
      case "update_mode":
        return this.#signedIn((session) =>
          this.#updateMode(session.user, String(args.id), request, false),
        );
      case "update_mode_with_commands":
        return this.#signedIn((session) =>
          this.#updateMode(session.user, String(args.id), request, true),
        );
      case "delete_mode":
        return this.#signedIn((session) => this.#deleteMode(session.user, String(args.id)));
      case "patch_bot":
        return this.#signedIn((session) =>
          this.#botWrite(session, args.id, "manage", (account) => {
            const address = String(request.server_address);
            if (account.edition === "bedrock" && !this.#bedrock?.includes(address)) {
              return api(422, "validation_failed", [
                { path: "server_address", message: UNLISTED_SERVER },
              ]);
            }
            account.bot.serverAddress = address;
            return value(this.#botResponse(session.user, account));
          }),
        );
      case "set_bot_mode":
        return this.#signedIn((session) =>
          this.#botWrite(session, args.id, "control", (account, level) => {
            const mode = this.#modes.find((one) => one.id === String(request.mode_id));
            if (mode === undefined || !this.#seesMode(session.user, mode)) {
              return api(422, "validation_failed", [
                { path: "mode_id", message: "isn't a mode you can use" },
              ]);
            }
            if (holdsUnlisted(mode.steps) && level !== "manage") {
              return api(403, "forbidden");
            }
            account.bot.modeId = mode.id;
            return value(this.#botResponse(session.user, account));
          }),
        );
      case "set_bot_running": {
        const act = ACTS.set_bot_running.find((word) => word === args.act);
        return act === undefined
          ? refused("ipc")
          : this.#signedIn((session) =>
              this.#botWrite(session, args.id, "control", (account) => {
                this.#want(account.bot, act === "start");
                return value(this.#botResponse(session.user, account));
              }),
            );
      }
      case "send_bot_lifecycle": {
        const act = ACTS.send_bot_lifecycle.find((word) => word === args.act);
        return act === undefined
          ? refused("ipc")
          : this.#signedIn((session) =>
              this.#botWrite(session, args.id, "control", (account) =>
                this.#command(session.user, account, act),
              ),
            );
      }
      case "bot_chat":
        return this.#signedIn((session) => {
          const account = this.#accounts.find((one) => one.bot.id === String(args.id));
          const level = account === undefined ? null : this.#level(session.user, account);
          return account === undefined || level === null
            ? api(404, "not_found")
            : value(this.#chatPage(session.user, account, level, args.before, args.limit));
        });
      case "bot_screen":
        return this.#signedIn((session) => {
          const account = this.#accounts.find((one) => one.bot.id === String(args.id));
          if (account === undefined || this.#level(session.user, account) === null) {
            return api(404, "not_found");
          }
          const { status } = account.bot;
          const online = status.kind === "reported" && status.state === "online";
          return value(online ? AUCTION_HOUSE : { kind: "offline" });
        });
      case "send_chat":
        return this.#signedIn((session) =>
          this.#botWrite(session, args.id, "control", (account, level) =>
            this.#send(session.user, account, level, String(request.message), "chat"),
          ),
        );
      case "send_command":
        return this.#signedIn((session) =>
          this.#botWrite(session, args.id, "control", (account, level) =>
            this.#send(session.user, account, level, String(request.message), "command"),
          ),
        );
      case "approve_account":
        return this.#review(args.id, true);
      case "refuse_account":
        return this.#review(args.id, false);
      case "account_grants":
        return this.#signedIn((session) =>
          this.#managed(session, args.id, (account) =>
            value({
              items: this.#grantsOf(account).map((grant) => this.#asSeen(session, account, grant)),
            } satisfies GrantPage),
          ),
        );
      case "grant_candidates":
        return this.#signedIn((session) =>
          this.#managed(session, args.id, (account) =>
            account.status === "pending"
              ? api(409, "conflict")
              : value({ usernames: this.#candidates(session.user, account, String(args.q)) }),
          ),
        );
      case "create_grant":
        return this.#createGrant(args.id, request);
      case "change_grant":
        return this.#changeGrant(args.id, args.user, request);
      case "revoke_grant":
        return this.#signedIn((session) =>
          this.#managed(session, args.id, (account) =>
            account.grants.delete(String(args.user)) ? value() : api(404, "not_found"),
          ),
        );
      default:
        throw new Error(`the fake doesn't know ${command}`);
    }
  }
}
