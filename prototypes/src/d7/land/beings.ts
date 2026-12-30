// Who's in the picture at a moment: the bot, the players, the animals and the mobs, each with its name and where
// it stands. All three options draw the same ones, and all of it follows from the world and the time.
import { FARM_WORLD } from "../../shared/world/post";
import type { Bot, World } from "../../shared/world/types";
import { PLAYED, type ViewWorld, walkedTo } from "../../shared/world/viewing";
import type { Being } from "./blocks";
import { farmHeight, type LandId, landOf } from "./land";

export interface Seen {
  id: string;
  kind: Being;
  /** What it's called: a player's name, a name somebody gave it, or only what it is. */
  name: string;
  /** A name of the server's own, which anybody can choose: a player's, or one that was given to it. */
  isNamed: boolean;
  x: number;
  y: number;
  z: number;
  /** Which way it looks: 0 is north, a quarter turn is west. */
  yaw: number;
}

export interface Scene {
  land: LandId;
  /** The time everything in it is at, and how many seconds that lies behind the bot's own. */
  now: number;
  late: number;
  bot: Seen;
  /** How far down it looks. */
  pitch: number;
  /** Everybody else, the nearest first. */
  others: readonly Seen[];
  /** The middle of the block its job belongs to; null in another world, or where the job has no spot. */
  spot: { x: number; y: number; z: number } | null;
  /** Its job goes on: then the bushes in front of it are picked. */
  isPicked: boolean;
}

/** The bot looks down at the bush in front of it. */
const PITCH = -0.42;
/** Who stands behind it when the topic opens, who comes, and who's there without being seen. */
const NEIGHBOUR = "Fieldmouse";
const STRANGER = "NightOwl";
const UNSEEN = "Quillfox";
const FARM_GROUND = 64;
/** A mob can be called anything, by anybody: also what the app says itself. */
const LIKE_THE_APP = "This PC can't draw the view";
const LONG_NAME = "Longname".repeat(25);
const CROWD = 100;

/** The way from one place to the next, as something walks it. */
interface Way {
  points: readonly (readonly [x: number, z: number])[];
  /** Blocks a second. */
  pace: number;
}
const TO_THE_BOT: Way = {
  points: [
    [131.6, -270],
    [132.2, -286],
    [133.4, -294.6],
  ],
  pace: 3.4,
};
const INTO_THE_FARM: Way = {
  points: [
    [127.5, -276],
    [131.4, -285],
    [129.4, -289],
    [136.4, -292.8],
  ],
  pace: 2,
};

/** Where something is after `gone` seconds on `way`, and which way it looks. */
function along({ points, pace }: Way, gone: number): { x: number; z: number; yaw: number } {
  let left = gone * pace;
  let yaw = 0;
  for (const [at, [x, z]] of points.entries()) {
    const next = points[at + 1];
    if (next === undefined) {
      return { x, z, yaw };
    }
    const long = Math.hypot(next[0] - x, next[1] - z);
    yaw = Math.atan2(x - next[0], z - next[1]);
    if (left < long) {
      const part = left / long;
      return { x: x + (next[0] - x) * part, z: z + (next[1] - z) * part, yaw };
    }
    left -= long;
  }
  return { x: 0, z: 0, yaw };
}

/** Which way one looks who looks from here to there. */
const towards = (from: { x: number; z: number }, to: { x: number; z: number }): number =>
  Math.atan2(from.x - to.x, from.z - to.z);

function farmers(view: ViewWorld, bot: Seen, now: number, showsHidden: boolean): readonly Seen[] {
  const y = FARM_GROUND;
  const all: Seen[] = [
    {
      id: "cow",
      kind: "cow",
      name: "Cow",
      isNamed: false,
      x: 153 + Math.sin(now / 13) * 3,
      y,
      z: -297 + Math.cos(now / 17) * 4,
      yaw: Math.sin(now / 9) * 2.4,
    },
  ];
  if (!view.isAlone) {
    const mouse = {
      x: 131.9 + Math.sin(now / 7) * 0.5,
      z: -291.5 + Math.sin(now / 11) * 0.35,
    };
    all.push({
      id: "mouse",
      kind: "player",
      name: NEIGHBOUR,
      isNamed: true,
      ...mouse,
      y,
      yaw: towards(mouse, bot) + Math.sin(now / 3) * 0.3,
    });
  }
  if (view.playerSince !== null) {
    const at = along(TO_THE_BOT, now - view.playerSince);
    all.push({ id: "stranger", kind: "player", name: STRANGER, isNamed: true, ...at, y });
  }
  if (view.hiddenSince !== null && showsHidden) {
    const at = { x: 129.2, z: -297.4 };
    const yaw = towards(at, bot);
    all.push({ id: "unseen", kind: "hidden", name: UNSEEN, isNamed: true, ...at, y, yaw });
  }
  if (view.mobSince !== null) {
    const at = along(INTO_THE_FARM, now - view.mobSince);
    all.push({ id: "mob", kind: "zombie", name: "Zombie", isNamed: false, ...at, y });
  }
  return [...all, ...oddOnes(view)];
}

/** Those the panel puts there to see what a name can do. */
function oddOnes({ odd }: ViewWorld): readonly Seen[] {
  const y = FARM_GROUND;
  const all: Seen[] = [];
  if (odd.includes("words")) {
    const at = { x: 133.6, y, z: -293.2, yaw: 0.4 };
    all.push({ id: "odd-words", kind: "zombie", name: LIKE_THE_APP, isNamed: true, ...at });
  }
  if (odd.includes("long")) {
    const at = { x: 129.6, y, z: -293.6, yaw: -0.3 };
    all.push({ id: "odd-long", kind: "player", name: LONG_NAME, isNamed: true, ...at });
  }
  if (odd.includes("crowd")) {
    for (let one = 0; one < CROWD; one += 1) {
      const [far, turn] = [2.6 + (one / CROWD) * 11, one * 2.4];
      const [x, z] = [131 + Math.sin(turn) * far, -297 + Math.cos(turn) * far];
      const name = `Shop sign ${one + 1}`;
      all.push({
        id: `stand-${one}`,
        kind: "stand",
        name,
        isNamed: true,
        x,
        y: farmHeight(x, z) + 1,
        z,
        yaw: turn,
      });
    }
  }
  return all;
}

function visitors(now: number): readonly Seen[] {
  const at = (id: string, name: string, x: number, z: number): Seen => {
    const place = { x: x + Math.sin(now / 5 + x) * 1.2, z: z + Math.cos(now / 6 + z) * 1.2 };
    const yaw = Math.sin(now / 4 + x) * 3;
    return { id, kind: "player", name, isNamed: true, ...place, y: 65, yaw };
  };
  return [at("one", "Trader22", 6, -4), at("two", "PixelPia", -5, -7), at("three", "Oakley", 3, 8)];
}

const farFrom = (bot: Seen, one: Seen): number =>
  Math.hypot(one.x - bot.x, one.y - bot.y, one.z - bot.z);

/** What there's to see around the bot at `now`, in real seconds. */
export function sceneAt(
  world: World,
  at: number,
  late: number,
  showsHidden: boolean,
  /** So many blocks around the bot are told: whoever is further away is neither drawn nor named. */
  reach: number,
): Scene | null {
  const now = at - late;
  const { view } = world;
  const bot = world.bots.find(({ name }) => name === PLAYED);
  if (view === null || bot === undefined || bot.turns === null) {
    return null;
  }
  const { turns } = bot;
  const isUnder = turns.world === FARM_WORLD && turns.at.y < farmHeight(turns.at.x, turns.at.z);
  const land = isUnder ? "hole" : landOf(turns.world);
  const { walk } = view;
  const isWalking = walk !== null && land === "farm" && now < walk.since + walk.takes;
  // Somebody else who plays as it doesn't stand still.
  const roams = bot.state === "taken" && !isWalking && !isUnder;
  const stands = {
    x: turns.at.x + (roams ? Math.sin(now / 2.3) * 1.4 : 0),
    y: turns.at.y,
    z: turns.at.z + (roams ? 1.2 + Math.cos(now / 3.1) * 1.2 : 0),
  };
  const place = isWalking ? walkedTo(walk, now) : stands;
  const self: Seen = {
    id: "bot",
    kind: "bot",
    name: bot.name,
    isNamed: true,
    ...place,
    yaw: isWalking ? towards(walk.from, walk.to) : roams ? Math.sin(now / 2) * 2 : 0,
  };
  const post = turns.plan.post;
  const there = land === "lobby" ? visitors(now) : farmers(view, self, now, showsHidden);
  return {
    land,
    now,
    late,
    bot: self,
    pitch: isWalking || land !== "farm" ? 0 : PITCH,
    others: there
      .filter((one) => farFrom(self, one) <= reach)
      .map((one) =>
        // On Bedrock the view knows what somebody is, and no names (spike S7).
        bot.edition === "bedrock" && (one.isNamed || one.kind === "player")
          ? { ...one, name: WHAT[one.kind], isNamed: false }
          : one,
      )
      .toSorted((one, other) => farFrom(self, one) - farFrom(self, other)),
    spot:
      post === undefined || post.world !== turns.world
        ? null
        : spotOf(post.spot, post.block, FARM_GROUND),
    isPicked: isAtWork(bot),
  };
}

/** What each is, where nobody knows its name. */
const WHAT: Readonly<Record<Being, string>> = {
  player: "Player",
  bot: "Bot",
  hidden: "Player",
  zombie: "Zombie",
  cow: "Cow",
  stand: "Armour stand",
};

/** Where somebody stands who's on the spot: the job may keep the block it looks at, two in front of it. */
const spotOf = (spot: { x: number; z: number }, isBlock: boolean, y: number) => ({
  x: isBlock ? Math.floor(spot.x) + 0.5 : spot.x,
  y,
  z: isBlock ? Math.floor(spot.z) + 2.5 : spot.z,
});

const isAtWork = ({ state, turns }: Bot): boolean =>
  state === "online" && turns !== null && turns.offAt === null && turns.lacks === undefined;

/** The longest name that's shown whole, and how many have theirs in a picture. */
const LONGEST = 32;
const NAMES_SHOWN = 12;
const isPlayer = ({ kind }: Seen): boolean => kind === "player" || kind === "hidden";
/** Whose names a picture shows: the nearest, and players before a hundred signs that somebody put there. */
export const namedIn = ({ others }: Scene): readonly Seen[] =>
  [...others.filter(isPlayer), ...others.filter((one) => !isPlayer(one))].slice(0, NAMES_SHOWN);
/** A name as it's shown: whoever chose it chose its length too. */
export const shortName = (name: string): string => {
  const signs = [...name];
  return signs.length <= LONGEST ? name : `${signs.slice(0, LONGEST).join("")}…`;
};

/** Somebody near the bot, in words. */
export interface Near {
  id: string;
  /** The server's own name for it, or null where there's none: then `what` stands alone. */
  name: string | null;
  /** `a player`, `a zombie named`; empty before a player's name. */
  what: string;
  /** `6 blocks behind it`. */
  where: string;
}

const blocks = (many: number): string => `${many} ${many === 1 ? "block" : "blocks"}`;

/** Where `one` is as the bot stands and looks. */
function whereIs(bot: Seen, one: Seen): string {
  const [east, south] = [one.x - bot.x, one.z - bot.z];
  const flat = Math.round(Math.hypot(east, south));
  const up = Math.round(one.y - bot.y);
  const height = Math.abs(up) < 2 ? "" : `${blocks(Math.abs(up))} ${up > 0 ? "above" : "below"} it`;
  if (flat < 2) {
    return height === "" ? "right beside it" : height;
  }
  const front = -east * Math.sin(bot.yaw) - south * Math.cos(bot.yaw);
  const right = east * Math.cos(bot.yaw) - south * Math.sin(bot.yaw);
  const side =
    Math.abs(front) >= Math.abs(right)
      ? front > 0
        ? "in front of it"
        : "behind it"
      : right > 0
        ? "to its right"
        : "to its left";
  return `${blocks(flat)} ${side}${height === "" ? "" : `, ${height}`}`;
}

function nearOf(bot: Seen, one: Seen): Near {
  const kind = WHAT[one.kind].toLowerCase();
  const article = kind === "armour stand" ? "an" : "a";
  const where = `${whereIs(bot, one)}${one.kind === "hidden" ? ", invisible" : ""}`;
  return {
    id: one.id,
    name: one.isNamed ? shortName(one.name) : null,
    what: one.isNamed ? (isPlayer(one) ? "" : `${article} ${kind} named`) : `${article} ${kind}`,
    where,
  };
}

/**
 * Who's within `reach` blocks of the bot, in words: players first, then mobs that hurt and what somebody gave a
 * name. Animals without one are left out: a farm is full of them. `isEmpty`: no player is.
 */
export function whoIsNear(
  { bot, others }: Scene,
  reach: number,
  most: number,
): { near: readonly Near[]; more: number; isEmpty: boolean } {
  const within = others.filter((one) => Math.hypot(one.x - bot.x, one.z - bot.z) <= reach);
  const players = within.filter(isPlayer);
  const rest = within.filter((one) => !isPlayer(one) && (one.isNamed || one.kind === "zombie"));
  const all = [...players, ...rest];
  return {
    near: all.slice(0, most).map((one) => nearOf(bot, one)),
    more: Math.max(0, all.length - most),
    isEmpty: players.length === 0,
  };
}

/** The same in one line, for whoever hears it. */
export function nearWords(scene: Scene, reach: number): string {
  const { near, more, isEmpty } = whoIsNear(scene, reach, 5);
  const said = near.map(({ name, what, where }) =>
    [what, name]
      .filter((part) => part !== null && part !== "")
      .join(" ")
      .concat(`, ${where}`),
  );
  return [
    ...(isEmpty ? [`${scene.bot.name} sees nobody within ${reach} blocks`] : []),
    ...said,
    ...(more === 0 ? [] : [`and ${more} more`]),
  ]
    .join("; ")
    .concat(".");
}
