// Puts a picture together from its messages, by the rules of fleet-core's `viewer.rs`, with two of
// its own (ADR-0078):
//
// - **A refused message changes nothing** of what the viewer holds, except that it's behind: every
//   part is looked at before the first is taken.
// - It remembers which sections look different since it was last asked, for whoever draws them.
import { AIR, MARKS, MAX_BLOCK_ENTITIES, MAX_ENTITIES, MAX_NAMES, MISSING } from "./caps";
import type { FormError, Part, Result } from "./errors";
import {
  type Area,
  type BlockEntity,
  type BlockPos,
  type Bot,
  type Change,
  type ChunkPos,
  type Dimension,
  decode,
  type Entity,
  type Message,
  type Name,
  type Packet,
} from "./message";
import {
  ALL_AIR,
  type Cells,
  codeIn,
  highest,
  highestIn,
  type Section,
  withCells,
} from "./section";

/**
 * Whether a viewer has what the agent told: `waiting` before its first picture, `following` while
 * it took every message of one, `behind` once it missed one. Behind, it ignores everything until
 * the next picture begins.
 */
export type Standing = "waiting" | "following" | "behind";

/** What a viewer has at a place. Missing is never drawn as air. */
export type Seen =
  | { readonly kind: "missing" }
  | { readonly kind: "air" }
  | { readonly kind: "hidden" }
  | { readonly kind: "block"; readonly name: Name };

/** A section's place: its chunk's, and its height in sections. */
export interface SectionPos {
  readonly x: number;
  readonly y: number;
  readonly z: number;
}

/** A chunk's sections by their height. One that's shown and isn't there is air. */
type Sections = ReadonlyMap<number, Section>;

/** What the last message of positions told beside its lists. */
interface Told {
  readonly bot: Bot;
  readonly jumped: boolean;
  readonly whole: boolean;
  readonly leftOut: number;
}

const SEEN_MISSING: Seen = { kind: "missing" };
const SEEN_AIR: Seen = { kind: "air" };
const SEEN_HIDDEN: Seen = { kind: "hidden" };

export function chunkKey(x: number, z: number): string {
  return `${x},${z}`;
}

export function sectionKey({ x, y, z }: SectionPos): string {
  return `${x},${y},${z}`;
}

function blockKey({ x, y, z }: BlockPos): string {
  return `${x},${y},${z}`;
}

function misfit(part: Part): FormError {
  return { kind: "does_not_fit", part };
}

/** Whether an area holds a chunk. */
export function hasChunk(area: Area, { x, z }: ChunkPos): boolean {
  return Math.abs(x - area.center.x) <= area.radius && Math.abs(z - area.center.z) <= area.radius;
}

/** Whether an area shows a height, in sections. */
export function hasHeight(area: Area, y: number): boolean {
  return y >= area.lowest && y < area.lowest + area.sections;
}

export class Viewer {
  private readonly marks: number;
  private picture = 0;
  /** The place of the message it needs next. */
  private next = 0;
  private stands: Standing = "waiting";
  private shownDimension: Dimension | undefined;
  private shownArea: Area | undefined;
  private told: Told | undefined;
  private blockEntitiesLeftOut = 0;
  private named: Name[] = [];
  private chunks = new Map<string, Sections>();
  private known = new Map<number, Entity>();
  private knownBlocks = new Map<string, BlockEntity>();
  private touched = new Map<string, SectionPos>();

  /** `marks` is how many codes are marks; the names start behind them. */
  constructor(marks: number = MARKS) {
    this.marks = marks;
  }

  /** Takes a message's inflated bytes, and answers where that leaves it or why it refused. */
  take(bytes: Uint8Array): Result<Standing> {
    const read = decode(bytes);
    const refused = read.ok ? this.apply(read.value) : read.error;
    if (refused === undefined) {
      return { ok: true, value: this.stands };
    }
    this.fallBehind();
    return { ok: false, error: refused };
  }

  /** A message of its picture couldn't be read or didn't fit. */
  fallBehind(): void {
    if (this.stands === "following") {
      this.stands = "behind";
    }
  }

  /** Takes a message that was read. A message that doesn't fit is answered, and changes nothing. */
  apply({ picture, place, message }: Packet): FormError | undefined {
    if (message.kind === "begin") {
      this.forget();
      this.named = [];
      this.stands = "following";
      this.picture = picture;
      this.next = (place + 1) >>> 0;
      this.shownDimension = message.dimension;
      this.shownArea = message.area;
      return undefined;
    }
    if (this.stands !== "following") {
      return undefined;
    }
    if (picture !== this.picture || place !== this.next) {
      this.stands = "behind";
      return undefined;
    }
    const refused = this.misfit(message);
    if (refused === undefined) {
      this.next = (place + 1) >>> 0;
      this.adopt(message);
    }
    return refused;
  }

  /** Everything of one world goes; the names stay, which are the picture's. */
  private forget(): void {
    this.touchEverything();
    this.chunks.clear();
    this.told = undefined;
    this.known.clear();
    this.knownBlocks.clear();
    this.blockEntitiesLeftOut = 0;
  }

  /** Why a message doesn't fit the picture, looked at before any of it is taken. */
  private misfit(message: Message): FormError | undefined {
    switch (message.kind) {
      case "names":
        return this.named.length + message.names.length > MAX_NAMES ? misfit("name") : undefined;
      case "chunk": {
        const area = this.shownArea;
        if (
          area === undefined ||
          !hasChunk(area, message.at) ||
          !message.sections.every(([y]) => hasHeight(area, y))
        ) {
          return misfit("chunk");
        }
        return message.sections.every(([, section]) => this.knows(highestIn(section)))
          ? undefined
          : misfit("code");
      }
      case "changes":
        for (const change of message.changes) {
          const refused = this.misfitOfChange(change);
          if (refused !== undefined) {
            return refused;
          }
        }
        return undefined;
      case "moves": {
        const seen = new Set<number>();
        for (const entity of message.seen) {
          if (!this.knows(entity.kind)) {
            return misfit("code");
          }
          seen.add(entity.id);
        }
        const gone = new Set(message.gone);
        const stays = (id: number) => this.known.has(id) && !gone.has(id);
        if (!message.moved.every(({ id }) => seen.has(id) || stays(id))) {
          return misfit("entity");
        }
        return this.count(this.known, gone, seen) > MAX_ENTITIES ? misfit("entity") : undefined;
      }
      case "block_entities": {
        if (!message.seen.every(({ kind }) => this.knows(kind))) {
          return misfit("code");
        }
        const gone = new Set(message.gone.map(blockKey));
        const seen = new Set(message.seen.map(({ at }) => blockKey(at)));
        return this.count(this.knownBlocks, gone, seen) > MAX_BLOCK_ENTITIES
          ? misfit("block_entity")
          : undefined;
      }
      default:
        return undefined;
    }
  }

  /** How many there will be of `known` once `gone` went and `seen` came. */
  private count<K>(
    known: ReadonlyMap<K, unknown>,
    gone: ReadonlySet<K>,
    seen: ReadonlySet<K>,
  ): number {
    let count = known.size;
    for (const key of gone) {
      count -= known.has(key) ? 1 : 0;
    }
    for (const key of seen) {
      count += known.has(key) && !gone.has(key) ? 0 : 1;
    }
    return count;
  }

  private misfitOfChange({ chunk, y, now }: Change): FormError | undefined {
    if (!this.knows("kind" in now ? highestIn(now) : highest(now.codes))) {
      return misfit("code");
    }
    const area = this.shownArea;
    const shown = area !== undefined && hasChunk(area, chunk) && hasHeight(area, y);
    return shown && this.chunks.has(chunkKey(chunk.x, chunk.z)) ? undefined : misfit("section");
  }

  /** Whether the picture named a code, or it's a mark. */
  private knows(code: number): boolean {
    return code < this.marks + this.named.length;
  }

  /** Takes a message that fits. */
  private adopt(message: Message): void {
    switch (message.kind) {
      case "enter":
        this.forget();
        this.shownDimension = message.dimension;
        this.shownArea = message.area;
        break;
      case "area":
        this.moveTo(message.area);
        break;
      case "names":
        this.named.push(...message.names);
        break;
      case "chunk":
        this.chunks.set(chunkKey(message.at.x, message.at.z), new Map(message.sections));
        this.touchChunk(message.at);
        break;
      case "chunks_gone":
        for (const at of message.gone) {
          if (this.chunks.delete(chunkKey(at.x, at.z))) {
            this.touchChunk(at);
          }
        }
        break;
      case "changes":
        for (const change of message.changes) {
          this.change(change);
        }
        break;
      case "moves":
        for (const id of message.gone) {
          this.known.delete(id);
        }
        for (const entity of message.seen) {
          this.known.set(entity.id, entity);
        }
        for (const { id, spot } of message.moved) {
          const entity = this.known.get(id);
          if (entity !== undefined) {
            this.known.set(id, { ...entity, spot });
          }
        }
        this.told = {
          bot: message.bot,
          jumped: message.jumped,
          whole: message.whole,
          leftOut: message.leftOut,
        };
        break;
      case "block_entities":
        for (const at of message.gone) {
          this.knownBlocks.delete(blockKey(at));
        }
        for (const one of message.seen) {
          this.knownBlocks.set(blockKey(one.at), one);
        }
        this.blockEntitiesLeftOut = message.leftOut;
        break;
      case "begin":
      case "skipped":
        break;
    }
  }

  private moveTo(area: Area): void {
    const before = this.shownArea;
    // What was the edge of the picture may have a neighbour now, and the other way round.
    this.touchEverything();
    const same = before?.lowest === area.lowest && before.sections === area.sections;
    for (const key of this.chunks.keys()) {
      if (!same || !hasChunk(area, chunkOf(key))) {
        this.chunks.delete(key);
      }
    }
    this.shownArea = area;
    this.touchEverything();
  }

  private change({ chunk, y, now }: Change): void {
    const key = chunkKey(chunk.x, chunk.z);
    const sections = new Map(this.chunks.get(key));
    const whole = "kind" in now;
    sections.set(y, whole ? now : withCells(sections.get(y) ?? ALL_AIR, now));
    this.chunks.set(key, sections);
    this.touch({ x: chunk.x, y, z: chunk.z }, whole ? undefined : now);
  }

  /** A section looks different, and so may the ones beside it: all, or those its cells touch. */
  private touch(at: SectionPos, changed: Cells | undefined): void {
    const { x, y, z } = at;
    const has = (on: (cell: number) => boolean) => changed === undefined || changed.cells.some(on);
    const near: SectionPos[] = [at];
    if (has((cell) => cell >> 8 === 0)) near.push({ x, y: y - 1, z });
    if (has((cell) => cell >> 8 === 15)) near.push({ x, y: y + 1, z });
    if (has((cell) => ((cell >> 4) & 15) === 0)) near.push({ x, y, z: z - 1 });
    if (has((cell) => ((cell >> 4) & 15) === 15)) near.push({ x, y, z: z + 1 });
    if (has((cell) => (cell & 15) === 0)) near.push({ x: x - 1, y, z });
    if (has((cell) => (cell & 15) === 15)) near.push({ x: x + 1, y, z });
    for (const one of near) {
      this.touched.set(sectionKey(one), one);
    }
  }

  private touchChunk({ x, z }: ChunkPos): void {
    const area = this.shownArea;
    for (let n = 0; n < (area?.sections ?? 0); n += 1) {
      const y = (area?.lowest ?? 0) + n;
      for (const [dx, dz] of [
        [0, 0],
        [-1, 0],
        [1, 0],
        [0, -1],
        [0, 1],
      ] as const) {
        const one = { x: x + dx, y, z: z + dz };
        this.touched.set(sectionKey(one), one);
      }
    }
  }

  /** Every section may look different, such as when less or more of them is drawn. */
  touchEverything(): void {
    for (const key of this.chunks.keys()) {
      this.touchChunk(chunkOf(key));
    }
  }

  /** The sections that may look different since this was last asked, some of them not there. */
  takeTouched(): SectionPos[] {
    const touched = [...this.touched.values()];
    this.touched.clear();
    return touched;
  }

  get standing(): Standing {
    return this.stands;
  }

  get dimension(): Dimension | undefined {
    return this.shownDimension;
  }

  get area(): Area | undefined {
    return this.shownArea;
  }

  /** The bot, once it was told. */
  get bot(): Bot | undefined {
    return this.told?.bot;
  }

  /** Whether the bot was put where it is, so that the camera doesn't glide there. */
  get jumped(): boolean {
    return this.told?.jumped ?? false;
  }

  /** Whether every chunk that's there was told. */
  get whole(): boolean {
    return this.told?.whole ?? false;
  }

  /** The picture's names, in their codes' order from `firstName` on. */
  get names(): readonly Name[] {
    return this.named;
  }

  /** The first name's code. */
  get firstName(): number {
    return this.marks;
  }

  get entities(): ReadonlyMap<number, Entity> {
    return this.known;
  }

  get blockEntities(): readonly BlockEntity[] {
    return [...this.knownBlocks.values()];
  }

  /** How many entities and block entities are there beyond the ones it has. */
  get leftOut(): { readonly entities: number; readonly blockEntities: number } {
    return { entities: this.told?.leftOut ?? 0, blockEntities: this.blockEntitiesLeftOut };
  }

  /** Whether it has any chunk. */
  get hasChunks(): boolean {
    return this.chunks.size > 0;
  }

  /** A section it has: air where its chunk is there without it, nothing where it knows nothing. */
  section({ x, y, z }: SectionPos): Section | undefined {
    const area = this.shownArea;
    if (area === undefined || !hasChunk(area, { x, z }) || !hasHeight(area, y)) {
      return undefined;
    }
    const sections = this.chunks.get(chunkKey(x, z));
    return sections === undefined ? undefined : (sections.get(y) ?? ALL_AIR);
  }

  /** The code at a block's place. */
  code(x: number, y: number, z: number): number {
    const section = this.section({ x: x >> 4, y: y >> 4, z: z >> 4 });
    return section === undefined
      ? MISSING
      : codeIn(section, ((y & 15) << 8) | ((z & 15) << 4) | (x & 15));
  }

  /** What a code stands for; nothing for a mark and for a name nobody can read. */
  name(code: number): Name | undefined {
    const name = this.named[code - this.marks];
    return name === undefined || name.text === "" ? undefined : name;
  }

  /** What it has at a block's place. */
  block(x: number, y: number, z: number): Seen {
    const code = this.code(x, y, z);
    if (code >= this.marks) {
      const name = this.name(code);
      return name === undefined ? SEEN_MISSING : { kind: "block", name };
    }
    return code === AIR ? SEEN_AIR : code === MISSING ? SEEN_MISSING : SEEN_HIDDEN;
  }
}

function chunkOf(key: string): ChunkPos {
  const [x = 0, z = 0] = key.split(",").map(Number);
  return { x, z };
}
