// Reads a message's bytes, as fleet-core's `bytes.rs` writes them: whole numbers of one byte as
// they are, codes and counts as LEB128, numbers with a sign zigzagged first, decimals and indices
// little-endian. It ends in a value or a refusal, whatever the bytes are.
import { notAllowed, type Part, Refused } from "./errors";

/** UTF-8 that isn't is refused, and a byte-order mark stays, as it does in Rust. */
const UTF8 = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true });

const CUT_SHORT = { kind: "cut_short" } as const;

export class Reader {
  private readonly bytes: Uint8Array;
  private readonly view: DataView;
  private at = 0;

  constructor(bytes: Uint8Array) {
    this.bytes = bytes;
    this.view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  }

  /** How many bytes are left. */
  get left(): number {
    return this.bytes.length - this.at;
  }

  /** Everything was read. */
  end(): void {
    if (this.left > 0) {
      throw new Refused({ kind: "left_over", bytes: this.left });
    }
  }

  /** Goes `count` bytes on and answers where they began. */
  private skip(count: number): number {
    if (count > this.left) {
      throw new Refused(CUT_SHORT);
    }
    const from = this.at;
    this.at += count;
    return from;
  }

  /** The next `count` bytes, in a buffer of their own: a message's own goes away with it. */
  take(count: number): Uint8Array {
    const from = this.skip(count);
    return this.bytes.slice(from, from + count);
  }

  byte(): number {
    return this.view.getUint8(this.skip(1));
  }

  signedByte(): number {
    return this.view.getInt8(this.skip(1));
  }

  /** A number of two bytes, the lower first. */
  two(): number {
    return this.view.getUint16(this.skip(2), true);
  }

  /** A number of four bytes, the lowest first. */
  four(): number {
    return this.view.getUint32(this.skip(4), true);
  }

  f32(): number {
    return this.view.getFloat32(this.skip(4), true);
  }

  f64(): number {
    return this.view.getFloat64(this.skip(8), true);
  }

  /** A number of up to 32 bits, seven bits a byte. */
  var(): number {
    let value = 0;
    for (let shift = 0; shift <= 28; shift += 7) {
      const byte = this.byte();
      const bits = byte & 0x7f;
      if (shift === 28 && bits > 0x0f) {
        break;
      }
      value = (value | (bits << shift)) >>> 0;
      if (byte < 0x80) {
        return value;
      }
    }
    throw notAllowed("number");
  }

  /** A number of two bytes, written as `var` writes it: a code, a size. */
  short(): number {
    const value = this.var();
    if (value > 0xffff) {
      throw notAllowed("number");
    }
    return value;
  }

  /** A number with a sign. */
  signed(): number {
    const value = this.var();
    return (value >>> 1) ^ -(value & 1);
  }

  /**
   * How many `part`s follow: at most `most`, and at most as many as the bytes that are left can
   * hold at `least` bytes each. So a list never gets more room than its bytes justify.
   */
  count(part: Part, most: number, least: number): number {
    const count = this.var();
    if (count > most) {
      throw new Refused({ kind: "too_many", part, count });
    }
    if (count * least > this.left) {
      throw new Refused(CUT_SHORT);
    }
    return count;
  }

  /** As many things as `count` says, each as `read` reads it. */
  list<T>(part: Part, most: number, least: number, read: (from: Reader) => T): T[] {
    const count = this.count(part, most, least);
    const list: T[] = [];
    for (let n = 0; n < count; n += 1) {
      list.push(read(this));
    }
    return list;
  }

  /** A text of at most `most` bytes. */
  text(part: Part, most: number): string {
    const count = this.count(part, most, 1);
    const from = this.skip(count);
    try {
      return UTF8.decode(this.bytes.subarray(from, from + count));
    } catch {
      throw notAllowed(part);
    }
  }
}
