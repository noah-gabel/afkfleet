// Who's in the picture at a moment: the bot, the players, the cow and a mob, each with its name and where it
// stands. All three options draw the same ones, and all of it follows from the world and the time.
import type { Bot, World } from "../../shared/world/types";
import { PLAYED, type ViewWorld, walkedTo } from "../../shared/world/viewing";
import type { Being } from "./blocks";
import { type LandId, landOf } from "./land";

export interface Seen {
  id: string;
  kind: Being;
  name: string;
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
  others: readonly Seen[];
  /** The middle of the block its job belongs to; null in another world, or where the job has no spot. */
  spot: { x: number; y: number; z: number } | null;
  /** Its job goes on: then the bushes in front of it are picked. */
  isPicked: boolean;
}

/** The bot looks down at the bush in front of it. */
const PITCH = -0.42;
/** Who stands behind it when the topic opens, and how far. */
const NEIGHBOUR = "Fieldmouse";
const STRANGER = "NightOwl";
const FARM_GROUND = 64;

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

function farmers(view: ViewWorld, bot: Seen, now: number): readonly Seen[] {
  const y = FARM_GROUND;
  const mouse = {
    x: 131.9 + Math.sin(now / 7) * 0.5,
    z: -291.5 + Math.sin(now / 11) * 0.35,
  };
  const all: Seen[] = [
    {
      id: "mouse",
      kind: "player",
      name: NEIGHBOUR,
      ...mouse,
      y,
      yaw: towards(mouse, bot) + Math.sin(now / 3) * 0.3,
    },
    {
      id: "cow",
      kind: "cow",
      name: "Cow",
      x: 153 + Math.sin(now / 13) * 3,
      y,
      z: -297 + Math.cos(now / 17) * 4,
      yaw: Math.sin(now / 9) * 2.4,
    },
  ];
  if (view.playerSince !== null) {
    const at = along(TO_THE_BOT, now - view.playerSince);
    all.push({ id: "stranger", kind: "player", name: STRANGER, ...at, y });
  }
  if (view.mobSince !== null) {
    const at = along(INTO_THE_FARM, now - view.mobSince);
    all.push({ id: "mob", kind: "zombie", name: "Zombie", ...at, y });
  }
  return all;
}

function visitors(now: number): readonly Seen[] {
  const at = (id: string, name: string, x: number, z: number): Seen => {
    const place = { x: x + Math.sin(now / 5 + x) * 1.2, z: z + Math.cos(now / 6 + z) * 1.2 };
    return { id, kind: "player", name, ...place, y: 65, yaw: Math.sin(now / 4 + x) * 3 };
  };
  return [at("one", "Trader22", 6, -4), at("two", "PixelPia", -5, -7), at("three", "Oakley", 3, 8)];
}

/** What there's to see around the bot at `now`, in real seconds. */
export function sceneAt(world: World, at: number, late: number): Scene | null {
  const now = at - late;
  const { view } = world;
  const bot = world.bots.find(({ name }) => name === PLAYED);
  if (view === null || bot === undefined || bot.turns === null) {
    return null;
  }
  const { turns } = bot;
  const land = landOf(turns.world);
  const { walk } = view;
  const isWalking = walk !== null && land === "farm" && now < walk.since + walk.takes;
  // Somebody else who plays as it doesn't stand still.
  const roams = bot.state === "taken" && !isWalking;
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
    ...place,
    yaw: isWalking ? towards(walk.from, walk.to) : roams ? Math.sin(now / 2) * 2 : 0,
  };
  const post = turns.plan.post;
  return {
    land,
    now,
    late,
    bot: self,
    pitch: isWalking || land === "lobby" ? 0 : PITCH,
    others: (land === "farm" ? farmers(view, self, now) : visitors(now)).map((one) =>
      // On Bedrock the view knows what somebody is, and no names (spike S7).
      bot.edition === "bedrock" && one.kind === "player" ? { ...one, name: "Player" } : one,
    ),
    spot:
      post === undefined || post.world !== turns.world
        ? null
        : spotOf(post.spot, post.block, FARM_GROUND),
    isPicked: isAtWork(bot),
  };
}

/** Where somebody stands who's on the spot: the job may keep the block it looks at, two in front of it. */
const spotOf = (spot: { x: number; z: number }, isBlock: boolean, y: number) => ({
  x: isBlock ? Math.floor(spot.x) + 0.5 : spot.x,
  y,
  z: isBlock ? Math.floor(spot.z) + 2.5 : spot.z,
});

const isAtWork = ({ state, turns }: Bot): boolean =>
  state === "online" && turns !== null && turns.offAt === null && turns.lacks === undefined;

/** What somebody hears who doesn't see the picture: who's near the bot, the nearest first. */
export function nearWords({ bot, others }: Scene): string {
  const near = others
    .map((one) => ({ one, far: Math.round(Math.hypot(one.x - bot.x, one.z - bot.z)) }))
    .filter(({ far }) => far <= 32)
    .toSorted((one, other) => one.far - other.far)
    .map(({ one, far }) => `${one.name}, ${far} ${far === 1 ? "block" : "blocks"} away`);
  return near.length === 0 ? "Nobody is near." : `Near it: ${near.join("; ")}.`;
}
