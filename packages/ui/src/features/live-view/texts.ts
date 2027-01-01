// The live view's own few words (Plan.md P18.9). None says where the bot is (ADR-0078, V13). How
// its states read in a bot's room is the holder's: it gets them typed (`state.ts`). A name here may
// be a Minecraft server's text, cleaned when it was read and shown as plain text.
import type { Scene, SceneEntity } from "./core/protocol";
import { turned } from "./glide";
import { firstOf } from "./names";
import { shapeOf } from "./shapes";
import type { Big, LiveViewState } from "./state";

/** The view itself, and its two parts. */
export const LIVE_VIEW = "Live view";
export const eyesLabel = (bot: string) => `What ${bot} sees`;
export const MAP_LABEL = "Map, north up";
/** What the small picture is called in its corner. */
export const EYES_SHORT = "Eyes";
export const MAP_SHORT = "Map";
export const eyesHelp = (bot: string) =>
  `Drag or press the arrow keys to look around. ${bot} doesn't turn. Press Home to look where it looks, M to make the map large.`;
export const MAP_HELP =
  "Drag or press the arrow keys to move the map, plus and minus to look closer or from farther away. Press Home to go with the bot again, M to make the other picture large.";
export const lookBack = (bot: string) => `Look where ${bot} looks`;
export const goBack = (bot: string) => `Back to ${bot}`;
export const CLOSER = "Closer";
export const FARTHER = "Farther away";

/** The button that makes the other picture the large one. It begins with the word that's on it. */
export function swapTo(big: Big, bot: string): string {
  return big === "eyes" ? `Eyes: make what ${bot} sees large` : "Map: make it large";
}

/** Where north is on the map. */
export const NORTH_MARK = "N";

/** What the map's signs mean, and what it leaves out (D7-2). */
export const SIGNS = {
  bot: "The bot, and where it looks",
  player: "A player",
  hurts: "A mob that hurts",
  creature: "An animal, or something else alive",
  stand: "An armour stand",
  spot: "The job's spot",
  unseen: "Not shown: nobody can see in there",
  unknown: "Not known yet",
} as const;
export const mapShows = (bot: string) =>
  `The map shows only what's open to the sky or to ${bot}. Nothing inside rock is drawn: servers send made-up blocks there.`;

/** What a view that rests says, and its button. */
export const STILL_WATCHING = "Are you still watching? The view ends in half a minute.";
export const KEEP_WATCHING = "Keep watching";
export const ENDED = "The view ended, since nobody touched the app for an hour.";
export const WATCH_AGAIN = "Watch again";

/** What to know about what's shown; nothing while all is well. */
export function noticeOf(state: LiveViewState): string | undefined {
  switch (state.picture.kind) {
    case "waiting":
      return "Waiting for the first picture.";
    case "building":
      return "The picture is still coming in.";
    case "behind":
      return "This picture is old: the next one hasn't come yet.";
    case "renewing":
      return "This picture is old: the next one is on its way.";
    case "silent":
      return "This picture may be old: nothing has come for a while.";
    case "other_version":
      return "The bot's agent and this app have different versions, so the view can't be shown.";
    case "stopped":
      return "The view has stopped. Close it and open it again.";
    case "current":
      return undefined;
  }
}

/** Why the eyes show nothing just now; nothing while they do. */
export function eyesNotice(state: LiveViewState, bot: string): string | undefined {
  switch (state.eyes) {
    case "lost":
      return "The graphics card stopped drawing. The map goes on.";
    case "covered":
      return `${bot}'s head is in a block, so it sees nothing.`;
    case "unavailable":
    case "starting":
    case "shown":
      return undefined;
  }
}

/** How the view is drawn on this PC, under the pictures; nothing where it's all there. */
export function howDrawn(state: LiveViewState, bot: string): string {
  return [
    state.eyes === "unavailable"
      ? `This PC can't draw what ${bot} sees, so the map has the whole room.`
      : undefined,
    state.slow
      ? "This PC draws slowly, so the view shows less: 16 blocks around, a few pictures a second."
      : undefined,
    leftOutLine(state),
  ]
    .filter((line) => line !== undefined)
    .join(" ");
}

/** A name's last part in words: `minecraft:iron_golem` is "Iron golem". */
function inWords(identifier: string): string {
  const words = identifier
    .replace(/^[^:]*:/, "")
    .replace(/[_/.-]+/g, " ")
    .trim();
  return words.charAt(0).toUpperCase() + words.slice(1);
}

/** What an entity is called: its own name, or its kind's. */
export function calledOf({ name, kind }: Pick<SceneEntity, "name" | "kind">): string {
  return name !== "" ? name : kind === "" ? "Something" : inWords(kind);
}

/** How many letters of a name are painted over a head. */
const LONGEST = 32;

/** A name that fits over a head, cut between two characters, never inside one. */
export function shortened(name: string): string {
  const letters = [...name];
  return letters.length <= LONGEST ? name : `${letters.slice(0, LONGEST - 1).join("")}…`;
}

const WAYS = [
  "south",
  "south-west",
  "west",
  "north-west",
  "north",
  "north-east",
  "east",
  "south-east",
];

/** The direction of a yaw, where 0 is south and 90 is west. */
export function wayOf(yaw: number): string {
  return WAYS[Math.round((((yaw % 360) + 360) % 360) / 45) % 8] ?? "south";
}

function pitchOf(pitch: number): string {
  return pitch < -30 ? " and up" : pitch > 30 ? " and down" : "";
}

/**
 * Which way the bot looks, for who can't see the pictures. Where it stands is said nowhere, neither
 * its coordinates nor its world: that's for Manage alone, and after a press (D4, criterion 10).
 */
export function looksTo({ bot }: Scene, called: string): string {
  return `${called} looks ${wayOf(bot.yaw)}${pitchOf(bot.pitch)}.`;
}

/** How many of who is near are named, and how far that is, in blocks. */
const NAMED = 4;
const NEAR = 32;

/** Someone near the bot. */
export interface NearOne {
  readonly id: number;
  /** What it's called; a server's or a player's own text where `named`. */
  readonly called: string;
  readonly named: boolean;
  /** What it is, where its name doesn't say that. */
  readonly what: string | undefined;
  /** How far and on which side of where the bot looks. */
  readonly where: string;
}

const blocksOf = (many: number) => `${many} ${many === 1 ? "block" : "blocks"}`;

/** Where something stands for a bot, by where the bot looks. */
function whereFrom(bot: Scene["bot"], one: SceneEntity): string {
  const [x, y, z] = [one.x - bot.x, one.y - bot.y, one.z - bot.z];
  const far = blocksOf(Math.round(Math.hypot(x, y, z)));
  if (Math.hypot(x, y, z) < 0.5) {
    return "right where it stands";
  }
  if (Math.abs(y) > Math.hypot(x, z)) {
    return `${far} ${y > 0 ? "over" : "under"} it`;
  }
  // A yaw grows to the right.
  const side = turned((Math.atan2(-x, z) * 180) / Math.PI - bot.yaw);
  if (Math.abs(side) <= 45) {
    return `${far} ahead of it`;
  }
  return Math.abs(side) >= 135
    ? `${far} behind it`
    : `${far} to its ${side > 0 ? "right" : "left"}`;
}

/** Who is near the bot, players first, then whoever is nearer, and how many more. */
export function whoIsNear({ bot, entities }: Scene): {
  readonly near: readonly NearOne[];
  readonly more: number;
} {
  const somebody = entities.filter((one) => {
    const { sign } = shapeOf(one.kind);
    const far = Math.hypot(one.x - bot.x, one.y - bot.y, one.z - bot.z);
    return sign !== undefined && sign !== "stand" && far <= NEAR;
  });
  const near = firstOf(somebody, bot)
    .slice(0, NAMED)
    .map((one) => {
      const named = one.name !== "";
      const what = named && one.kind !== "" ? inWords(one.kind).toLowerCase() : undefined;
      return {
        id: one.id,
        called: shortened(calledOf(one)),
        named,
        what,
        where: whereFrom(bot, one),
      };
    });
  return { near, more: somebody.length - near.length };
}

/** When there's nobody. */
export const nobodyNear = (bot: string) => `${bot} sees nobody within ${NEAR} blocks.`;

/** What's there and isn't shown, because there's more than the picture holds. */
function leftOutLine({ leftOut }: LiveViewState): string | undefined {
  const parts = [
    leftOut.entities > 0 ? `${leftOut.entities} farther creatures and things` : undefined,
    leftOut.sections > 0 ? "some of the farther blocks" : undefined,
  ].filter((part) => part !== undefined);
  return parts.length === 0 ? undefined : `Not shown: ${parts.join(" and ")}.`;
}
