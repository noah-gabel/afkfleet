// What the app says about somebody's play, the same in both ways of showing it. Every end says what the bot does
// next, as its state has it at that moment, and never more than the app can know. Below Manage nothing of it says
// where the bot is.
import { FARM_WORLD } from "../shared/world/post";
import { jobDoing } from "../shared/world/turns";
import type { Bot } from "../shared/world/types";
import {
  type After,
  afterOf,
  BAN_SAYS,
  GAME_NAME,
  isPayoutWaiting,
  type Over,
  offOf,
  type ViewWorld,
} from "../shared/world/viewing";

/** Before the game can frighten anybody with it, and while they play. */
export const CHAT_NOTICE =
  "Your game will say that chat messages can't be verified. That's expected here.";
export const CHAT_MEANS =
  "Your game says that chat messages can't be verified. That's expected, and nothing is wrong: it talks to the server through afkfleet, and others may see a mark on your messages.";
/** For so many games the sentence stands there, where the tuning panel says it goes after a while. */
export const NOTICE_GAMES = 3;

/** What somebody has to know before they play as `name`, whatever their launcher is signed in with. */
export const WHO_YOU_ARE = (name: string): string =>
  `Whichever account your launcher is signed in with, you'll play as ${name}.`;
export const IF_YOU_DIE = (name: string): string =>
  `If you die in the game, it's ${name} that dies. What happens to its items is the server's rule.`;
/** What the person's own game can't do through a Bedrock bot (D7-view-and-takeover.md, "What the prototype pretends"). */
export const ONLY_CHESTS =
  "It's a Bedrock bot, so only chests and menus like them open in your game.";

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

/** `40 blocks from its spot`, `20 blocks below its spot`: straight down is away as well. */
export function offWords(bot: Bot): string {
  const { flat, down } = offOf(bot);
  const deep = Math.abs(down);
  const side = down > 0 ? "below" : "above";
  if (deep <= 1) {
    return `${blocks(flat)} from its spot`;
  }
  return flat <= 1
    ? `${blocks(deep)} ${side} its spot`
    : `${blocks(flat)} from its spot, and ${deep} ${side} it`;
}

/** Whether the bot's job sells, for what's said of it. */
export const sells = ({ turns }: Bot): boolean =>
  turns !== null && jobDoing(turns.plan) === "Selling";

/** Who reads it, and what's known to them. */
export interface Reader {
  me: string;
  clock: number;
  /** Below Manage nothing says where. */
  manages: boolean;
  /** The server's preset has names for its worlds. */
  isNamed: boolean;
}

export interface Result {
  after: After;
  how: Over["how"];
  /** How it ended, where that wasn't the person's own doing; null where it was. */
  ended: string | null;
  /** What the server itself said to that. */
  server: string | null;
  /** Where that leaves the bot and its job. */
  what: string | null;
  /** What the person can do about it, where that isn't a button. */
  todo: string | null;
  /** A payout fell due and waits. */
  payout: string | null;
  /** The person can go back in. */
  offersAgain: boolean;
  /** What its job lacks is in its own bag. */
  offersMove: boolean;
  /** Its job goes on, or is about to. */
  isWell: boolean;
  /** The person ended it themselves, in the app or in their game. */
  isOwn: boolean;
}

/** How it ended, by whom, and what the server said; as the bot is by now. */
function endWords(over: Over, bot: Bot, { me }: Reader): string | null {
  const { name } = bot;
  const isBack = bot.state === "online";
  switch (over.how) {
    case "given":
    case "died":
      return null;
    case "not-mine":
      return `You gave ${name} back, since ${GAME_NAME} isn't your Minecraft.`;
    case "taken":
      return over.by === bot.sharedBy
        ? `${over.by} took ${name} back.`
        : `${over.by} ended your game as ${name}.`;
    case "stalled":
      return `Your game's connection didn't come back, so ${name} was given back.`;
    case "passing":
      return isBack
        ? `HugoSMP restarted. ${name} has joined it again by itself.`
        : `HugoSMP restarted. ${name} joins again by itself.`;
    case "login":
      return bot.endedBy === "login"
        ? `Somebody joined with ${name}'s account. It waits until you start it again.`
        : `Somebody joined with ${name}'s account, and that ended your game.`;
    case "ban":
      return bot.endedBy === "ban"
        ? `HugoSMP refused ${name}. It said:`
        : `HugoSMP refused ${name}, and that ended your game. It said:`;
    case "stopped":
      return `${over.by === null || over.by === me ? "You" : over.by} stopped ${name}, and that ended your game.`;
    case "restarted":
      return `${over.by === null || over.by === me ? "You" : over.by} restarted ${name}, and that ended your game.`;
    case "right":
      return `Your right to play as ${name} was taken away.`;
    case "fleet":
      return `Your fleet's server couldn't be reached, so ${name}'s machine gave it back.`;
    case "closed":
      return `afkfleet was closed, and that ended your game as ${name}.`;
    case "updated":
      return `afkfleet was updated, and that ended your game as ${name}.`;
    case "faster":
      return `${over.by} began to play as ${name} a moment before you.`;
  }
}

const TODO: Partial<Record<Over["how"], string>> = {
  "not-mine":
    "See which account your launcher is signed in with, and play again. If nobody on this PC is that player, tell an admin of your fleet.",
  ban: "It stays off until somebody starts it again. If it's refused for good, starting it doesn't help.",
};

/** Where the bot is and what its job does now, for who may know both. */
function whereWords(bot: Bot, after: After, { manages, isNamed }: Reader): string | null {
  const { name, turns } = bot;
  const waits = "Its job waits until somebody brings it back.";
  switch (after) {
    case "spot":
      return turns?.isNewSpot === true
        ? `This is ${name}'s spot now. Its job goes on here, if there's something to do here.`
        : turns?.goesOnAt == null
          ? `${name} is on its spot, and its job goes on.`
          : `${name} is on its spot. Its job goes on in a few seconds.`;
    case "none":
      return `${name} is free again. It goes on where you left it.`;
    case "walking":
      // How far it still is changes with every step.
      return `${name} walks back to its spot. Its job goes on once it's there.`;
    case "off":
      return manages
        ? `${name} is ${offWords(bot)}. ${waits}`
        : `${name} isn't on its spot. ${waits}`;
    case "world":
      return !manages
        ? `${name} isn't on its spot. ${waits}`
        : isNamed
          ? `${name} is in the ${turns?.world === FARM_WORLD ? "farm world" : "lobby"}. Its job waits until somebody brings it back to the farm world.`
          : `${name} is in another world. ${waits}`;
    case "tool":
      return `${name} needs sweet berries in its first slot. Its job waits until they're there.`;
    case "stopped":
      return bot.endedBy === undefined
        ? `${name} has left the server, and does nothing until somebody starts it.`
        : null;
    case "gone":
      return null;
  }
}

/** What waits for a bot that's on its way back, by what's known of it meanwhile. */
function onceBack(bot: Bot, view: ViewWorld, reader: Reader): string | null {
  if (bot.state !== "reconnecting" && bot.state !== "starting") {
    return null;
  }
  const after = afterOf({ ...bot, state: "online" }, view);
  return after === "spot" || after === "none"
    ? "Its job goes on once it's back."
    : (whereWords(bot, after, reader)?.replace("Its job waits", "Its job then waits") ?? null);
}

/** What `reader` is told of the last game; null where there's nothing, or where it was somebody else's. */
export function resultOf(bot: Bot, view: ViewWorld, reader: Reader): Result | null {
  const { over } = view;
  if (over === null || over.whose !== reader.me || over.readBy.includes(reader.me)) {
    return null;
  }
  if (over.how !== "right" && !reader.manages) {
    return null;
  }
  const after = afterOf(bot, view);
  const { how } = over;
  const own = how === "given" || how === "died" || how === "not-mine";
  const nothing: Result = {
    after,
    how,
    ended: endWords(over, bot, reader),
    server: how === "ban" ? BAN_SAYS : null,
    what: null,
    todo: null,
    payout: null,
    offersAgain: false,
    offersMove: false,
    isWell: false,
    // What Stop and Restart end by the person's own hand names nobody.
    isOwn:
      own ||
      how === "closed" ||
      how === "updated" ||
      ((how === "stopped" || how === "restarted") && over.by === null),
  };
  if (how === "right") {
    // Whoever may no longer play as it has no business with where it stands, or with what it does next.
    return { ...nothing, isOwn: false };
  }
  if (bot.state === "taken") {
    const by = bot.playedBy ?? "Somebody";
    return {
      ...nothing,
      what: `${by} plays as ${bot.name} now. You can once ${by} gives it back, or you take it back.`,
    };
  }
  const isAtSpawn = how === "died" && view.isAtSpawn;
  const waits = isPayoutWaiting(bot, reader.clock);
  return {
    ...nothing,
    what: isAtSpawn
      ? `${bot.name} died, and came back to life where the server puts everybody. Its job waits until somebody brings it back.`
      : (whereWords(bot, after, reader) ?? onceBack(bot, view, reader)),
    todo: how === "ban" && bot.endedBy === undefined ? null : (TODO[how] ?? null),
    payout: waits
      ? `A payout is waiting. It's made once ${bot.name} is back${reader.isNamed ? " in the farm world" : ""}.`
      : null,
    offersAgain: ["off", "world", "tool"].includes(after) || how === "not-mine",
    offersMove: after === "tool",
    isWell: ["spot", "none", "walking"].includes(after) && how !== "not-mine",
  };
}

/** What stopping or restarting `bot` does while somebody plays as it, before it's done. */
export function endsGameWords(bot: Bot, what: "stop" | "restart"): string {
  const whose = bot.playedBy === undefined ? "your" : `${bot.playedBy}'s`;
  const { name } = bot;
  return what === "restart"
    ? `This ends ${whose} game. ${name} leaves the server and joins it again${
        bot.turns?.plan.post === undefined
          ? ", and its job goes on."
          : ". Its job goes on if it's on its spot then."
      }`
    : sells(bot)
      ? `This ends ${whose} game. ${name} leaves the server and stops selling until somebody starts it.`
      : `This ends ${whose} game. ${name} leaves the server until somebody starts it.`;
}

/** Where the picture comes from, said once in plain words: nobody has to know what a machine is here. */
export const MACHINE = (name: string): string =>
  `${name}'s machine is the computer in the fleet that keeps ${name} online.`;

/** What the picture doesn't show, for whoever wonders: one text for each edition. */
export function leftOut(
  bot: Bot,
  kind: "picture" | "map" | "both",
  showsHidden: boolean,
): readonly string[] {
  const isBedrock = bot.edition === "bedrock";
  const drawn =
    kind === "both"
      ? isBedrock
        ? "afkfleet draws both pictures itself. Everybody is a plain box or a dot, with what they are written beside it: a Bedrock server doesn't tell a view their names."
        : "afkfleet draws both pictures itself. Everybody is a plain box or a dot with their name, and chests and signs are plain boxes too."
      : kind === "map"
        ? "afkfleet draws this map itself, from above: a colour for each block, and a dot for everybody."
        : isBedrock
          ? "afkfleet draws this picture itself. Everybody is a plain box, with what they are written over it: a Bedrock server doesn't tell a view their names."
          : "afkfleet draws this picture itself. Everybody is a plain box with their name over it, and chests and signs are plain boxes too.";
  return [
    drawn,
    ...(kind === "map" && isBedrock
      ? ["A Bedrock server doesn't tell a view who's who, so there are no names."]
      : []),
    // D7-2, in the user's words nearly: servers send made-up blocks where nobody can see.
    ...(kind === "picture"
      ? []
      : [
          `The map shows only what's open to the sky or to ${bot.name}. Nothing inside rock is drawn: servers send made-up blocks there.`,
        ]),
    kind === "both"
      ? "They leave out light, rain, water that flows, things on the ground, and what others wear or hold."
      : "It leaves out light, rain, water that flows, things on the ground, and what others wear or hold.",
    ...(isBedrock && kind !== "map"
      ? ["A few blocks look like another one, and item frames are missing."]
      : []),
    showsHidden
      ? "Players the game hides, such as invisible ones, are shown here."
      : "Players the game hides, such as invisible ones, are left out here as well.",
    MACHINE(bot.name),
  ];
}
