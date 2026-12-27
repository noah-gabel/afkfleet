// What S4 found out about each launcher (docs/spikes/S4.md), in the app's words: what it will be like, what
// the app has to know, and what to look at when nothing arrives. Best first: those that start straight into
// a bot, then an instance that holds the address itself, then a server entry that's picked by hand. The
// bots' version stands in most of them, and it can move. The instances are made-up names: nothing here looks
// at a real PC.
import { BOTS_VERSION } from "../shared/world/jobs";
import {
  ENTRY_NAME,
  type End,
  type GameRun,
  type Instance,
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
  /** What an instance is there, for whoever never made one by that name. */
  what?: string;
  /** What to do without one of the right version. */
  none?: string;
  /** How a typed name is asked for, and where it's found. Without it the launcher takes none. */
  named?: { label: string; hint: string; example: string };
  /** What has to be done in it, beside that. */
  also?: string;
  /** With a saved entry: why the game has to remember it, and once per what. */
  once?: string;
  /** With a saved entry: how the right version is started in it. */
  start?: string;
  /** With a saved entry: what's still to come for it. */
  later?: string;
  /** The app can open it, and nothing more. */
  opens?: boolean;
  /** What to change in it when the game has another version than the bots. */
  version: string;
  /** What it may be showing when no game arrives. */
  silent: string;
}

/** What's true of every bot once it's started. */
export const GOES_ON = "It keeps running when you close afkfleet, or turn this PC off.";
/** What an account that still needs an admin's word means for its bot. */
export const startsLater = (bot: string): string =>
  `${bot} starts by itself once an admin has approved it. You can close afkfleet.`;
/** Whom to ask, and how long that may take. */
export const askThem = (approvers: string): string =>
  `Ask ${approvers} to approve it. That can take a day.`;

/** What the game's own pictures are called wherever they're offered: by what they do. */
export const SHOW_ITEMS = "Show items as they look in Minecraft";

const ONCE = "One click after you've picked your instance once";
const BY_HAND = `You start the game and pick “${ENTRY_NAME}” in the server list`;
const WORLDS = "Your worlds aren't touched.";
/** A field's label within a sentence. */
const lower = (label: string): string => label.charAt(0).toLowerCase() + label.slice(1);
const PICK_IT = `Did you pick “${ENTRY_NAME}” under Multiplayer? If the game shows a welcome first, press Continue.`;

/** Prism, and MultiMC, which it comes from: they do the same. */
const tiles = (name: string, short: string, version: string): Launcher => ({
  name,
  short,
  line: ONCE,
  needs: "instance",
  what: `An instance is one of the tiles in ${short}'s window.`,
  none: `None with ${version}? Add one in ${short} with version ${version}.`,
  named: {
    label: "The name of the instance's folder",
    hint: `In ${short}, click the instance with the right button, then Folder. It isn't always the name ${short} shows.`,
    example: `Survival ${version}`,
  },
  version: `Choose an instance with ${version}, or add one in ${short}. ${WORLDS}`,
  silent: `${short} may be asking you to sign in again, or it doesn't know that instance. Look at its window.`,
});

/** Every launcher, for bots that play on `version`. */
export const launchersAt = (version: string): Readonly<Record<LauncherId, Launcher>> => ({
  prism: tiles("Prism Launcher", "Prism", version),
  multimc: tiles("MultiMC", "MultiMC", version),
  norisk: {
    name: "NoRisk Launcher",
    short: "the NoRisk Launcher",
    line: "One click after you've told afkfleet your profile once",
    needs: "profile",
    what: "A profile is what you choose there before you press Play.",
    none: `None with ${version}? Make one there with version ${version}.`,
    named: {
      label: "The profile's name",
      hint: "Exactly as the NoRisk Launcher shows it, capitals too.",
      example: `Vanilla ${version}`,
    },
    version: `Choose a profile with ${version}, or make one in the NoRisk Launcher. ${WORLDS}`,
    silent:
      "The NoRisk Launcher may be asking you to sign in again, or it doesn't know that profile. Look at its window.",
  },
  modrinth: {
    name: "Modrinth App",
    short: "the Modrinth App",
    line: BY_HAND,
    needs: "entry",
    once: "The game remembers where to go. You do this once, in the instance you play with.",
    start: `In the Modrinth App, start your instance with ${version}. None there? Add one with that version.`,
    later:
      "Later, afkfleet will start the Modrinth App straight into a bot. For now you do it by hand.",
    opens: true,
    version: `Start an instance with ${version}, or add one in the Modrinth App. ${WORLDS}`,
    silent: `Is the game open? ${PICK_IT}`,
  },
  curseforge: {
    name: "CurseForge",
    short: "CurseForge",
    line: BY_HAND,
    needs: "entry",
    once: "CurseForge can't be told where to go, so the game remembers it. You do this once, in the profile you play with.",
    start: `In CurseForge, start your profile with ${version}. None there? Make one with that version.`,
    opens: true,
    version: `Start a profile with ${version}, or make one in CurseForge. ${WORLDS}`,
    silent: `Is the game open? ${PICK_IT}`,
  },
  lunar: {
    name: "Lunar Client",
    short: "Lunar",
    line: "One click. Test it once",
    needs: "version",
    also: `Choose ${version} in Lunar before you play as a bot: Lunar starts the version you last picked.`,
    version: `Choose ${version} in Lunar. It starts the version you last picked. ${WORLDS}`,
    silent: "Lunar may be updating, or asking you to sign in again. Look at its window.",
  },
  atlauncher: {
    name: "ATLauncher",
    short: "ATLauncher",
    line: "One click after you've entered the address in your instance once",
    needs: "instance",
    what: "An instance is one of the entries under Instances in ATLauncher.",
    none: `None with ${version}? Add one in ATLauncher with version ${version}.`,
    named: {
      label: "The instance's name",
      hint: "As ATLauncher shows it.",
      example: `Survival ${version}`,
    },
    also: "In ATLauncher, open your instance's settings and enter this as the server it joins:",
    version: `Choose an instance with ${version}, or add one in ATLauncher. ${WORLDS}`,
    silent:
      "ATLauncher may be asking you to sign in again, or the instance doesn't have the address yet. Look at its window.",
  },
  official: {
    name: "Minecraft Launcher",
    short: "the Minecraft Launcher",
    line: BY_HAND,
    needs: "entry",
    once: "The Minecraft Launcher can't be told where to go, so the game remembers it. You do this once.",
    start: `In the Minecraft Launcher, open Installations, then New installation, choose “release ${version}” and press Create. Then pick it in the list beside Play.`,
    opens: true,
    version: `Pick ${version} in the Minecraft Launcher, then start it again. ${WORLDS}`,
    silent: `Is the game open? ${PICK_IT}`,
  },
  other: {
    name: "Another Minecraft",
    short: "your Minecraft",
    line: BY_HAND,
    needs: "entry",
    once: "The game remembers where to go. You do this once.",
    version: `Start Minecraft ${version} instead. ${WORLDS}`,
    silent: `Is the game open? ${PICK_IT}`,
  },
});

/** What's found on each made-up PC, best first. */
export const FOUND: Readonly<Record<PcId, readonly LauncherId[]>> = {
  prism: ["prism", "official"],
  official: ["official"],
  modrinth: ["modrinth"],
  curseforge: ["curseforge"],
  lunar: ["lunar"],
  norisk: ["norisk"],
  atlauncher: ["atlauncher"],
  // Without an installer there's nothing on the PC that says so.
  multimc: [],
  nothing: [],
};

/** The instances each launcher keeps, by the names of their folders. The others keep theirs in a file. */
const INSTANCES: Readonly<Partial<Record<LauncherId, readonly string[]>>> = {
  prism: ["Friends SMP", "Skyblock", `Survival ${BOTS_VERSION}`],
  multimc: ["Old pack", `Survival ${BOTS_VERSION}`],
  atlauncher: ["SkyblockPack", "SurvivalNew"],
};

/**
 * The names the app can list for `launcher` on the PC `has`; null for a launcher that keeps no such folders,
 * and none at all where they were moved (`isEmpty`), or for a portable Prism, which keeps them elsewhere.
 */
export function instancesOf(
  launcher: LauncherId,
  { has, isEmpty, version }: { has: PcId; isEmpty: boolean; version: string },
): readonly string[] | null {
  const names = INSTANCES[launcher];
  return names === undefined
    ? null
    : isEmpty || (launcher === "prism" && has !== "prism")
      ? []
      : [
          ...names,
          // Whoever set it up for an older version has made a new one since.
          ...(version === BOTS_VERSION || launcher === "atlauncher" ? [] : [`Survival ${version}`]),
        ];
}

/** The places on each PC where the game's own file may lie: those of the two launchers the app looks at. */
export const LOOKS_IN: Readonly<Record<PcId, readonly string[]>> = {
  prism: ["the Minecraft Launcher's folder", "Prism's"],
  official: ["the Minecraft Launcher's folder"],
  modrinth: [],
  curseforge: [],
  lunar: [],
  norisk: [],
  atlauncher: [],
  multimc: [],
  nothing: [],
};

/** The version the prototype's wrong game has, and a number that two versions share. */
const WRONG_VERSION = "1.21.4";
const EITHER_VERSION = "1.21.7 or 1.21.8";

/** What the person does by hand where the app can't lead the game itself. */
export const byHandLine = (version: string): string =>
  `Start Minecraft ${version}, choose Multiplayer, and pick “${ENTRY_NAME}”.`;

/** The one rule of the saved entry, which nobody may miss. */
export const HERE_FIRST = `From now on, press “Play as this bot” in afkfleet first, every time. Only then pick ${ENTRY_NAME} in the game.`;
/** What the game shows where that was forgotten: its own page, since nobody answers it (D6-7). */
export const NOT_FIRST = "Without that, the game says it couldn't connect.";

/** Whether `end` is about the game's version: then trying the same again is no way on. */
export const isVersion = (end: End): boolean => end === "version" || end === "versions";

/** What leads on from a wrong version, on the button. */
export function otherVersionWords(launcher: LauncherId, version: string): string {
  const { needs, short } = launchersAt(version)[launcher];
  switch (needs) {
    case "instance":
      return "Choose another instance";
    case "profile":
      return "Choose another profile";
    case "version":
      return `Choose ${version} in ${short}`;
    case "entry":
      return `How to pick ${version}`;
  }
}

/** What the notice about a new version leads to, on its button: what has to be done before the test. */
export function renewWords(launcher: LauncherId, version: string): string {
  const { needs, short } = launchersAt(version)[launcher];
  switch (needs) {
    case "instance":
      return "Choose the instance and test it";
    case "profile":
      return "Choose the profile and test it";
    case "version":
      return `Choose ${version} in ${short} and test it`;
    case "entry":
      return `See how to start ${version}, and test it`;
  }
}

/** What came of waiting for the game, where that isn't the game: what happened, and what to try. */
export function endWords(
  { launcher }: Pick<GameRun, "launcher">,
  end: Exclude<End, "works">,
  { version, instance }: { version: string; instance: Instance | null },
): { what: string; tries: string } {
  const words = launchersAt(version)[launcher];
  switch (end) {
    case "version":
      return {
        what: `Your Minecraft is ${WRONG_VERSION}. The bots play on ${version}.`,
        tries: words.version,
      };
    case "versions":
      return {
        what: `Your Minecraft is ${EITHER_VERSION}. The bots play on ${version}.`,
        tries: `The game only tells a number that both of them have. ${words.version}`,
      };
    case "nothing":
      return {
        what: "Nothing arrived in 3 minutes.",
        tries:
          instance?.by === "name"
            ? `Check the name first: “${instance.name}”. It has to be exactly ${lower(words.named?.label ?? "its name")}, capitals too. If it's right: ${words.silent}`
            : words.silent,
      };
    case "port":
      return {
        what: `Another program uses this PC's port ${LOCAL_PORT}.`,
        tries: `Your Minecraft joins the bot through it, at ${LOCAL_ADDRESS}, so only afkfleet may have it. Try again in a minute. If it's still taken then, restart the PC.`,
      };
  }
}

/** How the person's Minecraft is set, in one line: `Prism Launcher, “Survival 26.4.1”`. */
export function minecraftLine({ launcher, instance, version }: MyMinecraft): string {
  const { name } = launchersAt(version)[launcher];
  return instance === null ? name : `${name}, “${instance.name}”`;
}
