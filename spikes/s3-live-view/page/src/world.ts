// The app's side of the feed's form (feed/src/form.rs): messages into sections of block states.

/** A section's blocks: an index into the stream's names each, x first, then z, then y. */
export type Section = Uint16Array;

export class Reader {
  readonly bytes: Uint8Array;
  readonly view: DataView;
  at = 0;
  constructor(buffer: ArrayBuffer, offset = 0, length = buffer.byteLength - offset) {
    this.bytes = new Uint8Array(buffer, offset, length);
    this.view = new DataView(buffer, offset, length);
  }
  u8(): number {
    this.at += 1;
    return this.view.getUint8(this.at - 1);
  }
  i16(): number {
    this.at += 2;
    return this.view.getInt16(this.at - 2, true);
  }
  i32(): number {
    this.at += 4;
    return this.view.getInt32(this.at - 4, true);
  }
  varint(): number {
    let value = 0;
    for (let shift = 0; shift < 35; shift += 7) {
      const byte = this.u8();
      value += (byte & 0x7f) * 2 ** shift;
      if (byte < 0x80) {
        return value;
      }
    }
    throw new Error("a number too long");
  }
  slice(length: number): Uint8Array {
    this.at += length;
    return this.bytes.subarray(this.at - length, this.at);
  }
  get left(): number {
    return this.bytes.length - this.at;
  }
}

export interface Entity {
  kind: number;
  from: [number, number, number];
  to: [number, number, number];
}

export class World {
  radius = 0;
  minY = 0;
  height = 0;
  readonly names: string[] = [];
  /** By chunk (rows of z) and section; absent for a section of air. */
  readonly sections = new Map<number, Section>();
  readonly entities = new Map<number, Entity>();
  private readonly text = new TextDecoder();

  get side(): number {
    return 2 * this.radius + 1;
  }

  key(cx: number, cz: number, section: number): number {
    return (cz * this.side + cx) * this.height + section;
  }

  /** Takes a message; the keys of the sections it changed. */
  take(message: Reader): Set<number> {
    const kind = message.u8();
    if (kind === 3) {
      this.move(message);
      return new Set();
    }
    const fresh = message.varint();
    for (let n = 0; n < fresh; n += 1) {
      this.names.push(this.text.decode(message.slice(message.varint())));
    }
    const touched = new Set<number>();
    if (kind === 1) {
      this.radius = message.u8();
      message.i32();
      message.i32();
      this.minY = message.i16();
      this.height = message.u8();
      for (let chunk = 0; chunk < this.side ** 2; chunk += 1) {
        const count = message.u8();
        for (let n = 0; n < count; n += 1) {
          const key = chunk * this.height + message.u8();
          this.sections.set(key, readSection(message));
          touched.add(key);
        }
      }
      return touched;
    }
    const whole = message.varint();
    for (let n = 0; n < whole; n += 1) {
      const key = message.varint() * this.height + message.u8();
      this.sections.set(key, readSection(message));
      touched.add(key);
    }
    const parts = message.varint();
    for (let n = 0; n < parts; n += 1) {
      const key = message.varint() * this.height + message.u8();
      let section = this.sections.get(key);
      if (section === undefined) {
        section = new Uint16Array(4096).fill(this.air());
        this.sections.set(key, section);
      }
      const count = message.varint();
      for (let c = 0; c < count; c += 1) {
        const place = message.i16() & 0xfff;
        section[place] = message.varint();
      }
      touched.add(key);
    }
    return touched;
  }

  private airIndex = -1;
  air(): number {
    if (this.airIndex < 0) {
      this.airIndex = this.names.indexOf("air");
    }
    return Math.max(this.airIndex, 0);
  }

  private move(message: Reader): void {
    const gone = message.varint();
    for (let n = 0; n < gone; n += 1) {
      this.entities.delete(message.varint());
    }
    const moved = message.varint();
    for (let n = 0; n < moved; n += 1) {
      const id = message.varint();
      const kind = message.varint();
      const to: [number, number, number] = [
        message.i16() / 256,
        message.i16() / 256,
        message.i16() / 256,
      ];
      message.u8();
      const known = this.entities.get(id);
      if (known === undefined) {
        this.entities.set(id, { kind: kind - 1, from: to, to });
      } else {
        known.from = known.to;
        known.to = to;
      }
    }
  }
}

function readSection(message: Reader): Section {
  const palette = new Uint16Array(message.varint());
  for (let n = 0; n < palette.length; n += 1) {
    palette[n] = message.varint();
  }
  const blocks = new Uint16Array(4096);
  if (palette.length === 1) {
    return blocks.fill(palette[0] ?? 0);
  }
  if (palette.length <= 256) {
    const indices = message.slice(4096);
    for (let n = 0; n < 4096; n += 1) {
      blocks[n] = palette[indices[n] ?? 0] ?? 0;
    }
  } else {
    for (let n = 0; n < 4096; n += 1) {
      blocks[n] = palette[message.i16() & 0xffff] ?? 0;
    }
  }
  return blocks;
}

/** A recording's frames: when each came, and its bytes. */
export function frames(buffer: ArrayBuffer): { at: number; message: Reader; bytes: number }[] {
  const view = new DataView(buffer);
  const list = [];
  for (let at = 0; at + 8 <= buffer.byteLength; ) {
    const bytes = view.getUint32(at + 4, true);
    list.push({ at: view.getUint32(at, true), message: new Reader(buffer, at + 8, bytes), bytes });
    at += 8 + bytes;
  }
  return list;
}
