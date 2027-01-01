// A message's inflated bytes as what they say: fleet-core's `message.rs` table, `area.rs`,
// `name.rs` and `thing.rs`. Any bytes give a message or an error, and a list is never given more
// room than its bytes justify. Nothing here is logged or shown as an error: a message says where
// a bot stands (ADR-0063).
import {
  FIRST_SKIPPABLE,
  MAX_BLOCK_ENTITIES,
  MAX_BOXES,
  MAX_CHUNKS,
  MAX_DETAIL_BYTES,
  MAX_DETAILS,
  MAX_ENTITIES,
  MAX_ENTITY_NAME,
  MAX_INFLATED,
  MAX_NAME,
  MAX_NAMES_A_MESSAGE,
  MAX_SECTIONS,
  VERSION,
} from "./caps";
import { notAllowed, Refused, type Result, reading } from "./errors";
import { Reader } from "./reader";
import { CELLS, type Cells, readSection, type Section } from "./section";
import { cleaned } from "./text";

/** A chunk's place, counted in chunks: x to the east, z to the south. */
export interface ChunkPos {
  readonly x: number;
  readonly z: number;
}

/** A block's place. */
export interface BlockPos {
  readonly x: number;
  readonly y: number;
  readonly z: number;
}

/** The dimension a picture shows. */
export interface Dimension {
  /** An identifier, `minecraft:unknown` for one this release can't read. */
  readonly name: string;
  /** Its lowest section, and how many it has. */
  readonly lowest: number;
  readonly sections: number;
}

/** What part of the dimension a picture shows. */
export interface Area {
  readonly center: ChunkPos;
  /** How many chunks to every side of the middle one. */
  readonly radius: 1 | 2;
  /** The lowest section that's shown, and how many are. */
  readonly lowest: number;
  readonly sections: number;
}

/** A box of a block's outline, in 1/32 of a block: its lowest corner, then its highest. */
export type OutlineBox = readonly [number, number, number, number, number, number];

/** A block state or a kind of entity or block entity; no text for a state nobody can name. */
export interface Name {
  readonly text: string;
  readonly outline: readonly OutlineBox[];
}

/** Where an entity is, in 1/64 of a block, and where it looks, in 1/256 of a turn. */
export interface Spot {
  readonly x: number;
  readonly y: number;
  readonly z: number;
  readonly body: number;
  readonly head: number;
  readonly pitch: number;
}

/** An open place's entries: a later release's sign text, banner or equipment, by its tag. */
export type Details = ReadonlyMap<number, Uint8Array>;

export interface Entity {
  readonly id: number;
  /** Its kind's code. */
  readonly kind: number;
  /** A server's text, cleaned; empty for none. Shown as text, never as HTML. */
  readonly name: string;
  /** In 1/64 of a block. */
  readonly width: number;
  readonly height: number;
  readonly spot: Spot;
  readonly details: Details;
}

export interface Moved {
  readonly id: number;
  readonly spot: Spot;
}

export interface BlockEntity {
  readonly at: BlockPos;
  readonly kind: number;
  readonly details: Details;
}

/** The bot itself: exact, in blocks and degrees. */
export interface Bot {
  readonly id: number;
  readonly x: number;
  readonly y: number;
  readonly z: number;
  /** 0 looks south, 90 west. */
  readonly yaw: number;
  /** -90 looks up, 90 down. */
  readonly pitch: number;
}

/** What changed in a section: some cells, or all of it. */
export interface Change {
  readonly chunk: ChunkPos;
  readonly y: number;
  readonly now: Section | Cells;
}

export type Message =
  | { readonly kind: "begin" | "enter"; readonly dimension: Dimension; readonly area: Area }
  | { readonly kind: "area"; readonly area: Area }
  | { readonly kind: "names"; readonly names: readonly Name[] }
  | {
      readonly kind: "chunk";
      readonly at: ChunkPos;
      /** From the lowest up; a shown section that isn't there is air. */
      readonly sections: readonly (readonly [number, Section])[];
    }
  | { readonly kind: "chunks_gone"; readonly gone: readonly ChunkPos[] }
  | { readonly kind: "changes"; readonly changes: readonly Change[] }
  | {
      readonly kind: "moves";
      readonly bot: Bot;
      readonly jumped: boolean;
      readonly whole: boolean;
      readonly leftOut: number;
      readonly gone: readonly number[];
      readonly seen: readonly Entity[];
      readonly moved: readonly Moved[];
    }
  | {
      readonly kind: "block_entities";
      readonly leftOut: number;
      readonly gone: readonly BlockPos[];
      readonly seen: readonly BlockEntity[];
    }
  /** A later release's, which only adds to the picture. It takes its place in it. */
  | { readonly kind: "skipped" };

/** A message, whose picture it is, and its place in it. */
export interface Packet {
  readonly picture: number;
  readonly place: number;
  readonly message: Message;
}

/** The lowest and the highest section a Minecraft dimension can have. */
const LOWEST = -127;
const HIGHEST = 126;
/** The chunks whose blocks 32 bits can name. */
const FARTHEST = 2 ** 27;

const IDENTIFIER = /^[a-z0-9_.-]+:[a-z0-9_./-]+$/;
const UNKNOWN_DIMENSION = "minecraft:unknown";
const STATE_NAME = /^[a-z0-9_\-./:[\]=,]+$/;
const UNKNOWN_NAME: Name = { text: "", outline: [] };
const NO_DETAILS: Details = new Map();

const JUMPED = 1;
const WHOLE = 2;

/** Whether each of `list` is above the one before it. */
function rises<T>(list: ArrayLike<T>, above: (next: T, one: T) => boolean): boolean {
  for (let n = 1; n < list.length; n += 1) {
    if (!above(list[n] as T, list[n - 1] as T)) {
      return false;
    }
  }
  return true;
}

function readChunkPos(from: Reader): ChunkPos {
  const x = from.signed();
  const z = from.signed();
  if (x < -FARTHEST || x >= FARTHEST || z < -FARTHEST || z >= FARTHEST) {
    throw notAllowed("chunk");
  }
  return { x, z };
}

function readBlockPos(from: Reader): BlockPos {
  return { x: from.signed(), y: from.signed(), z: from.signed() };
}

function readDimension(from: Reader): Dimension {
  const text = from.text("dimension", 128);
  const lowest = from.signed();
  const sections = from.short();
  if (
    sections === 0 ||
    lowest < LOWEST ||
    lowest > HIGHEST ||
    lowest + sections > HIGHEST + 1
  ) {
    throw notAllowed("dimension");
  }
  return { name: IDENTIFIER.test(text) ? text : UNKNOWN_DIMENSION, lowest, sections };
}

function readArea(from: Reader): Area {
  const center = readChunkPos(from);
  const radius = from.byte();
  const lowest = from.signed();
  const sections = from.byte();
  if (
    (radius !== 1 && radius !== 2) ||
    sections === 0 ||
    sections > MAX_SECTIONS ||
    lowest < LOWEST ||
    lowest > HIGHEST ||
    lowest + sections > HIGHEST + 1
  ) {
    throw notAllowed("area");
  }
  return { center, radius, lowest, sections };
}

function readBox(from: Reader): OutlineBox {
  const box: OutlineBox = [
    from.signedByte(),
    from.signedByte(),
    from.signedByte(),
    from.signedByte(),
    from.signedByte(),
    from.signedByte(),
  ];
  if (box[0] > box[3] || box[1] > box[4] || box[2] > box[5]) {
    throw notAllowed("outline_box");
  }
  return box;
}

function readName(from: Reader): Name {
  const text = from.text("name", MAX_NAME);
  const outline = from.list("outline_box", MAX_BOXES, 6, readBox);
  // A later release may write names with other characters: this one can't draw those, and goes on
  // with the picture. Their blocks are missing.
  return STATE_NAME.test(text) ? { text, outline } : UNKNOWN_NAME;
}

function readDetails(from: Reader): Details {
  const count = from.count("details", MAX_DETAILS, 2);
  if (count === 0) {
    return NO_DETAILS;
  }
  const details = new Map<number, Uint8Array>();
  let last = -1;
  let held = 0;
  for (let n = 0; n < count; n += 1) {
    const tag = from.byte();
    const length = from.count("details", MAX_DETAIL_BYTES, 1);
    held += length;
    if (tag <= last || held > MAX_DETAIL_BYTES) {
      throw notAllowed("details");
    }
    details.set(tag, from.take(length));
    last = tag;
  }
  return details;
}

function readSpot(from: Reader): Spot {
  return {
    x: from.signed(),
    y: from.signed(),
    z: from.signed(),
    body: from.byte(),
    head: from.byte(),
    pitch: from.byte(),
  };
}

function readEntity(from: Reader): Entity {
  const id = from.signed();
  const kind = from.short();
  const text = from.text("text", 4 * MAX_ENTITY_NAME);
  if ([...text].length > MAX_ENTITY_NAME) {
    throw notAllowed("text");
  }
  return {
    id,
    kind,
    name: cleaned(text, MAX_ENTITY_NAME),
    width: from.short(),
    height: from.short(),
    spot: readSpot(from),
    details: readDetails(from),
  };
}

function readBot(from: Reader): Bot {
  const bot: Bot = {
    id: from.signed(),
    x: from.f64(),
    y: from.f64(),
    z: from.f64(),
    yaw: from.f32(),
    pitch: from.f32(),
  };
  if (![bot.x, bot.y, bot.z, bot.yaw, bot.pitch].every(Number.isFinite)) {
    throw notAllowed("position");
  }
  return bot;
}

function readChange(from: Reader): Change {
  const chunk = readChunkPos(from);
  const y = from.signed();
  const count = from.count("cell", CELLS, 3);
  if (count === 0) {
    return { chunk, y, now: readSection(from) };
  }
  const cells = new Uint16Array(count);
  const codes = new Uint16Array(count);
  for (let n = 0; n < count; n += 1) {
    const cell = from.two();
    if (cell >= CELLS) {
      throw notAllowed("cell");
    }
    cells[n] = cell;
    codes[n] = from.short();
  }
  if (!rises(cells, (next, one) => next > one)) {
    throw notAllowed("cell");
  }
  return { chunk, y, now: { cells, codes } };
}

function readMoves(from: Reader): Message {
  const bot = readBot(from);
  const flags = from.byte();
  if ((flags & ~(JUMPED | WHOLE)) !== 0) {
    throw notAllowed("flags");
  }
  return {
    kind: "moves",
    bot,
    jumped: (flags & JUMPED) !== 0,
    whole: (flags & WHOLE) !== 0,
    leftOut: from.var(),
    gone: from.list("entity", MAX_ENTITIES, 1, (one) => one.signed()),
    // An id, a kind, no name, two sizes, a spot of 6 bytes and no details.
    seen: from.list("entity", MAX_ENTITIES, 12, readEntity),
    moved: from.list("entity", MAX_ENTITIES, 7, (one) => ({
      id: one.signed(),
      spot: readSpot(one),
    })),
  };
}

function readMessage(kind: number, from: Reader): Message {
  switch (kind) {
    case 1: {
      const version = from.byte();
      if (version !== VERSION) {
        throw new Refused({ kind: "other_version", version });
      }
      return { kind: "begin", dimension: readDimension(from), area: readArea(from) };
    }
    case 2:
      return { kind: "enter", dimension: readDimension(from), area: readArea(from) };
    case 3:
      return { kind: "area", area: readArea(from) };
    case 4:
      return { kind: "names", names: from.list("name", MAX_NAMES_A_MESSAGE, 2, readName) };
    case 5: {
      const at = readChunkPos(from);
      const sections = from.list(
        "section",
        MAX_SECTIONS,
        3,
        (one) => [one.signed(), readSection(one)] as const,
      );
      if (!rises(sections, ([next], [one]) => next > one)) {
        throw notAllowed("chunk");
      }
      return { kind: "chunk", at, sections };
    }
    case 6:
      return { kind: "chunks_gone", gone: from.list("chunk", MAX_CHUNKS, 2, readChunkPos) };
    case 7: {
      const all = MAX_CHUNKS * MAX_SECTIONS;
      return { kind: "changes", changes: from.list("section", all, 6, readChange) };
    }
    case 8:
      return readMoves(from);
    case 9:
      return {
        kind: "block_entities",
        leftOut: from.var(),
        gone: from.list("block_entity", MAX_BLOCK_ENTITIES, 3, readBlockPos),
        seen: from.list("block_entity", MAX_BLOCK_ENTITIES, 5, (one) => ({
          at: readBlockPos(one),
          kind: one.short(),
          details: readDetails(one),
        })),
      };
    default:
      throw new Refused({ kind: "unknown_kind", message: kind });
  }
}

/** Reads one message. */
export function decode(bytes: Uint8Array): Result<Packet> {
  return reading(() => {
    if (bytes.length > MAX_INFLATED) {
      throw new Refused({ kind: "too_long", bytes: bytes.length });
    }
    const from = new Reader(bytes);
    const kind = from.byte();
    const picture = from.four();
    const place = from.four();
    if (kind >= FIRST_SKIPPABLE) {
      return { picture, place, message: { kind: "skipped" } };
    }
    const message = readMessage(kind, from);
    from.end();
    return { picture, place, message };
  });
}
