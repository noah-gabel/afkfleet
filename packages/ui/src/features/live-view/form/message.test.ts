import { describe, expect, it } from "vitest";

import { GOLDEN } from "../testing/golden";
import { someMessage } from "../testing/messages";
import { Random } from "../testing/random";
import { encode, Writer } from "../testing/writer";
import { MAX_ENTITIES, MAX_INFLATED } from "./caps";
import type { FormError } from "./errors";
import { decode, type Entity, type Message } from "./message";

const SPOT = { x: 0, y: 0, z: 0, body: 0, head: 0, pitch: 0 };
const BOT = { id: 1, x: 0, y: 64, z: 0, yaw: 0, pitch: 0 };
const COW: Entity = {
  id: 7,
  kind: 3,
  name: "",
  width: 58,
  height: 90,
  spot: SPOT,
  details: new Map(),
};
const AREA = { center: { x: 0, z: 0 }, radius: 2, lowest: -4, sections: 24 } as const;
const OVERWORLD = { name: "minecraft:overworld", lowest: -4, sections: 24 };

const whole = (message: Message) => encode({ picture: 1, place: 2, message });
const moves = (more: Partial<Extract<Message, { kind: "moves" }>>) =>
  whole({
    kind: "moves",
    bot: BOT,
    jumped: false,
    whole: true,
    leftOut: 0,
    gone: [],
    seen: [],
    moved: [],
    ...more,
  });
const refusal = (bytes: Uint8Array): FormError | undefined => {
  const read = decode(bytes);
  return read.ok ? undefined : read.error;
};
/** A message's head: its kind, picture 1 and place 2. */
const head = (kind: number) => new Writer().byte(kind).four(1).four(2);

describe("decode", () => {
  it("gives back whatever was written", () => {
    const random = new Random(7);
    for (let n = 0; n < 2000; n += 1) {
      const packet = { picture: random.below(9), place: n, message: someMessage(random, 500) };
      expect(decode(encode(packet))).toEqual({ ok: true, value: packet });
    }
  });

  it("answers any bytes with a message or a reason", () => {
    const random = new Random(3);
    for (let n = 0; n < 20_000; n += 1) {
      const bytes = Uint8Array.from({ length: random.below(80) }, () => random.below(256));
      if (random.chance(0.9) && bytes.length > 0) {
        bytes[0] = random.from(1, 9);
      }
      expect(() => decode(bytes)).not.toThrow();
    }
  });

  it("answers a damaged message with a message or a reason", () => {
    const random = new Random(5);
    const golden = [...GOLDEN.values()];
    for (let n = 0; n < 6000; n += 1) {
      const from = random.chance(0.5)
        ? random.pick(golden)
        : encode({ picture: 1, place: 2, message: someMessage(random, 300) });
      const bytes = from.slice(0, random.chance(0.3) ? random.below(from.length) : from.length);
      for (let hit = random.below(4); hit > 0 && bytes.length > 0; hit -= 1) {
        bytes[random.below(bytes.length)] = random.below(256);
      }
      expect(() => decode(bytes)).not.toThrow();
    }
  });

  it("refuses every message that's cut short or goes on", () => {
    const random = new Random(11);
    for (let n = 0; n < 300; n += 1) {
      const message = someMessage(random, 300);
      const bytes = whole(message);
      if (message.kind === "skipped") {
        continue;
      }
      expect(refusal(bytes.slice(0, random.below(bytes.length)))).toBeDefined();
      expect(refusal(Uint8Array.of(...bytes.slice(0, 9), ...bytes.slice(9), 0))).toBeDefined();
    }
  });

  it("refuses a message above the largest before it reads any of it", () => {
    expect(refusal(new Uint8Array(MAX_INFLATED + 1))).toEqual({
      kind: "too_long",
      bytes: MAX_INFLATED + 1,
    });
    expect(refusal(new Uint8Array(MAX_INFLATED))).toEqual({ kind: "unknown_kind", message: 0 });
  });

  it.each([0x7f, 10, 0])("refuses kind %i, which it may not skip", (kind) => {
    expect(refusal(head(kind).done())).toEqual({ kind: "unknown_kind", message: kind });
  });

  it.each([0x80, 0xff])("skips kind %i of a later release, whatever is in it", (kind) => {
    expect(decode(head(kind).byte(1, 2, 3).done())).toEqual({
      ok: true,
      value: { picture: 1, place: 2, message: { kind: "skipped" } },
    });
  });

  it("names the version of another release's picture, and reads no further", () => {
    expect(refusal(head(1).byte(2, 0xff).done())).toEqual({ kind: "other_version", version: 2 });
  });

  it("never gives a list room its bytes don't justify", () => {
    // 512 entities claimed, and none of them there.
    const bytes = head(8);
    bytes.signed(1).f64(0).f64(0).f64(0).f32(0).f32(0).byte(2).var(0);
    expect(refusal(bytes.var(MAX_ENTITIES).done())).toEqual({ kind: "cut_short" });
  });

  it.each([
    ["more entities than a picture has", head(8).signed(1).f64(0).f64(0).f64(0).f32(0).f32(0), 513],
  ])("refuses %s", (_, bytes, count) => {
    bytes.byte(0).var(0).var(count).all(new Uint8Array(count));
    expect(refusal(bytes.done())).toEqual({ kind: "too_many", part: "entity", count });
  });

  const few = (cells: number[]) => ({
    cells: Uint16Array.from(cells),
    codes: Uint16Array.from(cells, () => 1),
  });
  const change = (cells: number[]) =>
    whole({ kind: "changes", changes: [{ chunk: { x: 0, z: 0 }, y: 0, now: few(cells) }] });
  const chunk = (heights: number[]) =>
    whole({
      kind: "chunk",
      at: { x: 0, z: 0 },
      sections: heights.map((y) => [y, { kind: "one", code: 1 }]),
    });
  const details = (entries: [number, number][]) =>
    moves({
      seen: [
        {
          ...COW,
          // Two entries of one tag can't be in a map: the writer takes any list of entries.
          details: {
            [Symbol.iterator]: () =>
              entries.map(([tag, length]) => [tag, new Uint8Array(length)])[Symbol.iterator](),
          } as never,
        },
      ],
    });
  const begin = (more: object) =>
    whole({ kind: "begin", dimension: OVERWORLD, area: { ...AREA, ...more } });
  const dimension = (more: object) =>
    whole({ kind: "begin", dimension: { ...OVERWORLD, ...more }, area: AREA });
  const outline = (box: [number, number, number, number, number, number]) =>
    whole({ kind: "names", names: [{ text: "minecraft:stone", outline: [box] }] });

  it.each([
    ["a radius of 0", begin({ radius: 0 }), "area"],
    ["a radius of 3", begin({ radius: 3 }), "area"],
    ["an area without a height", begin({ sections: 0 }), "area"],
    ["an area of 25 sections", begin({ sections: 25 }), "area"],
    ["an area below every world", begin({ lowest: -128 }), "area"],
    ["an area above every world", begin({ lowest: 104 }), "area"],
    ["a chunk no block's number reaches", begin({ center: { x: 2 ** 27, z: 0 } }), "chunk"],
    ["a dimension without a height", dimension({ sections: 0 }), "dimension"],
    ["a dimension above every world", dimension({ lowest: 104 }), "dimension"],
    ["flags of a later release", moves({}).fill(4, 42, 43), "flags"],
    ["a bot that's nowhere", moves({ bot: { ...BOT, y: Number.NaN } }), "position"],
    ["a bot that looks nowhere", moves({ bot: { ...BOT, yaw: Infinity } }), "position"],
    [
      "an entity's name of 65 characters",
      moves({ seen: [{ ...COW, name: "x".repeat(65) }] }),
      "text",
    ],
    ["a box whose corners are swapped", outline([0, 9, 0, 9, 8, 9]), "outline_box"],
    ["a cell outside its section", change([4096]), "cell"],
    ["a cell twice", change([5, 5]), "cell"],
    ["cells out of order", change([6, 5]), "cell"],
    ["a section twice", chunk([1, 1]), "chunk"],
    ["sections out of order", chunk([2, 1]), "chunk"],
    [
      "an open place with a tag twice",
      details([
        [1, 0],
        [1, 0],
      ]),
      "details",
    ],
    [
      "an open place of 1,025 bytes",
      details([
        [1, 1000],
        [2, 25],
      ]),
      "details",
    ],
  ])("refuses %s", (_, bytes, part) => {
    expect(refusal(bytes)).toEqual({ kind: "not_allowed", part });
  });

  it("refuses a place in a section's palette that isn't there", () => {
    const cells = new Uint8Array(4096).fill(2, 9, 10);
    const bytes = head(5).signed(0).signed(0).var(1).signed(0).var(2).var(1).var(2).all(cells);
    expect(refusal(bytes.done())).toEqual({ kind: "not_allowed", part: "section" });
  });

  it.each([
    "Minecraft:Overworld",
    "overworld",
    ":overworld",
    "minecraft:",
    "a:b:c",
    "minecraft:over world",
    "\ufeffminecraft:overworld",
  ])("reads the dimension %j as an unknown one", (name) => {
    const read = decode(dimension({ name }));
    expect(read.ok && read.value.message).toMatchObject({
      dimension: { name: "minecraft:unknown" },
    });
  });

  it("keeps none of a message's buffer, only what it says", () => {
    const palette = Uint16Array.of(1, 3);
    const sections = [[0, { kind: "few", palette, cells: new Uint8Array(4096) }] as const];
    const bytes = whole({ kind: "chunk", at: { x: 0, z: 0 }, sections });
    const read = decode(bytes);
    bytes.fill(0xff);
    expect(read.ok && read.value.message).toMatchObject({ sections });
  });
});
