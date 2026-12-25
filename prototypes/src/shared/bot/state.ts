// A bot's state in words, the same on its page, a card, a row and a rail tile.
import { span } from "../format";
import type { Tone } from "../ui";
import type { Bot, BotState } from "../world/types";

export const STATE: Record<BotState, { word: string; tone: Tone }> = {
  online: { word: "Online", tone: "success" },
  reconnecting: { word: "Reconnecting", tone: "warning" },
  starting: { word: "Starting", tone: "info" },
  stopping: { word: "Stopping", tone: "info" },
  stopped: { word: "Stopped", tone: "neutral" },
  waiting: { word: "Waiting", tone: "warning" },
  approval: { word: "Waiting for an admin", tone: "info" },
  unset: { word: "Not set up yet", tone: "neutral" },
  taken: { word: "You're playing", tone: "info" },
};

/** Since when, or why, in one short line. */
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
      return `for ${since}`;
    case "waiting":
      return `for ${since}, its agent is offline`;
    case "approval":
      return `for ${since}`;
    case "unset":
      return "its account is ready";
    case "taken":
      return `for ${since}`;
  }
}

/** Whether the bot is on, or on its way: then its control is Stop. */
export function isOn(bot: Bot): boolean {
  return !["stopped", "stopping", "approval", "unset"].includes(bot.state);
}

/** Whether its account is on the server, by itself or with its person playing. */
export function isOnline(bot: Bot): boolean {
  return bot.state === "online" || bot.state === "taken";
}

/** D6: whether it can't play yet: its account waits for an admin, or nobody has said where and what. */
export function isUnfinished(bot: Bot): boolean {
  return bot.state === "approval" || bot.state === "unset";
}

/** Whether the bot is online, or only gone for a moment: what one can do with it stays in its place. */
export function isHere(bot: Bot): boolean {
  return bot.state === "online" || bot.state === "reconnecting";
}
