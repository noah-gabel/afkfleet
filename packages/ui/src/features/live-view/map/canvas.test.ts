import { afterEach, describe, expect, it, vi } from "vitest";

import type { SceneEntity } from "../core/protocol";
import type { Moment } from "../glide";
import { MOST_NAMES } from "../names";
import type { Palette } from "../palette";
import { stubCanvas } from "../testing/canvas";
import { MapCanvas, marksOf, type Spot } from "./canvas";
import { type Raster, SPOT_GROUND, SPOT_HIDDEN, SPOT_MISSING } from "./raster";

const PALETTE: Palette = {
  sky: "sky",
  unknown: "unknown",
  unknownLine: "unknownLine",
  unseen: "unseen",
  unseenDot: "unseenDot",
  empty: "empty",
  bot: "bot",
  spot: "spot",
  player: "player",
  hurts: "hurts",
  creature: "creature",
  stand: "stand",
  thing: "thing",
  label: "label",
  labelText: "labelText",
};
/** A map of 16 blocks with one spot everywhere. */
const mapOf = (spot: number, more: readonly (readonly [number, number])[] = []): Raster => {
  const spots = new Uint8Array(256).fill(spot);
  for (const [at, other] of more) {
    spots[at] = other;
  }
  const pixels = new Uint8ClampedArray(1024);
  const heights = new Int16Array(256).fill(63);
  return { x: 0, z: 0, size: 16, spots, pixels, heights };
};
const entity = (more: Partial<SceneEntity> = {}): SceneEntity => ({
  id: 2,
  kind: "minecraft:cow",
  name: "",
  x: 4.5,
  y: 64,
  z: 4.5,
  width: 0.9,
  height: 1.4,
  yaw: 0,
  open: "sky",
  ...more,
});
const moment = (entities: SceneEntity[], bot: Partial<Moment["bot"]> = {}): Moment => ({
  world: "minecraft:overworld",
  bot: { x: 8, y: 64, z: 8, yaw: 0, pitch: 0, ...bot },
  look: { yaw: 90, pitch: 0 },
  eyes: 1.62,
  covered: undefined,
  entities,
  moving: false,
});

afterEach(() => {
  vi.restoreAllMocks();
});

describe("marksOf", () => {
  it("marks whoever is open to the sky or to the bot, and nobody in a cave", () => {
    const marks = marksOf([
      entity({ id: 1, open: "sky" }),
      entity({ id: 2, open: "space" }),
      entity({ id: 3, open: "roof" }),
      entity({ id: 4, open: undefined }),
    ]);
    expect(marks.map((mark) => [mark.entity.id, mark.above])).toEqual([
      [1, false],
      [2, false],
      [3, true],
    ]);
  });

  it.each([
    ["player", "player"],
    ["zombie", "hurts"],
    ["cow", "creature"],
    ["armor_stand", "stand"],
    ["item", undefined],
  ])("gives a %s its own look, and what only lies around none", (kind, sign) => {
    const marks = marksOf([entity({ kind: `minecraft:${kind}` })]);
    expect(marks.map((mark) => mark.sign)).toEqual(sign === undefined ? [] : [sign]);
  });
});

describe("MapCanvas", () => {
  interface Drawing {
    readonly large?: boolean;
    readonly width?: number;
    readonly height?: number;
    readonly spot?: Spot;
    readonly first?: (canvas: MapCanvas) => void;
  }
  const drawn = (
    map: Raster | undefined,
    at: Moment | undefined,
    { large = false, width = 320, height = 320, spot, first }: Drawing = {},
  ) => {
    const strokes = stubCanvas();
    const place = document.createElement("div");
    const canvas = new MapCanvas(place);
    canvas.large = large;
    canvas.spot = spot;
    canvas.paint(PALETTE, "sans-serif");
    canvas.take(map);
    canvas.draw(at, width, height, 1);
    if (first !== undefined) {
      first(canvas);
      strokes.length = 0;
      canvas.draw(at, width, height, 1);
    }
    return { strokes, canvas, place };
  };
  type Strokes = ReturnType<typeof stubCanvas>;
  const texts = (strokes: Strokes) =>
    strokes.filter(({ call }) => call === "fillText").map(({ args }) => args[0]);
  /** Where the map's blocks are put, and how large they are all together. */
  const blocksAt = (strokes: Strokes) =>
    strokes.find(({ call, args }) => call === "drawImage" && args.length === 5)?.args.slice(1);

  it("is all not known before there's a map", () => {
    const { strokes } = drawn(undefined, undefined);
    expect(strokes.find(({ call }) => call === "fillRect")).toMatchObject({
      fill: "unknown",
      args: [0, 0, 320, 320],
    });
    expect(texts(strokes)).toEqual(["N"]);
  });

  it("gives what nobody can see a colour and a dot, and nothing to what isn't known", () => {
    const { strokes } = drawn(
      mapOf(SPOT_GROUND, [
        [17, SPOT_HIDDEN],
        [18, SPOT_MISSING],
      ]),
      undefined,
    );
    const filled = (colour: string) =>
      strokes.filter(({ call, fill }) => call === "fillRect" && fill === colour);
    expect(filled("unseen").map(({ args }) => args)).toEqual([[1, 1, 1, 1]]);
    // In the middle of its block, which is 20 pixels wide.
    expect(filled("unseenDot").map(({ args }) => args)).toEqual([[27.5, 27.5, 5, 5]]);
  });

  it("has north up, and an arrow that points where the bot looks, not where the person does", () => {
    const turned = (yaw: number) =>
      drawn(mapOf(SPOT_GROUND), moment([], { yaw })).strokes.find(({ call }) => call === "rotate")
        ?.args[0];
    expect(turned(180)).toBeCloseTo(2 * Math.PI);
    expect(turned(0)).toBeCloseTo(Math.PI);
    // West: a quarter turn against the clock from north.
    expect(Math.sin(Number(turned(90)))).toBeCloseTo(-1);
  });

  it("goes with the bot, which is in its middle", () => {
    const { strokes } = drawn(mapOf(SPOT_GROUND), moment([], { x: 3, z: 10 }));
    expect(blocksAt(strokes)).toEqual([160 - 3 * 20, 160 - 10 * 20, 320, 320]);
    expect(strokes.find(({ call }) => call === "translate")?.args).toEqual([160, 160]);
  });

  it("shows dots alone while it's small, and names while it's large", () => {
    const names = [entity({ name: "Bessie" })];
    const small = drawn(mapOf(SPOT_GROUND), moment(names));
    expect(texts(small.strokes)).toEqual(["N"]);
    expect(small.strokes.filter(({ call }) => call === "arc")).toHaveLength(1);
    expect(texts(drawn(mapOf(SPOT_GROUND), moment(names), { large: true }).strokes)).toEqual([
      "Bessie",
      "N",
    ]);
  });

  it("writes a name as the letters it is, its kind's where it has none, and none at a thing", () => {
    const { strokes } = drawn(
      mapOf(SPOT_GROUND),
      moment([
        entity({ name: "<img src=x>", z: 6.5 }),
        entity({ id: 3, z: 12.5 }),
        entity({ id: 4, kind: "minecraft:item", x: 14.5 }),
      ]),
      { large: true },
    );
    expect(texts(strokes)).toEqual(["<img src=x>", "Cow", "N"]);
  });

  it("writes twelve names at most, the players' first, and none over another", () => {
    const stand = { kind: "minecraft:armor_stand", name: "Shop", x: 8.2, z: 8.2 };
    const crowd = Array.from({ length: 60 }, (_, n) => entity({ ...stand, id: 10 + n }));
    const player = entity({ kind: "minecraft:player", name: "AfkBot2", x: 9, z: 9 });
    const { strokes } = drawn(mapOf(SPOT_GROUND), moment([...crowd, player]), { large: true });
    expect(texts(strokes)[0]).toBe("AfkBot2");
    expect(texts(strokes)).toHaveLength(MOST_NAMES + 1);
    const boxes = strokes
      .filter(({ call, fill }) => call === "fillRect" && fill === "label")
      .slice(0, MOST_NAMES)
      .map(({ args }) => args as number[]);
    boxes.forEach(([x = 0, y = 0, width = 0, height = 0], n) => {
      for (const [a = 0, b = 0, w = 0, h = 0] of boxes.slice(n + 1)) {
        expect(x < a + w && a < x + width && y < b + h && b < y + height).toBe(false);
      }
    });
  });

  it("frames the job's spot, and nothing in another world or where there's none", () => {
    const frames = (spot?: Spot) =>
      drawn(mapOf(SPOT_GROUND), moment([]), spot === undefined ? {} : { spot })
        .strokes.filter(({ call }) => call === "strokeRect")
        .map(({ args }) => args);
    // The block at 8, 8 begins in the middle, and is 20 pixels wide.
    const frame = [160, 160, 20, 20];
    expect(frames({ world: "minecraft:overworld", x: 8.3, z: 8 })).toEqual([frame, frame]);
    expect(frames({ world: "minecraft:the_nether", x: 8, z: 8 })).toEqual([]);
    expect(frames()).toEqual([]);
  });

  it("is moved by hand no farther than to its edge, zoomed, and goes with the bot again", () => {
    const at = (first: (canvas: MapCanvas) => void) => {
      const { strokes, canvas } = drawn(mapOf(SPOT_GROUND), moment([]), { large: true, first });
      return { at: blocksAt(strokes), moved: canvas.moved };
    };
    expect(at(() => {})).toEqual({ at: [0, 0, 320, 320], moved: false });
    // The ground goes with the hand.
    expect(at((canvas) => canvas.move(40, -20))).toEqual({ at: [40, -20, 320, 320], moved: true });
    expect(at((canvas) => canvas.move(9_999, -9_999))).toMatchObject({ at: [160, -160, 320, 320] });
    expect(at((canvas) => canvas.zoom(2))).toEqual({ at: [-160, -160, 640, 640], moved: true });
    expect(at((canvas) => canvas.zoom(1e9)).at?.[2]).toBe(320 * 8);
    expect(
      at((canvas) => {
        canvas.move(40, 0);
        canvas.zoom(3);
        canvas.home();
      }),
    ).toEqual({ at: [0, 0, 320, 320], moved: false });
  });

  it("is zoomed by turns of a wheel that are as small as a touchpad's", () => {
    const TURNED = 1.0015;
    const turnedBy = (...turns: number[]) => {
      const { strokes, canvas } = drawn(mapOf(SPOT_GROUND), moment([]), {
        large: true,
        first: (one) => {
          for (const pixels of turns) {
            one.zoom(TURNED ** pixels);
          }
        },
      });
      return { wide: blocksAt(strokes)?.[2] ?? 0, moved: canvas.moved };
    };
    const slowly = (pixels: number, count: number) => Array<number>(count).fill(pixels);
    const closer = turnedBy(...slowly(1, 300));
    expect(closer.wide).toBeCloseTo(320 * TURNED ** 300, 3);
    expect(closer.moved).toBe(true);
    expect(turnedBy(...slowly(-6, 50)).wide).toBeCloseTo(320 / TURNED ** 300, 3);
    // As far back as it went: it goes with the bot again.
    expect(turnedBy(...slowly(6, 50), ...slowly(-6, 50))).toEqual({ wide: 320, moved: false });
  });

  it("makes its blocks only once while the marks and the bot move", () => {
    const { strokes, canvas } = drawn(mapOf(SPOT_GROUND), moment([]));
    const images = () => strokes.filter(({ call }) => call === "putImageData").length;
    canvas.draw(moment([entity()], { x: 9 }), 100, 320, 1);
    expect(images()).toBe(1);
    canvas.take(mapOf(SPOT_GROUND));
    canvas.draw(moment([entity()]), 100, 320, 1);
    expect(images()).toBe(2);
  });

  it("leaves its place empty when it's closed", () => {
    const { canvas, place } = drawn(mapOf(SPOT_GROUND), undefined);
    canvas.close();
    expect(place.childElementCount).toBe(0);
  });
});
