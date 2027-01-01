// The live view's own few words (Plan.md P18.9). How its states read in a bot's room is the
// holder's: it gets them typed (`state.ts`). A name here may be a Minecraft server's text, cleaned
// when it was read and shown as plain text.
import type { Scene, SceneEntity } from "./core/protocol";
import type { Big, LiveViewState } from "./state";

/** The view itself, and its two parts. */
export const LIVE_VIEW = "Live view";
export const EYES_LABEL = "The bot's eyes";
export const MAP_LABEL = "Map, north up";
/** What the small picture is called in its corner. */
export const EYES_SHORT = "Eyes";
export const MAP_SHORT = "Map";
export const EYES_HELP =
  "Drag or press the arrow keys to look around. The bot doesn't turn. Press Home to look where it looks, M to swap the two pictures.";
export const LOOK_BACK = "Look where the bot looks";

/** The button that makes the other picture the big one. */
export function swapTo(big: Big): string {
  return big === "eyes" ? "Show the bot's eyes big" : "Show the map big";
}

/** Where north is on the map. */
export const NORTH_MARK = "N";

/** What the two looks that aren't blocks mean. */
export const KEY_UNSEEN = "Not shown: nobody can see in there";
export const KEY_UNKNOWN = "Not known yet";

/** What to know about what's shown; nothing while all is well. */
export function noticeOf(state: LiveViewState): string | undefined {
  switch (state.picture.kind) {
    case "waiting":
      return "Waiting for the first picture.";
    case "building":
      return "The picture is still coming in.";
    case "behind":
      return "This picture is old: a part of what came next is missing.";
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

/** Why there's only the map; nothing while the eyes are there. */
export function eyesNotice(state: LiveViewState): string | undefined {
  switch (state.eyes) {
    case "unavailable":
      return "This PC can't draw the bot's eyes, so there's only the map.";
    case "lost":
      return "The graphics card stopped drawing. The map goes on.";
    case "covered":
      return "The bot's head is in a block, so its eyes see nothing.";
    case "starting":
    case "shown":
      return undefined;
  }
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

/** Where the bot stands and how it looks, for who can't see it. */
export function standsAt({ bot, world }: Scene): string {
  const [x, y, z] = [bot.x, bot.y, bot.z].map(Math.floor);
  return `The bot stands at ${x}, ${y}, ${z} in ${inWords(world).toLowerCase()} and looks ${wayOf(bot.yaw)}${pitchOf(bot.pitch)}.`;
}

/** How many of who is near are named. */
const NAMED = 8;

/** Who is near the bot, the nearest first. */
export function whoIsNear({ bot, entities }: Scene): string {
  const far = (one: SceneEntity) => Math.hypot(one.x - bot.x, one.y - bot.y, one.z - bot.z);
  const near = [...entities].sort((one, next) => far(one) - far(next));
  if (near.length === 0) {
    return "Nobody is near.";
  }
  const named = near.slice(0, NAMED).map((one) => {
    const blocks = Math.round(far(one));
    const kind = one.name !== "" && one.kind !== "" ? ` (${inWords(one.kind).toLowerCase()})` : "";
    const way = wayOf((Math.atan2(bot.x - one.x, one.z - bot.z) * 180) / Math.PI);
    const where =
      blocks === 0 ? "right here" : `${blocks} ${blocks === 1 ? "block" : "blocks"} ${way}`;
    return `${calledOf(one)}${kind}, ${where}`;
  });
  const more = near.length - named.length;
  return `Near it: ${named.join("; ")}${more > 0 ? `; and ${more} more` : ""}.`;
}

/** What's there and isn't shown, because there's more than the picture holds. */
export function leftOutLine({ leftOut }: LiveViewState): string | undefined {
  const parts = [
    leftOut.entities > 0 ? `${leftOut.entities} farther creatures and things` : undefined,
    leftOut.sections > 0 ? "some of the farther blocks" : undefined,
  ].filter((part) => part !== undefined);
  return parts.length === 0 ? undefined : `Not shown: ${parts.join(" and ")}.`;
}
