import { describe, expect, it } from "vitest";

import { Random } from "../testing/random";
import { Writer } from "../testing/writer";
import { type Result, reading } from "./errors";
import { Reader } from "./reader";

const read = <T>(bytes: number[], what: (from: Reader) => T): Result<T> =>
  reading(() => what(new Reader(Uint8Array.from(bytes))));
const NO_NUMBER = { ok: false, error: { kind: "not_allowed", part: "number" } };
const CUT_SHORT = { ok: false, error: { kind: "cut_short" } };

describe("Reader", () => {
  it.each([
    [[0], 0],
    [[0x7f], 127],
    [[0x80, 1], 128],
    [[0xff, 0xff, 0xff, 0xff, 0x0f], 2 ** 32 - 1],
  ])("reads a number of seven bits a byte: %j", (bytes, value) => {
    expect(read(bytes, (from) => from.var())).toEqual({ ok: true, value });
  });

  it.each([
    ["one that's cut short", [0x80], CUT_SHORT],
    ["one bit too many", [0xff, 0xff, 0xff, 0xff, 0x1f], NO_NUMBER],
    ["a byte too many", [0xff, 0xff, 0xff, 0xff, 0x8f, 0], NO_NUMBER],
  ])("refuses a number with %s", (_, bytes, refusal) => {
    expect(read(bytes, (from) => from.var())).toEqual(refusal);
  });

  it("ends a short number at two bytes", () => {
    expect(read([0xff, 0xff, 3], (from) => from.short())).toEqual({ ok: true, value: 65_535 });
    expect(read([0x80, 0x80, 4], (from) => from.short())).toEqual(NO_NUMBER);
  });

  it("holds a count against its bound and the bytes that are left", () => {
    const bytes = [5, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    expect(read(bytes, (from) => from.count("cell", 5, 1))).toEqual({ ok: true, value: 5 });
    expect(read(bytes, (from) => from.count("cell", 4, 1))).toEqual({
      ok: false,
      error: { kind: "too_many", part: "cell", count: 5 },
    });
    expect(read(bytes, (from) => from.count("cell", 5, 2))).toEqual(CUT_SHORT);
  });

  it("reads a text as UTF-8 within its bound", () => {
    const green = [...new Writer().text("grün").done()];
    expect(read(green, (from) => from.text("text", 5))).toEqual({ ok: true, value: "grün" });
    expect(read(green, (from) => from.text("text", 4))).toEqual({
      ok: false,
      error: { kind: "too_many", part: "text", count: 5 },
    });
    expect(read([2, 0xc3, 0x28], (from) => from.text("text", 4))).toEqual({
      ok: false,
      error: { kind: "not_allowed", part: "text" },
    });
  });

  it("keeps a byte-order mark, as Rust does, for whoever cleans the text", () => {
    const bytes = [...new Writer().text("\ufeffa").done()];
    expect(read(bytes, (from) => from.text("text", 9))).toEqual({ ok: true, value: "\ufeffa" });
  });

  it("gives every number back", () => {
    const random = new Random(1);
    const ends = [0, 1, -1, 2 ** 31 - 1, -(2 ** 31)];
    const many = Array.from(
      { length: 2000 },
      () => (random.below(2 ** 24) << 8) | random.below(256),
    );
    for (const value of [...ends, ...many]) {
      const bytes = [...new Writer().signed(value).var(value).done()];
      const both = read(bytes, (from) => [from.signed(), from.var(), from.left]);
      expect(both).toEqual({ ok: true, value: [value, value >>> 0, 0] });
    }
  });

  it("answers what it refuses, and lets a fault of its own through", () => {
    expect(() =>
      reading(() => {
        throw new TypeError("a fault");
      }),
    ).toThrow("a fault");
  });
});
