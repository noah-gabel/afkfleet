// What the app says about somebody's play, the same in both ways of showing it.
import { serverNameOf } from "../shared/world/jobs";
import { jobDoing } from "../shared/world/turns";
import type { Bot } from "../shared/world/types";
import { type After, afterOf, blocksOff, type ViewWorld } from "../shared/world/viewing";

/** Before the game can frighten anybody with it, and while they play. */
export const CHAT_NOTICE =
  "Your game will say that chat messages can't be verified. That's expected here.";
export const CHAT_MEANS =
  "Your game says that chat messages can't be verified. That's expected, and nothing is wrong: it talks to the server through afkfleet, so others may not see your messages as signed.";

export const staysWhere = ({ name }: Bot): string => `${name} stays where you leave it.`;
/** The same with the switch on. */
export const walksBack = ({ name }: Bot): string =>
  `${name} walks back to its spot afterwards, if it isn't far.`;

/** Seconds as `1:05`, and with hours as `1:02:05`. */
export function lasted(seconds: number): string {
  const whole = Math.max(0, Math.floor(seconds));
  const [hours, minutes] = [Math.floor(whole / 3_600), Math.floor(whole / 60) % 60];
  const rest = String(whole % 60).padStart(2, "0");
  return hours === 0
    ? `${minutes}:${rest}`
    : `${hours}:${String(minutes).padStart(2, "0")}:${rest}`;
}

const blocks = (many: number) => `${many} ${many === 1 ? "block" : "blocks"}`;

export interface Result {
  after: After;
  /** How it ended, where that wasn't the person's own doing; null where it was. */
  how: string | null;
  /** Where that leaves the bot and its job. */
  what: string;
  /** The person can go back in, and the job's spot can be where the bot stands. */
  offersAgain: boolean;
  offersHere: boolean;
  /** Its job goes on, or is about to. */
  isWell: boolean;
}

function howWords(over: NonNullable<ViewWorld["over"]>, bot: Bot): string | null {
  const { name } = bot;
  switch (over.how) {
    case "given":
      return null;
    case "taken":
      return `${over.by ?? "Somebody"} took ${name} back, which ended your game.`;
    case "stalled":
      return `Your game's connection stalled, so ${name} was given back by itself.`;
    case "died":
      return `You left at the death screen, so ${name} came back to life by itself, where everybody begins.`;
    case "kicked":
      return `${serverNameOf(bot)} kicked ${name}, which ended your game.`;
    case "stopped":
      return `${over.by ?? "You"} stopped ${name}, which ended your game.`;
  }
}

export function resultOf(bot: Bot, view: ViewWorld): Result | null {
  const { over } = view;
  if (over === null) {
    return null;
  }
  const { name, turns } = bot;
  const doing = turns === null ? "" : jobDoing(turns.plan);
  const goesOn =
    doing === "" || doing === "The job" ? "goes on with its job" : `goes on ${doing.toLowerCase()}`;
  // Back on its spot it waits a little first (D3-10).
  const soon = turns?.goesOnAt == null ? "" : " in a few seconds";
  const after = afterOf(bot, view);
  const how = howWords(over, bot);
  const away =
    over.how === "given"
      ? `You left ${name} ${blocks(blocksOff(bot))} from its spot.`
      : `${name} is ${blocks(blocksOff(bot))} from its spot.`;
  const said = (what: string, offers: Partial<Result> = {}): Result => ({
    after,
    how,
    what,
    offersAgain: false,
    offersHere: false,
    isWell: false,
    ...offers,
  });
  switch (after) {
    case "spot":
      return said(
        over.isNewSpot
          ? `This is ${name}'s spot now, and it ${goesOn}${soon}.`
          : `${name} is ${how === null ? "back " : ""}on its spot and ${goesOn}${soon}.`,
        { isWell: true },
      );
    case "walking":
      return said(`${away} It's walking back, and ${goesOn} once it's there.`, { isWell: true });
    case "off":
      return said(`${away} Its job waits.`, { offersAgain: true, offersHere: true });
    case "world":
      return said("It's in the lobby. Its job waits until it's back in the farm world.", {
        offersAgain: true,
      });
    case "tool":
      return said("Its job needs sweet berries in its first slot. It waits until they're there.", {
        offersAgain: true,
      });
    case "stopped":
      return said("Its job waits until somebody starts it.");
    case "gone":
      return said(
        bot.state === "taken"
          ? `${bot.playedBy ?? "Somebody"} plays as it now.`
          : "It joins again by itself. Its job goes on then, if it's on its spot.",
      );
  }
}

/** What the picture doesn't show, for whoever wonders. */
export function leftOut(bot: Bot, kind: "picture" | "map"): readonly string[] {
  return [
    kind === "map"
      ? "The map is afkfleet's own drawing: each block from above in one colour, and players and mobs as dots."
      : "The picture is afkfleet's own drawing, not the game's: players and mobs are plain boxes with their names, chests and signs plain boxes.",
    "It leaves out light, so a cave is as bright as the day, and water that flows, rain, items on the ground and what others wear or hold.",
    ...(bot.edition === "bedrock"
      ? [
          "On Bedrock it knows who's a player, but no names. A few blocks are drawn as one that looks alike, boats and minecarts stand a little too high, and item frames are missing.",
        ]
      : []),
  ];
}
