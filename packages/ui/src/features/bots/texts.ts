// The bot screens' texts (Plan.md P11.9; ADR-0020's texts table, U35–U38): what a bot's
// state, its reasons and its last disconnect read as. Every value comes from an `Open<…>`,
// so each switch has a default branch that shows a value this version doesn't know as it
// came. A kick's message is a Minecraft server's text: shown as plain text, as it came.

import { HOTBAR } from "../../api/liveFacts";
import type { Entry, Notice } from "../../api/liveRecord";
import type { Tone } from "../../components/StatusLine";
import type { AccountRestriction } from "../../generated/AccountRestriction";
import type { AgentStatus } from "../../generated/AgentStatus";
import type { BotAgent } from "../../generated/BotAgent";
import type { BotResponse } from "../../generated/BotResponse";
import type { BotStateKind } from "../../generated/BotStateKind";
import type { BotStateReason } from "../../generated/BotStateReason";
import type { BotStatus } from "../../generated/BotStatus";
import type { ConnectFailure } from "../../generated/ConnectFailure";
import type { LastDisconnect } from "../../generated/LastDisconnect";
import type { ModeResponse } from "../../generated/ModeResponse";
import type { ScriptLogKind } from "../../generated/ScriptLogKind";
import type { SessionServerFailure } from "../../generated/SessionServerFailure";
import type { UnplacedReason } from "../../generated/UnplacedReason";
import { formatDuration } from "../../lib/duration";
import { BEDROCK_NOT_YET } from "../../lib/edition";
import { formatClock, formatClockSeconds, formatDate, sameDay } from "../../lib/time";
import { readsSlots } from "./sight";

/** Home's heading. */
export const BOTS_HEADING = "Bots";
/** Home without a bot, and its one next step. */
export const NO_BOTS = "No bots.";
export const LINK_AN_ACCOUNT = "Link an account";
/** Home while the bots load. */
export const LOADING_BOTS = "Loading bots…";
/** A bot's screen while it loads. */
export const LOADING_BOT = "Loading bot…";
/** A bot's screen when its read answers 404. */
export const BOT_NOT_FOUND = "Bot not found or not available to you.";
/** A bot's mode the viewer can't see: another user's private mode (S68). */
export const HIDDEN_MODE = "Hidden mode";
/** A mode's name while the modes load. */
export const MODE_LOADING = "…";
/** A mode's name when the modes couldn't be read. */
export const MODE_FAILED = "Couldn't load mode";

/**
 * A kick whose text the bot couldn't read (ADR-0062): how its last session ended, and, after three in
 * a row, why it failed.
 */
const KICK_UNREAD = "Kicked, the reason couldn't be read";

/**
 * A server that bans the accounts that play through a translator (ADR-0082): why the bot failed and how
 * its last session ended. The bot was never there, so this says nothing of a kick.
 */
const SERVER_BANS_TRANSLATORS =
  "This server is known to ban accounts that play the way a Bedrock bot does, so the bot didn't join.";

/** The facts' labels, on the cards and on a bot's screen. */
export const LABEL = {
  server: "Server",
  mode: "Mode",
  stateSince: "State since",
  uptime: "Uptime",
  attempt: "Reconnect attempt",
  reason: "Reason",
  lastDisconnect: "Last disconnect",
  agent: "Agent",
  notRunning: "Not running",
  waitingAgent: "Waiting for agent",
  waitingRelease: "Waiting for release",
  paused: "Paused",
  failed: "Failed",
} as const;

/** Home when the bots couldn't be read. */
export function botsFailed(why: string): string {
  return `Couldn't load bots: ${why}`;
}

/** A card's link, named for a screen reader. */
export function openBot(name: string): string {
  return `Open ${name}`;
}

/** When an unreachable agent was last seen: at a time today, on a date before today. */
export function agentLastSeen(iso: string, now: number): string {
  return sameDay(iso, now)
    ? `Agent last seen at ${formatClock(iso)}.`
    : `Agent last seen on ${formatDate(iso)} at ${formatClock(iso)}.`;
}

/** A bot's state as its status line shows it. */
export interface StateLine {
  readonly text: string;
  readonly tone: Tone;
}

/**
 * `bot`'s state: what its agent reported, the state a paused or failed bot rests in, Starting
 * while its agent hasn't reported it yet; Agent offline while its agent can't be reached; Stopped
 * or Not running while it isn't placed. A state this app doesn't know shows as the server sent it,
 * neutral.
 */
export function stateLine(bot: Pick<BotResponse, "status" | "desired_state">): StateLine {
  const { status } = bot;
  switch (status.kind) {
    case "reported":
      return reportedLine(status.state);
    case "awaiting_report":
      return { text: "Starting", tone: "info" };
    case "unknown":
      return { text: "Agent offline", tone: "neutral" };
    case "unplaced":
      if (status.state === "paused" || status.state === "failed") {
        return reportedLine(status.state);
      }
      return bot.desired_state === "stopped"
        ? { text: "Stopped", tone: "neutral" }
        : { text: "Not running", tone: "neutral" };
    default:
      return { text: String(status.kind), tone: "neutral" };
  }
}

/** A reported state's line. */
function reportedLine(state: BotStateKind | undefined): StateLine {
  switch (state) {
    case "online":
      return { text: "Online", tone: "success" };
    case "connecting":
      return { text: "Connecting", tone: "info" };
    case "awaiting_session":
      return { text: "Signing in", tone: "info" };
    case "backoff":
      return { text: "Reconnecting", tone: "info" };
    case "stopping":
      return { text: "Stopping", tone: "info" };
    case "stopped":
      return { text: "Stopped", tone: "neutral" };
    case "paused":
      return { text: "Paused", tone: "warning" };
    case "failed":
      return { text: "Failed", tone: "destructive" };
    default:
      return { text: String(state), tone: "neutral" };
  }
}

/** Why a paused or failed bot rests. */
export function stateReasonText(reason: BotStateReason): string {
  switch (reason) {
    case "duplicate_login":
      return "Someone logged in with its account";
    case "banned":
      return "Banned from this server";
    case "not_whitelisted":
      return "Not on this server's whitelist";
    case "wrong_version":
      return "Server runs another Minecraft version";
    case "account_banned":
      return "Minecraft account banned";
    case "multiplayer_disabled":
      return "Multiplayer off for its account";
    case "auth":
      return "Microsoft refused sign-in: link the account again";
    case "session_denied":
      return "Session refused: link the account again, then Reset";
    case "crash_loop":
      return "Crash loop";
    case "kick_unread":
      return KICK_UNREAD;
    case "connection_hung":
      return "Stopped responding several times within an hour: Reset to try again";
    case "kicked":
      return "Kicked by the server: Reset to try again";
    case "server_bans_translators":
      return SERVER_BANS_TRANSLATORS;
    default:
      return String(reason);
  }
}

/** Why a bot that should run isn't placed. */
export function unplacedText(why: UnplacedReason): string {
  switch (why) {
    case "no_server":
      return "No server set";
    case "owner_disabled":
      return "Owner's login disabled";
    case "pending":
      return "Account waits for approval";
    case "reauth_required":
      return "Account must be linked again";
    case "refused":
      return "Account link refused";
    case "offline_not_allowed":
      return "Offline accounts not allowed";
    case "awaiting_agent":
      return "No agent with room yet";
    case "agent_too_old":
      return "Waiting for an updated agent";
    case "no_translator":
      return "No agent with a Bedrock translator";
    case "bedrock_not_allowed":
      return "Bedrock accounts not allowed";
    case "owner_not_admin":
      return "Its owner isn't an Admin any more";
    case "server_not_listed":
      return "Server not on the host's Bedrock list";
    case "stopped":
      return "Stopped";
    default:
      return String(why);
  }
}

/** Why a paused or failed bot rests, wherever its state rests; null for any other state. */
export function restingText(status: BotStatus): string | null {
  return (status.state === "paused" || status.state === "failed") && status.reason !== undefined
    ? stateReasonText(status.reason)
    : null;
}

/** Why a bot that should run isn't placed; never that it's wanted stopped: its badge says so. */
export function notRunningText(status: BotStatus): string | null {
  return status.kind === "unplaced" && status.why !== undefined && status.why !== "stopped"
    ? unplacedText(status.why)
    : null;
}

/**
 * Why a bot tied to an agent that can't be reached waits, as a fact (S125). It's chosen by what the
 * server sent: `agent` reaches only Admins and the Owner, so a Member learns nothing about the agent's
 * health. An agent that's disabled or expired can't return: enrolling mints a new agent, so its bots
 * wait for a release. A bot with a last known state keeps running on an unreachable agent, so this
 * never says it doesn't run.
 */
export function waitingText(agent: AgentStatus | undefined): {
  readonly term: string;
  readonly value: string;
} {
  switch (agent) {
    case undefined:
      return { term: LABEL.waitingAgent, value: TIED_ASK_ADMIN };
    case "expired":
      return { term: LABEL.waitingRelease, value: "Agent certificate expired." };
    case "disabled":
      return { term: LABEL.waitingRelease, value: "Agent disabled." };
    default:
      return { term: LABEL.waitingAgent, value: "Tied until it returns or is released." };
  }
}

/** A Member's reason to turn to an admin, who alone sees the agents (S125). */
const TIED_ASK_ADMIN = "Tied until it returns or an admin releases it.";

/** The way to the agents, for whoever the server names a bot's agent to (S125). */
export const AGENTS_LINK = "Agents";

/** How a bot's last session ended. */
export function disconnectText(last: LastDisconnect): string {
  switch (last.kind) {
    case "kicked":
      // A kick without a text, which is also what a Member reads of a bot its
      // server sent elsewhere.
      if (last.message !== undefined && last.message !== "") {
        return `Kicked: ${last.message}`;
      }
      return last.key === undefined ? "Kicked" : `Kicked (${last.key})`;
    case "connection_closed":
      return "Connection closed";
    case "connect_failed":
      return connectFailedText(last.connect_failure);
    case "auth_rejected":
      return "Server refused sign-in";
    case "account_restricted":
      return last.restriction === undefined
        ? "Account restricted"
        : `Account restricted: ${restrictionText(last.restriction)}`;
    case "session_server_failed":
      return sessionServerText(last.session_server_failure);
    case "session_crashed":
      return "Session crashed";
    case "watchdog_timeout":
      return "Stopped responding";
    case "liveness_timeout":
      return "Server stopped answering";
    case "respawn_failed":
      return "Couldn't respawn";
    case "kick_unread":
      return KICK_UNREAD;
    case "transferred":
      return last.transferred_to === undefined
        ? "Sent to another server"
        : `Sent to another server: ${last.transferred_to}`;
    case "server_bans_translators":
      return SERVER_BANS_TRANSLATORS;
    default:
      return String(last.kind);
  }
}

/** A connect that failed, and why. */
function connectFailedText(failure: ConnectFailure | undefined): string {
  switch (failure) {
    case undefined:
      return "Couldn't connect";
    case "blocked":
      return "Blocked by its agent. Ask whoever runs it to allow this address.";
    case "refused":
      return "Couldn't connect: connection refused";
    case "timed_out":
      return "Couldn't connect: timed out";
    case "unresolvable":
      return "Couldn't connect: address not found";
    case "host_unavailable":
      return "Couldn't connect: host unreachable";
    case "translator_unavailable":
      return "Couldn't connect: the translator on the bot's machine isn't ready.";
    case "other":
      return "Couldn't connect: network error";
    default:
      return `Couldn't connect: ${String(failure)}`;
  }
}

/** How an account is restricted. */
function restrictionText(restriction: AccountRestriction): string {
  switch (restriction) {
    case "banned":
      return "banned";
    case "multiplayer_disabled":
      return "multiplayer turned off";
    default:
      return String(restriction);
  }
}

/** How Minecraft session server failed. */
function sessionServerText(failure: SessionServerFailure | undefined): string {
  switch (failure) {
    case "unreachable":
      return "Minecraft session server unreachable";
    case "rate_limited":
      return "Minecraft session server rate-limited";
    case "timed_out":
      return "Minecraft session server timed out";
    case "unexpected":
      return "Minecraft session server unexpected answer";
    case undefined:
      return "Minecraft session server failed";
    default:
      return `Minecraft session server failed (${String(failure)})`;
  }
}

/** A mode's name, a built-in one marked as such. */
export function modeName(mode: ModeResponse): string {
  return mode.ownership === "built_in" ? `${mode.name} (built in)` : mode.name;
}

/** A bot's agent, for Admins and the Owner. */
export function agentText(agent: BotAgent): string {
  return `${agent.name} · ${agentStatusText(agent.status)}`;
}

/** An agent's status. */
function agentStatusText(status: AgentStatus): string {
  switch (status) {
    case "online":
      return "online";
    case "offline":
      return "offline";
    case "expired":
      return "certificate expired";
    case "disabled":
      return "disabled";
    default:
      return String(status);
  }
}

/** The controls' labels (U38). */
export const CONTROL = {
  start: "Start",
  stop: "Stop",
  restart: "Restart",
  resume: "Resume",
  reset: "Reset",
} as const;
/** A card's button, as a screen reader names it among the others (U88, S124). */
export function cardControlName(control: string, name: string): string {
  return `${control} ${name}`;
}
/** After a start or a stop that its bot's agent can't be told of yet (S125). */
export const SAVED_NOTE = "Saved. Agent unreachable, so nothing changes yet.";
/** After a call its bot's agent was sent (S73). */
export const SENT_NOTE = "Sent. Waiting for its agent.";
/** Where the controls would be, for a viewer whose level allows none (U38). */
export const VIEW_ONLY = "View only.";

/** Settings (U40, U41, S68, S69). */
export const SETTINGS = {
  heading: "Settings",
  mode: "Mode",
  switching: "Switching…",
  modeForbidden: "That mode needs Manage.",
  server: "Server",
  change: "Change",
  set: "Set",
  notSet: "Not set",
  address: "Server address",
  addressHint: "Host or host:port, e.g. play.example.com",
  save: "Save",
  cancel: "Cancel",
} as const;

/** The timeline (U46). */
export const TIMELINE = {
  heading: "Timeline",
  note: "Since sign-in, while the app is open.",
  empty: "Nothing yet.",
} as const;
/** The chat console and its send box (U43–U45, S7, S9, S70; H3's texts). */
export const CHAT = {
  heading: "Chat",
  older: "Show older",
  noOlder: "No older lines.",
  empty: "No chat.",
  loading: "Loading chat…",
  server: "Server",
  you: "You",
  aUser: "a user",
  modeTag: "mode",
  /** The `title` and screen-reader label of a name a chat format read (U55). */
  parsedMark: "Read by a chat format. Minecraft doesn't check this name.",
  argumentsHidden: "(arguments hidden)",
  cutShort: "(cut short)",
  pending: "pending",
  sent: "sent",
  notSent: "not sent",
  placeholder: "Message or /command",
  send: "Send",
  sending: "Sending…",
} as const;

/** The chat's history that couldn't be read. */
export function chatFailed(why: string): string {
  return `Couldn't load chat: ${why}`;
}

/** An older page of the chat that couldn't be read. */
export function olderFailed(why: string): string {
  return `Couldn't load older lines: ${why}`;
}

/** A notice's way to its bot's screen. */
export const OPEN = "Open";
/** A bot the app never saw, where a notice names it. */
export const UNKNOWN_BOT = "A bot";

/**
 * A timeline entry's text, the modes named by `modeNamed` (U46, R111): a status as its badge,
 * with why it doesn't run and a new last disconnect after it.
 */
export function entryText(entry: Entry, modeNamed: (id: string) => string): string {
  switch (entry.kind) {
    case "status": {
      const { status } = entry;
      const last = entry.newDisconnect ? status.last_disconnect : undefined;
      return [
        stateLine({ status, desired_state: entry.desired }).text,
        notRunningText(status),
        restingText(status),
        last === undefined ? null : disconnectText(last),
      ]
        .filter((part) => part !== null)
        .join(" · ");
    }
    case "died":
      return entry.count === 1
        ? "Died"
        : `Died ${entry.count}×, last at ${formatClockSeconds(entry.at)}`;
    case "alert":
      return `${entry.state === "failed" ? "Failed" : "Paused"}: ${stateReasonText(entry.reason)}`;
    case "mode":
      return `Mode: ${modeNamed(entry.from)} to ${modeNamed(entry.to)}`;
    case "desired":
      return entry.desired === "stopped" ? "Stop requested" : "Start requested";
    default: {
      const unknown: never = entry;
      return String(unknown);
    }
  }
}

/** A gap's text: how long live updates were down. */
export function gapText(downMs: number): string {
  return `Live updates down for ${formatDuration(downMs)}. Events may be missing.`;
}

/** A reason inside a sentence: its first letter lowered, but for a name (R213). */
function inLine(reason: string): string {
  return /^(?:Microsoft|Minecraft|Xbox)/.test(reason)
    ? reason
    : `${reason.charAt(0).toLowerCase()}${reason.slice(1)}`;
}

/** A notice's toast, as the event happens. */
export function noticeToast(notice: Notice): string {
  return notice.kind === "died" ? `${nameOf(notice)} died.` : noticeLine(notice);
}

/** A notice's line on Home, until it's dismissed or its bot's screen opened. */
export function noticeLine(notice: Notice): string {
  const name = nameOf(notice);
  switch (notice.kind) {
    case "died":
      return notice.count === 1
        ? `${name} died at ${formatClock(notice.at)}.`
        : `${name} died ${notice.count} times, last at ${formatClock(notice.at)}.`;
    case "paused":
      return `${name} paused: ${inLine(stateReasonText(notice.reason))}.`;
    case "failed":
      return `${name} failed: ${inLine(stateReasonText(notice.reason))}.`;
    case "blocked":
      return `${name} blocked: its agent refuses this address.`;
    case "respawn":
      return `${name} couldn't respawn and left. Reconnects by itself.`;
    default: {
      const unknown: never = notice;
      return String(unknown);
    }
  }
}

/** The bot a notice names, or "A bot" for one never seen. */
function nameOf(notice: Notice): string {
  return notice.name ?? UNKNOWN_BOT;
}

// --- A bot's script (Plan.md P15.26; ADR-0036, D13; ADR-0044, E9, E10; ADR-0045) --------------

/** Under a bot whose every live agent is too old for its scripted mode (ADR-0036, D13). */
const AGENT_TOO_OLD =
  "Its mode is a script, and every agent online runs a version too old for it. Update an agent.";
/** What each script API level above 1 brought, as the bot page names it (P16.15, P17.25). */
const LEVEL_BROUGHT: Readonly<Record<number, string>> = {
  2: "screens, signs, the clock or the bot's name",
  3: "a batch of shift-clicks",
};
/**
 * What a bot says while every agent online is too old for its mode at script API level `level`:
 * above level 1 it names the mode's level, which only agents of the release that brought it or a
 * newer one run, and what that level brought when this app knows it (a newer server may stamp a
 * level this app doesn't).
 */
export function agentTooOld(level: number): string {
  if (level < 2) {
    return AGENT_TOO_OLD;
  }
  const brought = LEVEL_BROUGHT[level];
  const what = brought === undefined ? "" : ` (${brought})`;
  return `Its mode uses script API level ${level}${what}, and every agent online runs a version from before it. Update an agent.`;
}
/**
 * Under a Bedrock bot that no agent runs, whatever it waits for, a stopped one too: whoever reads only
 * the reason would turn a translator on or list a server, and the bot would wait as before.
 */
export const BEDROCK_BOT_NOT_YET = `${BEDROCK_NOT_YET} There's nothing to do until then.`;
/** The script's card. */
export const SCRIPT_HEADING = "Script";
/** Before its script said anything: nothing of it is stored, only the live events carry it. */
export const SCRIPT_NO_STATUS = "No word from its script since the app connected.";
/** Where the script stands. */
export const SCRIPT_STATE_TEXT = {
  running: "Running",
  stopped: "Stopped",
  refused: "Refused by its agent",
  crashed: "Crashed: the agent stopped it",
} as const;
/** What stopped or refused it. */
export const SCRIPT_PROBLEM_TEXT = {
  compile: "Not a program its agent takes",
  error: "An error of the script's",
  misuse: "A wrong use of the API",
  limit: "Over a limit",
  state: "Its state broke its rules",
} as const;
/** The hook that ran when it stopped. */
export function inHook(hook: string): string {
  return `In ${hook}`;
}
/** Where in the script. */
export function scriptPlace(line: number, column: number | undefined): string {
  return column === undefined ? `Line ${line}` : `Line ${line}, column ${column}`;
}
/** The link to the place in the mode's script. */
export const SHOW_IN_SCRIPT = "Show in the script";
/** Its log. */
export const SCRIPT_LOG_HEADING = "Log";
export const SCRIPT_LOG_EMPTY = "Nothing logged since the app connected.";
/** What a log line is about; a click's says its fate itself (P16.16). */
export const SCRIPT_LOG_KIND_TEXT = {
  line: "Log",
  sent: "Sent",
  not_sent: "Not sent",
  window_opened: "Waiting for a reply",
  window_expired: "No reply came",
  window_dropped: "Stopped waiting",
  matched: "Read",
  refused: "Refused",
  stop_failed: "on_stop failed",
  click: "Click",
} as const satisfies Record<ScriptLogKind, string>;

// --- What a bot sees (Plan.md P16.20; ADR-0036, M14) ------------------------------------------

/** The card that shows what a bot sees. */
export const SIGHT_HEADING = "What it sees";
/** Under its heading: when its agent is asked, and whose texts it shows. */
export const SIGHT_NOTE =
  "Its agent is asked when you press Look: the screen the bot has open, or its own inventory. Every name and line is the Minecraft server's, shown as plain text.";
/** The button before the first look, and after it. */
export const SIGHT_LOOK = "Look";
export const SIGHT_LOOK_AGAIN = "Look again";
/** While its agent is asked. */
export const SIGHT_ASKING = "Asking its agent…";
/**
 * Why it can't be said what the bot sees. An agent shows it from script API level 2 on, and the
 * text names that level, never a release, so it stays true as releases come (P17.25).
 */
export const SIGHT_UNSEEN = {
  offline: "It isn't in a world, so there's nothing to see.",
  agent_too_old:
    "Its agent runs a version from before script API level 2, which can't show what a bot sees. Update the agent.",
  no_answer: "Its agent didn't answer within 5 seconds. Try again.",
} as const;
/** An answer this version doesn't know. */
export function sightUnknown(kind: string): string {
  return `The server answered with something this app doesn't know (${kind}). Update the app.`;
}
/** A screen's kind and grid, as a script reads them; a jukebox's or a lectern's slots
 * aren't read, so its lists are empty though its slots may not be (P17.16, P17.20). */
export function screenKindLine(kind: string, rows?: number, columns?: number): string {
  const line =
    rows === undefined || columns === undefined
      ? `menu.kind ${kind}`
      : `menu.kind ${kind} · ${rows} ${rows === 1 ? "row" : "rows"} of ${columns}`;
  return readsSlots(kind) ? line : `${line} · its slots aren't read`;
}
/** The lists of slots. */
export const SIGHT_OWN = "Its slots (menu.slots)";
export const SIGHT_PLAYER = "The bot's slots in it (menu.player)";
export const SIGHT_INVENTORY = "No screen open: its own inventory (inventory.slots)";
/** The item on the cursor. */
export const SIGHT_CURSOR = "On the cursor";
/** A sign editor that waits for the script's answer. */
export function sightSign(x: number, y: number, z: number, front: boolean): string {
  return `A sign editor waits for its answer: the sign at ${x} ${y} ${z}, its ${front ? "front" : "back"} (on_sign_open).`;
}
/** A slot, as a script names it; `at` when `menu.at(row, column)` names it too. */
export function slotPlace(index: number, row?: number, column?: number, at = false): string {
  if (row === undefined || column === undefined) {
    return `Slot ${index}`;
  }
  const place = `Slot ${index} · row ${row}, column ${column}`;
  return at ? `${place} · menu.at(${row}, ${column})` : place;
}
/** The empty slots, as ranges of numbers. */
export function emptySlots(ranges: string): string {
  return `Empty: ${ranges}`;
}
/** A list of slots with nothing in them. */
export const ALL_EMPTY = "All empty.";
/** A list of slots a script doesn't read: a jukebox's or a lectern's, empty though its slots may
 * not be (P17.16, P17.20). The kind line above it names the screen. */
export const SLOTS_UNREAD = "Not read on this screen.";
/** An item's identifier and count. */
export function itemLine(id: string, count: number): string {
  return `${id} × ${count}`;
}
/** A potion's kind. */
export function potionLine(potion: string): string {
  return `Potion: ${potion}`;
}
/** Enchantments, each with its level. */
export function enchantmentsLine(
  stored: boolean,
  enchantments: readonly { readonly id: string; readonly level: number }[],
): string {
  const list = enchantments.map(({ id, level }) => `${id} ${level}`).join(", ");
  return `${stored ? "Stored enchantments" : "Enchantments"}: ${list}`;
}
/** The uses an item that wears has left, of the `max` it has when new where that's known and more. */
export function usesLeft(uses: number, max?: number): string {
  if (max !== undefined && max >= uses) {
    return `${uses} of ${max} uses left`;
  }
  return uses === 1 ? "1 use left" : `${uses} uses left`;
}

// --- A bot's live facts (Plan.md P18.7; ADR-0063) ----------------------------------------------

/** The card that shows a bot's health, hunger, place and inventory as they change. */
export const LIVE_HEADING = "Live";
/** Its agent can't send them. */
export const LIVE_AGENT_TOO_OLD =
  "The bot's agent is too old to send live values. It needs an update.";
/** A status this version doesn't know, or a server older than live facts: nothing comes. */
export const LIVE_NOTHING_COMES = "No live values come for this bot.";
/** The watch ran out and no renewal was granted: the last values stay, and nothing says they're new. */
export const LIVE_LAST_KNOWN = "Live values paused. This is the last known state.";
/** Its values' labels. */
export const LIVE_HEALTH = "Health";
export const LIVE_HUNGER = "Hunger";
export const LIVE_HELD = "In its hand";
export const LIVE_POSITION = "Position";
export const LIVE_DIMENSION = "Dimension";
export const LIVE_INVENTORY = "Inventory";
/** What a placeholder says to a screen reader. */
export const LIVE_NOT_KNOWN = "Not known";
/** A slot with nothing in it. */
export const LIVE_EMPTY = "Empty";
/**
 * `value` to one decimal, rounded up, so a bot that's barely alive never reads as 0; past the third
 * decimal it's the wire's rounding.
 */
function upToTenth(value: number): string {
  return String(Math.ceil(Math.round(value * 1000) / 100) / 10);
}
/** A value against the most it can be, where that's known. */
export function outOf(value: number, max: number | undefined): string {
  return max === undefined ? upToTenth(value) : `${upToTenth(value)} of ${upToTenth(max)}`;
}
/** The hotbar slot in its hand, 0 to 8, and the slot it is. */
export function heldLine(held: number): string {
  return `Hotbar ${held + 1} (slot ${HOTBAR + held})`;
}
/** Where it stands, to a tenth of a block. */
export function positionLine(x: number, y: number, z: number): string {
  return [x, y, z].map((block) => String(Math.round(block * 10) / 10)).join(", ");
}
/** What the slots with a place of their own are for, by number. */
const SLOT_IS: ReadonlyMap<number, string> = new Map([
  [5, "head"],
  [6, "chest"],
  [7, "legs"],
  [8, "feet"],
  [45, "offhand"],
]);
/** The slots `first` to `last`, with what one of them is; `held` when it's the one in its hand. */
export function slotsLabel(first: number, last: number, held: boolean): string {
  if (first !== last) {
    return `Slots ${first}–${last}`;
  }
  const hotbar = first >= HOTBAR && first < HOTBAR + 9 ? `hotbar ${first - HOTBAR + 1}` : undefined;
  const is = SLOT_IS.get(first) ?? hotbar;
  const marks = [is, held ? "in its hand" : undefined].filter((mark) => mark !== undefined);
  return [`Slot ${first}`, marks.join(", ")].filter((part) => part !== "").join(" · ");
}
/** What a slot holds isn't known since `at` (ms since the epoch). */
export function notKnownSince(at: number): string {
  return `Not known since ${formatClockSeconds(new Date(at).toISOString())}`;
}
