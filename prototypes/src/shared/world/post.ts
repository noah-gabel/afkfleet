// A job's spot (D3-10): whether the bot is there, and what moves it away. A restart of the fake server
// puts it into a lobby, another world, and sends it back after a while; anything else that moves it
// leaves it where it is, since a bot never walks back by itself.
import type { BotTurns, Post, Spot } from "./turnTypes";

export const FARM_WORLD = "farmworld";
const LOBBY = "lobby";

/** The block it looks at from `at`. */
const looksAt = ({ x, y, z }: Spot): Spot => ({
  x: Math.floor(x),
  y: Math.floor(y),
  z: Math.floor(z) - 2,
});

/** What a spot would be here and now: where it stands, or the block it looks at. */
export function hereOf(run: Pick<BotTurns, "at" | "world">, block: boolean) {
  return { world: run.world, spot: block ? looksAt(run.at) : run.at };
}

/** A new spot, here and now, with the user's own defaults: a block of room, and ten seconds. */
export function postHere(run: Pick<BotTurns, "at" | "world">, block: boolean): Post {
  return { ...hereOf(run, block), block, room: 1, waitS: 10 };
}

/** Coordinates are never compared exactly: they can be decimals. */
const CLOSE = 0.001;

/** Whether `run` has the bot where its job belongs; a job without a spot is at home everywhere. */
export function isOnSpot(run: BotTurns): boolean {
  const { post } = run.plan;
  if (post === undefined) {
    return true;
  }
  const { world, spot } = hereOf(run, post.block);
  const isNear = (axis: keyof Spot) => Math.abs(spot[axis] - post.spot[axis]) <= post.room + CLOSE;
  return world === post.world && isNear("x") && isNear("y") && isNear("z");
}

/** A server's restart: the bot stands in the lobby until `backAt`. */
export function inLobby(run: BotTurns, backAt: number): BotTurns {
  return {
    ...run,
    world: LOBBY,
    at: { x: 0.5, y: 65, z: 0.5 },
    away: { world: run.away?.world ?? run.world, at: run.away?.at ?? run.at, backAt },
  };
}

/** Something pushed it a few blocks: water, a mob, a person. */
export function movedOff(run: BotTurns): BotTurns {
  return run.away !== null
    ? run
    : {
        ...run,
        away: { world: run.world, at: run.at, backAt: null },
        at: { ...run.at, x: run.at.x + 14, z: run.at.z + 6 },
      };
}

/** D9: a command took it to the server's spawn, far from where it was. */
export const atSpawn = (run: BotTurns): BotTurns => ({
  ...run,
  away: run.away ?? { world: run.world, at: run.at, backAt: null },
  at: { x: 0.5, y: 65, z: 0.5 },
});

/** Back to where it was before, by the server or by a person's hand. */
export function putBack(run: BotTurns): BotTurns {
  return run.away === null ? run : { ...run, world: run.away.world, at: run.away.at, away: null };
}
