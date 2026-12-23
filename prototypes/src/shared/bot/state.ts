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
  }
}

/** Whether the bot is on, or on its way: then its control is Stop. */
export function isOn(bot: Bot): boolean {
  return bot.state !== "stopped" && bot.state !== "stopping";
}

/** Whether the bot is online, or only gone for a moment: what one can do with it stays in its place. */
export function isHere(bot: Bot): boolean {
  return bot.state === "online" || bot.state === "reconnecting";
}
