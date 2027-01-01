// Worlds that are made up, told as an agent would (ADR-0076, F10): the places a way leads to from
// the bot, those with open sky straight above, and the blocks beside either. Anything else is
// hidden, air in a closed cave too.
import { AIR, HIDDEN, MARKS, MISSING } from "../form/caps";
import type { Area, BlockEntity, Bot, Entity, Message, Name, OutlineBox } from "../form/message";
import { CELLS, codeIn, type Section, sectionOf } from "../form/section";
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
  /** All of it is told, also what nobody could see: as no agent does, and the view can't know. */
  readonly tellsAll?: boolean;
  /** Chunks that the agent doesn't have yet. */
  readonly without?: readonly (readonly [number, number])[];
  readonly bot: Bot;
  readonly entities: readonly Entity[];
  readonly blockEntities: readonly BlockEntity[];
}

export const CUBE: OutlineBox = [0, 0, 0, 32, 32, 32];

/** Whether a way leads through a block, and whether one sees the ground below it from above. */
const CLOSED = 0;
const ROOF = 1;
const CLEAR = 2;

function opensTo({ text, outline }: Name): number {
  if (/^minecraft:lava/.test(text)) {
    return CLOSED;
  }
  if (/glass|leaves/.test(text)) {
    return CLEAR;
  }
  if (outline.length === 1 && outline[0]?.join() === CUBE.join()) {
    return CLOSED;
  }
  return outline.some(([ax, , az, bx, , bz]) => ax === 0 && az === 0 && bx === 32 && bz === 32)
    ? ROOF
    : CLEAR;
}

/** A world's blocks in an agent's hands: each is asked for once. */
class Held {
  private readonly area: Area;
  private readonly size: number;
  private readonly high: number;
  private readonly codes: Uint16Array;
  /** The places that are open to the bot or to the sky. */
  private readonly open: Uint8Array;
  /** Whether the bot's way leads under the world. Over it all is open in any case. */
  private under = false;
  private readonly tellsAll: boolean;

  constructor(world: MadeUpWorld) {
    this.area = areaOf(world);
    this.size = (2 * world.radius + 1) * 16;
    this.high = world.sections * 16;
    this.codes = new Uint16Array(this.size ** 2 * this.high);
    this.open = new Uint8Array(this.codes.length);
    this.tellsAll = world.tellsAll === true;
    const named = new Map(world.names.map(({ text }, n) => [text, n + MARKS]));
    const [west, low, north] = this.corner;
    for (let at = 0; at < this.codes.length; at += 1) {
      const [x, y, z] = [
        west + (at % this.size),
        low + Math.floor(at / this.size ** 2),
        north + (Math.floor(at / this.size) % this.size),
      ];
      if (world.without?.some(([cx, cz]) => cx === x >> 4 && cz === z >> 4) !== true) {
        const state = world.state(x, y, z);
        const code =
          state === undefined ? MISSING : state === "air" ? AIR : (named.get(state) ?? HIDDEN);
        if (code === HIDDEN) {
          throw new Error(`the made-up world has no name for ${state}`);
        }
        this.codes[at] = code;
      }
    }
    if (!this.tellsAll) {
      const ways = Uint8Array.of(CLOSED, CLEAR, CLOSED, ...world.names.map(opensTo));
      this.light(ways);
      this.walk(ways, world.bot);
    }
  }

  private get corner(): readonly [number, number, number] {
    const { center, radius, lowest } = this.area;
    return [(center.x - radius) * 16, lowest * 16, (center.z - radius) * 16];
  }

  /** From the sky straight down, and into what ends it. */
  private light(ways: Uint8Array): void {
    const layer = this.size ** 2;
    for (let column = 0; column < layer; column += 1) {
      for (let y = this.high - 1; y >= 0; y -= 1) {
        const way = ways[this.codes[y * layer + column] ?? MISSING];
        if (way !== CLOSED) {
          this.open[y * layer + column] = 1;
        }
        if (way !== CLEAR) {
          break;
        }
      }
    }
  }

  /**
   * From the bot's feet, or the place above them, to all that's joined to it. Nothing closes the
   * room over and under the world, so a way that leads there comes in again wherever it can.
   */
  private walk(ways: Uint8Array, bot: Bot): void {
    const found = new Uint8Array(this.codes.length);
    const layer = this.size ** 2;
    const places: number[] = [];
    const left = new Set<number>();
    const add = (at: number): boolean => {
      if (found[at] !== 1 && ways[this.codes[at] ?? MISSING] !== CLOSED) {
        found[at] = 1;
        this.open[at] = 1;
        places.push(at);
      }
      return found[at] === 1;
    };
    /** Out of the world, and in again from its lowest or its highest layer on. */
    const leave = (end: number) => {
      if (!left.has(end)) {
        left.add(end);
        for (let column = 0; column < layer; column += 1) {
          add(end + column);
        }
      }
    };
    const highest = this.codes.length - layer;
    const [x, z] = [Math.floor(bot.x), Math.floor(bot.z)];
    for (const y of [Math.floor(bot.y), Math.floor(bot.y) + 1]) {
      const at = this.at(x, y, z);
      const over = y - this.corner[1];
      if (over < 0 || over >= this.high) {
        leave(over < 0 ? 0 : highest);
        break;
      }
      if (at !== undefined && add(at)) {
        break;
      }
    }
    for (let n = 0; n < places.length; n += 1) {
      const at = places[n] ?? 0;
      if (at < layer) {
        leave(0);
      }
      if (at >= highest) {
        leave(highest);
      }
      this.beside(at).forEach(add);
    }
    this.under = left.has(0);
  }

  /** Whether it's told what's at a place: it's open, or something beside it is. */
  private isTold(at: number): boolean {
    const layer = this.size ** 2;
    return (
      this.open[at] === 1 ||
      at >= this.codes.length - layer ||
      (at < layer && this.under) ||
      this.beside(at).some((one) => this.open[one] === 1)
    );
  }

  private at(x: number, y: number, z: number): number | undefined {
    const [west, low, north] = this.corner;
    const [dx, dy, dz] = [x - west, y - low, z - north];
    const has = Math.min(dx, dy, dz) >= 0 && Math.max(dx, dz) < this.size && dy < this.high;
    return has ? (dy * this.size + dz) * this.size + dx : undefined;
  }

  private beside(at: number): number[] {
    const { size } = this;
    const [x, z] = [at % size, Math.floor(at / size) % size];
    return [
      ...(z > 0 ? [at - size] : []),
      ...(z < size - 1 ? [at + size] : []),
      ...(x > 0 ? [at - 1] : []),
      ...(x < size - 1 ? [at + 1] : []),
      ...[at - size ** 2, at + size ** 2].filter((one) => one >= 0 && one < this.codes.length),
    ];
  }

  /** A section as it's told. */
  section(cx: number, y: number, cz: number): Section {
    const own = new Uint16Array(CELLS);
    for (let cell = 0; cell < CELLS; cell += 1) {
      const at =
        this.at(cx * 16 + (cell & 15), y * 16 + (cell >> 8), cz * 16 + ((cell >> 4) & 15)) ?? 0;
      const code = this.codes[at] ?? MISSING;
      own[cell] = code === MISSING || this.tellsAll || this.isTold(at) ? code : HIDDEN;
    }
    return sectionOf(own);
  }
}

/** A world's area: all of its height, so that what has open sky above it is known. */
function areaOf({ center, radius, lowest, sections }: MadeUpWorld): Area {
  return { center, radius, lowest, sections };
}

/** The chunks an agent has of a world, the nearest first. */
function chunksOf({ center, radius, without }: MadeUpWorld): { x: number; z: number }[] {
  return CHUNK_ORDER.filter(([dx, dz]) => Math.max(Math.abs(dx), Math.abs(dz)) <= radius)
    .map(([dx, dz]) => ({ x: center.x + dx, z: center.z + dz }))
    .filter((at) => without?.some(([x, z]) => x === at.x && z === at.z) !== true);
}

const heightsOf = ({ lowest, sections }: MadeUpWorld) =>
  Array.from({ length: sections }, (_, n) => lowest + n);

/** The messages of a world's picture, in the order an agent tells them: the nearest chunk first. */
export function tellWorld(world: MadeUpWorld, telling: Telling): Uint8Array[] {
  const held = new Held(world);
  const dimension = { name: world.dimension, lowest: world.lowest, sections: world.sections };
  const messages: Message[] = [{ kind: "begin", dimension, area: areaOf(world) }];
  for (let from = 0; from < world.names.length; from += 512) {
    messages.push({ kind: "names", names: world.names.slice(from, from + 512) });
  }
  for (const at of chunksOf(world)) {
    const sections = heightsOf(world)
      .map((y): [number, Section] => [y, held.section(at.x, y, at.z)])
      .filter(([, section]) => section.kind !== "one" || section.code !== AIR);
    messages.push({ kind: "chunk", at, sections });
  }
  messages.push(
    { kind: "block_entities", leftOut: 0, gone: [], seen: world.blockEntities },
    movesOf(world),
  );
  return messages.map((message) => telling.tell(message));
}

/** What's told once a world has become another one: each place that's told otherwise. */
export function changesOf(before: MadeUpWorld, after: MadeUpWorld): Message {
  const [was, is] = [new Held(before), new Held(after)];
  const changes = chunksOf(after)
    .sort((one, other) => one.x - other.x || one.z - other.z)
    .flatMap((chunk) =>
      heightsOf(after).flatMap((y) => {
        const [old, now] = [was, is].map((held) => held.section(chunk.x, y, chunk.z));
        const told = (section: Section | undefined, cell: number) =>
          section === undefined ? MISSING : codeIn(section, cell);
        const all = Array.from({ length: CELLS }, (_, cell) => cell);
        const cells = all.filter((cell) => told(old, cell) !== told(now, cell));
        const codes = Uint16Array.from(cells, (cell) => told(now, cell));
        return cells.length === 0
          ? []
          : [{ chunk, y, now: { cells: Uint16Array.from(cells), codes } }];
      }),
    );
  return { kind: "changes", changes };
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
