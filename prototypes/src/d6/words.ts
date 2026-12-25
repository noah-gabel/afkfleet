// What S4 found out about each launcher (docs/spikes/S4.md), in the app's words: what it will be like, what
// the app has to know, and what to look at when nothing arrives. Best first: those that start straight into
// a bot, then an instance that holds the address itself, then a server entry that's picked by hand.
import { BOTS_VERSION } from "../shared/world/jobs";
import {
  ENTRY_NAME,
  type End,
  type LauncherId,
  LOCAL_ADDRESS,
  LOCAL_PORT,
  type MyMinecraft,
  type PcId,
} from "../shared/world/setup";

/** What the app has to know about a launcher before it can start it. */
export type Needs = "instance" | "profile" | "version" | "entry";

export interface Launcher {
  name: string;
  /** What it's called in a sentence. */
  short: string;
  /** What it will be like, in one line. */
  line: string;
  needs: Needs;
  /** How a typed name is asked for, and where it's found. Without it the launcher takes none. */
  named?: { label: string; hint: string; example: string };
  /** How a shortcut is made in it. Without it the launcher makes none. */
  shortcut?: string;
  /** What has to be done in it, beside that. */
  also?: string;
  /** What to change in it when the game has another version than the bots. */
  version: string;
  /** What it may be showing when no game arrives. */
  silent: string;
}

const ONE_CLICK = "One click";
const BY_HAND = `You start the game and pick “${ENTRY_NAME}” in the server list`;

export const LAUNCHERS: Readonly<Record<LauncherId, Launcher>> = {
  prism: {
    name: "Prism Launcher",
    short: "Prism",
    line: ONE_CLICK,
    needs: "instance",
    named: {
      label: "The name of the instance's folder",
      hint: "In Prism, click the instance with the right button, then Folder. It isn't always the name Prism shows.",
      example: `Survival ${BOTS_VERSION}`,
    },
    shortcut: `In Prism, click your ${BOTS_VERSION} instance with the right button, then Create Shortcut, Desktop.`,
    version: `In Prism, give afkfleet an instance with ${BOTS_VERSION}, or change this one: Edit, then Version.`,
    silent:
      "Prism may be asking you to sign in again, or it doesn't know that instance. Look at its window.",
  },
  norisk: {
    name: "NoRisk Launcher",
    short: "the NoRisk Launcher",
    line: ONE_CLICK,
    needs: "profile",
    named: {
      label: "The profile's name",
      hint: `Exactly as the NoRisk Launcher shows it, capitals too. The profile has to be ${BOTS_VERSION}.`,
      example: `Vanilla ${BOTS_VERSION}`,
    },
    version: `In the NoRisk Launcher, make a profile with ${BOTS_VERSION} and give afkfleet its name.`,
    silent:
      "The NoRisk Launcher may be asking you to sign in again, or it doesn't know that profile. Look at its window.",
  },
  modrinth: {
    name: "Modrinth App",
    short: "the Modrinth App",
    line: ONE_CLICK,
    needs: "instance",
    shortcut: `In the Modrinth App, open your ${BOTS_VERSION} instance, then its menu, then Create shortcut.`,
    version: `In the Modrinth App, make an instance with ${BOTS_VERSION} and give afkfleet its shortcut.`,
    silent:
      "The Modrinth App may be asking you to sign in again, or the instance is gone. Look at its window.",
  },
  lunar: {
    name: "Lunar Client",
    short: "Lunar",
    line: ONE_CLICK,
    needs: "version",
    also: `Choose ${BOTS_VERSION} in Lunar once. afkfleet can't choose it for you: Lunar starts the version you last picked.`,
    version: `In Lunar, choose ${BOTS_VERSION}, then try again. It starts the version you last picked.`,
    silent: "Lunar may be updating, or asking you to sign in again. Look at its window.",
  },
  atlauncher: {
    name: "ATLauncher",
    short: "ATLauncher",
    line: "One click, once the instance knows where to go",
    needs: "instance",
    named: {
      label: "The instance's name",
      hint: `As ATLauncher shows it. The instance has to be ${BOTS_VERSION}.`,
      example: `Survival ${BOTS_VERSION}`,
    },
    also: `In ATLauncher, open the instance's settings and enter this as the server it joins:`,
    version: `In ATLauncher, make an instance with ${BOTS_VERSION} and give afkfleet its name.`,
    silent:
      "ATLauncher may be asking you to sign in again, or the instance doesn't have the address yet. Look at its window.",
  },
  official: {
    name: "Minecraft Launcher",
    short: "the Minecraft Launcher",
    line: BY_HAND,
    needs: "entry",
    version: `In the Minecraft Launcher, choose ${BOTS_VERSION} beside Play, then start it again.`,
    silent: `Is the game open? Choose Multiplayer and pick “${ENTRY_NAME}”. If the game shows a welcome first, press Continue.`,
  },
  other: {
    name: "Another Minecraft",
    short: "your Minecraft",
    line: BY_HAND,
    needs: "entry",
    version: `Start Minecraft ${BOTS_VERSION} instead.`,
    silent: `Is the game open? Choose Multiplayer and pick “${ENTRY_NAME}”. If the game shows a welcome first, press Continue.`,
  },
};

/** What's found on each made-up PC, best first. */
export const FOUND: Readonly<Record<PcId, readonly LauncherId[]>> = {
  prism: ["prism", "official"],
  official: ["official"],
  modrinth: ["modrinth"],
  lunar: ["lunar"],
  norisk: ["norisk"],
  atlauncher: ["atlauncher"],
  nothing: [],
};

/** Whether the game's file lies where the app looks: in the official launcher's folder, or in Prism's. */
export const HAS_JAR: Readonly<Record<PcId, string | null>> = {
  prism: "Prism's folder",
  official: "the Minecraft Launcher's folder",
  modrinth: null,
  lunar: null,
  norisk: null,
  atlauncher: null,
  nothing: null,
};

/** The version the prototype's wrong game has. */
export const WRONG_VERSION = "1.21.4";

/** What the person is told to do where the app can't lead the game itself. */
export const BY_HAND_LINE = `Start Minecraft ${BOTS_VERSION}, choose Multiplayer, and pick “${ENTRY_NAME}”.`;

/** What came of waiting for the game, where that isn't the game: what happened, and what to try. */
export function endWords(
  launcher: LauncherId,
  end: Exclude<End, "works">,
): { what: string; tries: string } {
  const { version, silent } = LAUNCHERS[launcher];
  switch (end) {
    case "version":
      return {
        what: `Your Minecraft is ${WRONG_VERSION}. The bots play on ${BOTS_VERSION}.`,
        tries: version,
      };
    case "nothing":
      return { what: "Nothing arrived in 3 minutes.", tries: silent };
    case "port":
      return {
        what: `Another program uses this PC's port ${LOCAL_PORT}.`,
        tries: `Your Minecraft joins the bot through it, at ${LOCAL_ADDRESS}, so only afkfleet may have it. Is afkfleet open twice? Close the other one, or restart the PC, then try again.`,
      };
  }
}

/** How the person's Minecraft is set, in one line: `Prism, “Survival 26.4.1”`. */
export function minecraftLine({ launcher, instance }: MyMinecraft): string {
  const { name } = LAUNCHERS[launcher];
  return instance === null ? name : `${name}, “${instance.name}”`;
}
