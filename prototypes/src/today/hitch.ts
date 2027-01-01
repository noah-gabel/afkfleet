// Why a bot isn't online though somebody wants it to be: each reason in a sentence that says what helps. Today's app
// has two states more for it, "Paused" and "Failed", with "Resume" and "Reset"; here it's "Stopped", and Start.

import { BOTS_VERSION, serverNameOf } from "../shared/world/jobs";
import type { Bot, BotState, Edition, Hitch } from "../shared/world/types";

interface Told {
  state: BotState;
  /** What the bar calls it. */
  label: string;
  words: (bot: Bot) => string;
  /** For the timeline, after the bot's name. */
  phrase?: (bot: Bot) => string;
  /** What can be done about it beside Start: another server, its machine, its owner; `seen` closes it. */
  fix?: "server" | "machine" | "people" | "seen";
  only?: Edition;
}

export const HITCHES: Readonly<Record<Hitch, Told>> = {
  whitelist: {
    state: "stopped",
    label: "Its server lets in only who's on a list",
    words: (bot) =>
      `${serverNameOf(bot)} lets in only who's on its list, and ${bot.name} isn't. Ask somebody there to add it, then start it.`,
    phrase: () => "stopped: it isn't on its server's list",
  },
  version: {
    state: "stopped",
    label: "Its server has another Minecraft version",
    words: (bot) =>
      `${serverNameOf(bot)} doesn't take Minecraft ${BOTS_VERSION}, which your bots play. Start it again once the server does.`,
    phrase: () => "stopped: its server has another Minecraft version",
  },
  multiplayer: {
    state: "stopped",
    label: "Its account may not play online",
    words: () =>
      "Its Microsoft account isn't allowed to play online. Allow multiplayer in the account's Xbox settings, then start it.",
    phrase: () => "stopped: its account may not play online",
  },
  crashes: {
    state: "stopped",
    label: "It lost its server five times in a row",
    words: (bot) =>
      `${bot.name} lost the connection five times within ten minutes, so it stopped trying. Start it to try again.`,
    phrase: () => "stopped: it lost the connection five times within ten minutes",
  },
  unknown: {
    state: "stopped",
    label: "Its server sends it away, in unknown words",
    words: (bot) =>
      `${serverNameOf(bot)} sent it away: “Your session was closed by the network.” It could be somebody playing on the account, so it doesn't come back by itself.`,
    phrase: () => "stopped: its server sent it away",
  },
  hung: {
    state: "stopped",
    label: "It stopped answering on its machine",
    words: (bot) => `${bot.name} stopped answering, so it was ended. Start it again.`,
    phrase: () => "stopped answering and was ended",
  },
  respawn: {
    state: "stopped",
    label: "It died and couldn't come back to life",
    words: (bot) =>
      `${bot.name} died and couldn't come back to life, so it left. Make sure its spot is safe, then start it.`,
    phrase: () => "died, couldn't come back to life and left",
  },
  died: {
    state: "online",
    label: "It died three times within an hour",
    words: (bot) =>
      `${bot.name} died 3 times within an hour and came back each time. Its spot may not be safe.`,
    phrase: () => "died for the third time within an hour",
    fix: "seen",
  },
  address: {
    state: "reconnecting",
    label: "Nobody finds its server's address",
    words: (bot) =>
      `Nobody finds a server at ${bot.address ?? serverNameOf(bot)} any more. It tries again every 5 minutes.`,
    phrase: () => "can't find its server any more",
    fix: "server",
  },
  silent: {
    state: "reconnecting",
    label: "Its server doesn't answer",
    words: (bot) => `${serverNameOf(bot)} doesn't answer. It tries again by itself every minute.`,
    phrase: () => "was disconnected: its server doesn't answer",
  },
  sessions: {
    state: "reconnecting",
    label: "Minecraft's own sign-in is down",
    words: () =>
      "Minecraft's own sign-in is down at the moment, for everybody. It tries again by itself.",
    phrase: () => "can't join: Minecraft's own sign-in is down",
  },
  blocked: {
    state: "stopped",
    label: "Its server is at an address bots may not go to",
    words: (bot) =>
      `${serverNameOf(bot)} is inside a private network, and the fleet lets no bot in there. It needs another server.`,
    phrase: () => "stopped: bots may not go to its server's address",
    fix: "server",
  },
  owner: {
    state: "waiting",
    label: "Its owner was switched off",
    words: (bot) =>
      `${bot.sharedBy ?? "Its owner"} can't sign in to the fleet any more, so their bots wait. It goes on once an admin lets them in again.`,
    fix: "people",
  },
  "old-machine": {
    state: "waiting",
    label: "Its machine is too old for its job",
    words: (bot) =>
      `Its job needs a newer afkfleet than ${bot.agent} has, the computer that runs it. An admin has to update that.`,
    fix: "machine",
  },
  "machine-gone": {
    state: "waiting",
    label: "Its machine has been gone for two hours",
    words: (bot) =>
      `The computer that runs ${bot.name} was last seen 2 hours ago. It goes on once that's back, or once an admin frees its bots for another one.`,
    fix: "machine",
  },
  "machine-silent": {
    state: "waiting",
    label: "Its machine doesn't answer",
    words: (bot) =>
      `The computer that runs ${bot.name} doesn't answer right now. It starts once that does.`,
    fix: "machine",
  },
  "no-offline": {
    state: "waiting",
    label: "Bots without an account aren't allowed any more",
    words: () =>
      "The fleet's host doesn't allow bots without a Microsoft account any more, so it can't start.",
    only: "java",
  },
  "bedrock-server": {
    state: "waiting",
    label: "Its server isn't one the host allows",
    words: (bot) =>
      `The fleet's host names the servers Bedrock bots may play on, and ${serverNameOf(bot)} isn't one of them.`,
    fix: "server",
    only: "bedrock",
  },
};
export const HITCH_IDS = (Object.keys(HITCHES) as Hitch[]).filter(
  (one) => one !== "machine-silent",
);
