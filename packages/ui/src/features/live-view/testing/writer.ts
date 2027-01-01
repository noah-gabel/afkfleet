// Writes messages of the live view's form, for tests and the page that shows made-up ones. The
// app itself only reads them: what writes them for real is fleet-core's `Encoder`.
import type {
  Area,
  BlockPos,
  ChunkPos,
  Details,
  Dimension,
  Entity,
  Message,
  Name,
  Packet,
  Spot,
} from "../form/message";
import type { Section } from "../form/section";

const UTF8 = new TextEncoder();

export class Writer {
  private bytes = new Uint8Array(1024);
  private length = 0;

  private room(count: number): number {
    const from = this.length;
    this.length += count;
    if (this.length > this.bytes.length) {
      const larger = new Uint8Array(Math.max(this.length, 2 * this.bytes.length));
      larger.set(this.bytes);
      this.bytes = larger;
    }
    return from;
  }

  done(): Uint8Array {
    return this.bytes.slice(0, this.length);
  }

  byte(...values: number[]): this {
    return this.all(values.map((value) => value & 0xff));
  }

  all(values: ArrayLike<number>): this {
    const from = this.room(values.length);
    this.bytes.set(values, from);
    return this;
  }

  two(value: number): this {
    return this.byte(value, value >> 8);
  }

  four(value: number): this {
    return this.two(value).two(value >>> 16);
  }

  f32(value: number): this {
    return this.all(new Uint8Array(Float32Array.of(value).buffer));
  }

  f64(value: number): this {
    return this.all(new Uint8Array(Float64Array.of(value).buffer));
  }

  var(value: number): this {
    let rest = value >>> 0;
    while (rest >= 0x80) {
      this.byte(rest | 0x80);
      rest >>>= 7;
    }
    return this.byte(rest);
  }

  signed(value: number): this {
    return this.var((value << 1) ^ (value >> 31));
  }

  text(text: string): this {
    const bytes = UTF8.encode(text);
    return this.var(bytes.length).all(bytes);
  }

  list<T>(list: readonly T[], write: (one: T) => void): this {
    this.var(list.length);
    for (const one of list) {
      write(one);
    }
    return this;
  }
}

function chunk(out: Writer, { x, z }: ChunkPos): void {
  out.signed(x).signed(z);
}

function block(out: Writer, { x, y, z }: BlockPos): void {
  out.signed(x).signed(y).signed(z);
}

function area(out: Writer, { center, radius, lowest, sections }: Area): void {
  chunk(out, center);
  out.byte(radius).signed(lowest).byte(sections);
}

function dimension(out: Writer, { name, lowest, sections }: Dimension): void {
  out.text(name).signed(lowest).var(sections);
}

function name(out: Writer, { text, outline }: Name): void {
  out.text(text).list(outline, (box) => out.byte(...box));
}

export function section(out: Writer, one: Section): void {
  if (one.kind === "one") {
    out.var(1).var(one.code);
  } else if (one.kind === "few") {
    out.var(one.palette.length);
    for (const code of one.palette) {
      out.var(code);
    }
    out.all(one.cells);
  } else {
    out.var(0);
    for (const code of one.codes) {
      out.two(code);
    }
  }
}

function spot(out: Writer, one: Spot): void {
  out.signed(one.x).signed(one.y).signed(one.z).byte(one.body, one.head, one.pitch);
}

function details(out: Writer, held: Details): void {
  out.list([...held], ([tag, bytes]) => out.byte(tag).var(bytes.length).all(bytes));
}

function entity(out: Writer, one: Entity): void {
  out.signed(one.id).var(one.kind).text(one.name).var(one.width).var(one.height);
  spot(out, one.spot);
  details(out, one.details);
}

const KINDS = {
  begin: 1,
  enter: 2,
  area: 3,
  names: 4,
  chunk: 5,
  chunks_gone: 6,
  changes: 7,
  moves: 8,
  block_entities: 9,
  skipped: 0x80,
} as const;

/** A message's bytes, as the agent would write them. */
export function encode({ picture, place, message }: Packet): Uint8Array {
  const out = new Writer().byte(KINDS[message.kind]).four(picture).four(place);
  write(out, message);
  return out.done();
}

function write(out: Writer, message: Message): void {
  switch (message.kind) {
    case "begin":
      out.byte(1);
      dimension(out, message.dimension);
      area(out, message.area);
      break;
    case "enter":
      dimension(out, message.dimension);
      area(out, message.area);
      break;
    case "area":
      area(out, message.area);
      break;
    case "names":
      out.list(message.names, (one) => name(out, one));
      break;
    case "chunk":
      chunk(out, message.at);
      out.list(message.sections, ([y, one]) => {
        out.signed(y);
        section(out, one);
      });
      break;
    case "chunks_gone":
      out.list(message.gone, (at) => chunk(out, at));
      break;
    case "changes":
      out.list(message.changes, ({ chunk: at, y, now }) => {
        chunk(out, at);
        out.signed(y);
        if ("kind" in now) {
          out.var(0);
          section(out, now);
        } else {
          out.var(now.cells.length);
          now.cells.forEach((cell, n) => {
            out.two(cell).var(now.codes[n] ?? 0);
          });
        }
      });
      break;
    case "moves": {
      const { bot } = message;
      out.signed(bot.id).f64(bot.x).f64(bot.y).f64(bot.z).f32(bot.yaw).f32(bot.pitch);
      out.byte((message.jumped ? 1 : 0) | (message.whole ? 2 : 0)).var(message.leftOut);
      out.list(message.gone, (id) => out.signed(id));
      out.list(message.seen, (one) => entity(out, one));
      out.list(message.moved, (one) => {
        out.signed(one.id);
        spot(out, one.spot);
      });
      break;
    }
    case "block_entities":
      out.var(message.leftOut);
      out.list(message.gone, (at) => block(out, at));
      out.list(message.seen, (one) => {
        block(out, one.at);
        out.var(one.kind);
        details(out, one.details);
      });
      break;
    case "skipped":
      break;
  }
}

/** A picture's messages, numbered as they're made. */
export class Telling {
  private readonly picture: number;
  private place = 0;
  constructor(picture = 1) {
    this.picture = picture;
  }
  tell(message: Message): Uint8Array {
    const bytes = encode({ picture: this.picture, place: this.place, message });
    this.place += 1;
    return bytes;
  }
}
