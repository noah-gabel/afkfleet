// Worlds that are made up, told as an agent would: with every block no open side shows as hidden.
import { AIR, HIDDEN, MISSING } from "../form/caps";
import type { BlockEntity, Bot, Entity, Message, Name, OutlineBox } from "../form/message";
import { CELLS, type Section, sectionOf } from "../form/section";
import type { Telling } from "./writer";

/** A picture's 25 chunks around the middle one, the nearest first. */
const CHUNK_ORDER: readonly (readonly [number, number])[] = [-2, -1, 0, 1, 2]
  .flatMap((x) => [-2, -1, 0, 1, 2].map((z) => [x, z] as const))
  .sort(([ax, az], [bx, bz]) => ax * ax + az * az - (bx * bx + bz * bz));

/** A world: the state at a place, `air`, or nothing where the agent doesn't know. */
export interface MadeUpWorld {
  readonly dimension: string;
  /** Its lowest section and how many there are. */
  readonly lowest: number;
  readonly sections: number;
  readonly center: { readonly x: number; readonly z: number };
  readonly radius: 1 | 2;
  /** Its states in their codes' order, then the kinds of its entities and block entities. */
  readonly names: readonly Name[];
  state(x: number, y: number, z: number): string | undefined;
  /** Every block is told by its name, also one that no open side shows. */
  readonly tellsAll?: boolean;
  /** Chunks that the agent doesn't have yet. */
  readonly without?: readonly (readonly [number, number])[];
  readonly bot: Bot;
  readonly entities: readonly Entity[];
  readonly blockEntities: readonly BlockEntity[];
}

export const CUBE: OutlineBox = [0, 0, 0, 32, 32, 32];

/** Whether a state fills its place, so that one can't see past it. */
const isSolid = (names: ReadonlyMap<string, Name>, state: string | undefined): boolean => {
  const name = state === undefined ? undefined : names.get(state);
  return (
    name?.outline.length === 1 &&
    name.outline[0]?.join() === CUBE.join() &&
    !/glass|leaves/.test(name.text)
  );
};

/** One chunk's sections, as they'd be told. */
function chunkOf(world: MadeUpWorld, cx: number, cz: number, marks: number): [number, Section][] {
  const codes = new Map(world.names.map(({ text }, n) => [text, n + marks]));
  const names = new Map(world.names.map((name) => [name.text, name]));
  const low = world.lowest * 16;
  const high = low + world.sections * 16;
  const solid = (x: number, y: number, z: number) =>
    y < low || y >= high ? y < low : isSolid(names, world.state(x, y, z));
  const sections: [number, Section][] = [];
  for (let n = 0; n < world.sections; n += 1) {
    const own = new Uint16Array(CELLS);
    for (let cell = 0; cell < CELLS; cell += 1) {
      const x = cx * 16 + (cell & 15);
      const y = low + n * 16 + (cell >> 8);
      const z = cz * 16 + ((cell >> 4) & 15);
      const state = world.state(x, y, z);
      if (state === undefined) {
        own[cell] = MISSING;
      } else if (state === "air") {
        own[cell] = AIR;
      } else {
        const closed =
          marks > HIDDEN &&
          world.tellsAll !== true &&
          solid(x, y - 1, z) &&
          solid(x, y + 1, z) &&
          solid(x, y, z - 1) &&
          solid(x, y, z + 1) &&
          solid(x - 1, y, z) &&
          solid(x + 1, y, z);
        const code = codes.get(state);
        if (code === undefined) {
          throw new Error(`the made-up world has no name for ${state}`);
        }
        own[cell] = closed ? HIDDEN : code;
      }
    }
    const section = sectionOf(own);
    if (section.kind !== "one" || section.code !== AIR) {
      sections.push([world.lowest + n, section]);
    }
  }
  return sections;
}

/** A world that works out each of its blocks once, though each is asked for up to seven times. */
function remembering(world: MadeUpWorld): MadeUpWorld {
  const known = new Map<number, string | undefined>();
  const state = (x: number, y: number, z: number) => {
    const key = ((y + 512) * 1024 + (z & 1023)) * 1024 + (x & 1023);
    if (!known.has(key)) {
      known.set(key, world.state(x, y, z));
    }
    return known.get(key);
  };
  return { ...world, state };
}

/** The messages of a world's picture, in the order an agent tells them: the nearest chunk first. */
export function tellWorld(told: MadeUpWorld, telling: Telling, marks: number): Uint8Array[] {
  const world = remembering(told);
  const area = {
    center: world.center,
    radius: world.radius,
    lowest: world.lowest,
    sections: world.sections,
  };
  const dimension = { name: world.dimension, lowest: world.lowest, sections: world.sections };
  const messages: Message[] = [{ kind: "begin", dimension, area }];
  for (let from = 0; from < world.names.length; from += 512) {
    messages.push({ kind: "names", names: world.names.slice(from, from + 512) });
  }
  for (const [dx, dz] of CHUNK_ORDER) {
    if (Math.max(Math.abs(dx), Math.abs(dz)) > world.radius) {
      continue;
    }
    const at = { x: world.center.x + dx, z: world.center.z + dz };
    if (world.without?.some(([x, z]) => x === at.x && z === at.z) !== true) {
      messages.push({ kind: "chunk", at, sections: chunkOf(world, at.x, at.z, marks) });
    }
  }
  messages.push(
    { kind: "block_entities", leftOut: 0, gone: [], seen: world.blockEntities },
    movesOf(world),
  );
  return messages.map((message) => telling.tell(message));
}

/** A message of positions that tells a world's bot and all its entities. */
export function movesOf(
  world: Pick<MadeUpWorld, "bot" | "entities">,
  more: Partial<Extract<Message, { kind: "moves" }>> = {},
): Message {
  return {
    kind: "moves",
    bot: world.bot,
    jumped: true,
    whole: true,
    leftOut: 0,
    gone: [],
    seen: world.entities,
    moved: [],
    ...more,
  };
}

/**
 * The same world somewhere else: everything in it stands so many blocks farther on. Its chunks and
 * sections are where it is now, so blocks that aren't a multiple of 16 cut it anew.
 */
export function shifted(
  world: Omit<MadeUpWorld, "without">,
  [dx, dy, dz]: readonly [number, number, number],
): MadeUpWorld {
  const { center, bot } = world;
  return {
    ...world,
    lowest: world.lowest + (dy >> 4),
    center: { x: center.x + (dx >> 4), z: center.z + (dz >> 4) },
    state: (x, y, z) => world.state(x - dx, y - dy, z - dz),
    bot: { ...bot, x: bot.x + dx, y: bot.y + dy, z: bot.z + dz },
    entities: world.entities.map((one) => {
      const { spot } = one;
      // A spot is told in 64ths of a block.
      const [x, y, z] = [spot.x + dx * 64, spot.y + dy * 64, spot.z + dz * 64];
      return { ...one, spot: { ...spot, x, y, z } };
    }),
    blockEntities: world.blockEntities.map((one) => ({
      ...one,
      at: { x: one.at.x + dx, y: one.at.y + dy, z: one.at.z + dz },
    })),
  };
}
