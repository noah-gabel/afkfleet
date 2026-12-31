// A bot's state in words, the same on its page, a card, a row and a rail tile.
import { span } from "../format";
import type { Tone } from "../ui";
import type { Bot, BotState } from "../world/types";

/** Where a bot runs, for a line about it: an Admin knows the machines by their names, and nobody else does. */
export const machineOf = ({ agent, sharedBy }: Bot): string =>
  sharedBy === null ? agent : "its machine";

export const STATE: Record<BotState, { word: string; tone: Tone }> = {
  online: { word: "Online", tone: "success" },
  reconnecting: { word: "Reconnecting", tone: "warning" },
  starting: { word: "Starting", tone: "info" },
  stopping: { word: "Stopping", tone: "info" },
  stopped: { word: "Stopped", tone: "neutral" },
  waiting: { word: "Waiting", tone: "warning" },
  approval: { word: "Waiting for an admin", tone: "info" },
  refused: { word: "Refused by an admin", tone: "warning" },
  unset: { word: "Not set up yet", tone: "neutral" },
  taken: { word: "You're playing", tone: "info" },
};

/**
 * `bot`'s state in words: with somebody else playing as it, who that is. `isLast`: without a connection to the
 * fleet, only what it was is known, and it has no state's colour.
 */
export function stateOf(
  { state, playedBy, unseen, gives, endedBy }: Bot,
  isLast = false,
): { word: string; tone: Tone } {
  const now =
    state === "stopped" && unseen === true
      ? { word: "Not started yet", tone: "neutral" as const }
      : state === "stopped" && endedBy !== undefined
        ? {
            word: endedBy === "ban" ? "Refused by its server" : "Stopped",
            tone: "warning" as const,
          }
        : state === "taken" && playedBy !== undefined
          ? {
              word: gives ? `${playedBy} plays as this bot` : `${playedBy} is playing`,
              tone: "info" as const,
            }
          : state === "taken" && gives
            ? { word: "You're playing as it", tone: "info" as const }
            : STATE[state];
  if (!isLast) {
    return now;
  }
  const words: Partial<Record<BotState, string>> = {
    online: "Was online",
    reconnecting: "Was reconnecting",
    starting: "Was starting",
    stopping: "Was stopping",
    taken: playedBy === undefined ? "You were playing" : `${playedBy} was playing`,
  };
  return { word: words[state] ?? now.word, tone: "neutral" };
}

/** What the job of a bot waits for while somebody plays as it. */
export const whenHandedBack = ({ playedBy, gives, isCut }: Bot): string =>
  isCut
    ? "Its job waited while you played"
    : gives
      ? `Its job waits until ${playedBy === undefined ? "you give" : `${playedBy} gives`} it back`
      : playedBy === undefined
        ? "Its job goes on when you hand it back"
        : `Its job goes on when ${playedBy} hands it back`;

/** Since when, or why, in one short line; empty where there's nothing to say. */
export function stateSince(bot: Bot, clock: number): string {
  const since = span(clock - bot.since);
  switch (bot.state) {
    case "online":
      return `for ${since}`;
    case "reconnecting":
      return "back in a moment";
    case "starting":
      return "joining the server";
    case "stopping":
      return "leaving the server";
    case "stopped":
      return bot.unseen === true
        ? ""
        : bot.endedBy === "login"
          ? "somebody joined with its account"
          : `for ${since}`;
    case "waiting":
      return bot.noRoom === true
        ? `for ${since}, for a free place in the fleet`
        : bot.sharedBy === null
          ? `for ${since}, its agent is offline`
          : `for ${since}, its machine is offline`;
    case "approval":
      return `for ${since}`;
    case "unset":
      return "it goes on where you stopped";
    case "refused":
      return "it can't start";
    case "taken":
      return `for ${since}`;
  }
}

/** What stands where a bot has nothing to show: it was never online, so nobody knows any of it. */
export const NEVER_ONLINE =
  "Nothing yet. Its health and what it carries show once it's online for the first time.";

/** What stands where the quick actions are, while they can't be pressed. */
export const ONLY_ONLINE =
  "Selling, paying out and checking the balance work only while the bot is online.";

/** Whether the bot is on, or on its way: then its control is Stop. */
export function isOn(bot: Bot): boolean {
  return !["stopped", "stopping", "approval", "refused", "unset"].includes(bot.state);
}

/** Whether its account is on the server, by itself or with its person playing. */
export function isOnline(bot: Bot): boolean {
  return bot.state === "online" || bot.state === "taken";
}

/** D6: whether it can't play yet: its account waits for an admin or was refused, or it isn't set up. */
export function isUnfinished(bot: Bot): boolean {
  return bot.state === "approval" || bot.state === "refused" || bot.state === "unset";
}

/**
 * Whether the bot is online, or only gone for a moment: what one can do with it stays in its place. In D7 also
 * while somebody plays as it: then it's locked where it is (shared/locked.tsx).
 */
export function isHere(bot: Bot): boolean {
  return (
    bot.state === "online" ||
    bot.state === "reconnecting" ||
    (bot.state === "taken" && bot.gives === true)
  );
}

/** Whether it has left its server, or never was there: then the server keeps nothing of what it had. */
export const isGone = (bot: Bot): boolean => !isOnline(bot) && bot.state !== "reconnecting";
