import { afterEach, describe, expect, it, vi } from "vitest";

import type { SceneEntity } from "../core/protocol";
import type { Moment } from "../glide";
import type { Palette } from "../palette";
import { stubCanvas } from "../testing/canvas";
import { MapCanvas, marksOf } from "./canvas";
import {
  type Raster,
  SPOT_EMPTY,
  SPOT_GROUND,
  SPOT_HIDDEN,
  SPOT_MISSING,
  SPOT_WALL,
} from "./raster";

const PALETTE: Palette = {
  sky: "sky",
  unknown: "unknown",
  unknownLine: "unknownLine",
  unseen: "unseen",
  unseenDot: "unseenDot",
  empty: "empty",
  bot: "bot",
  player: "player",
  mob: "mob",
  thing: "thing",
  label: "label",
  labelText: "labelText",
};
/** A map of 16 blocks with one spot everywhere, its ground at 63 and its cut at 65. */
const mapOf = (spot: number, more: readonly (readonly [number, number])[] = []): Raster => {
  const spots = new Uint8Array(256).fill(spot);
  for (const [at, other] of more) {
    spots[at] = other;
  }
  const pixels = new Uint8ClampedArray(1024);
  const heights = new Int16Array(256).fill(63);
  return { x: 0, z: 0, size: 16, cut: 65, spots, pixels, heights };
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
  ...more,
});
const moment = (entities: SceneEntity[], yaw = 0): Moment => ({
  bot: { x: 8, y: 64, z: 8, yaw, pitch: 0 },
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
  it.each([
    ["on the ground", SPOT_GROUND, 64, [false]],
    ["in the water it stands in", SPOT_GROUND, 63.2, [false]],
    ["under the ground", SPOT_GROUND, 60, []],
    ["in a wall's place, below the cut", SPOT_WALL, 60, []],
    ["over a wall", SPOT_WALL, 66, [true]],
    ["over the cut", SPOT_GROUND, 80, [true]],
    ["under what nobody can see", SPOT_HIDDEN, 60, []],
    ["where nothing is known", SPOT_MISSING, 64, []],
    ["over a deep nothing", SPOT_EMPTY, 20, [false]],
  ])("marks one %s as it's seen from above", (_, spot, y, above) => {
    expect(marksOf(mapOf(spot), [entity({ y })]).map((mark) => mark.above)).toEqual(above);
  });

  it("leaves out whoever isn't on the map", () => {
    expect(marksOf(mapOf(SPOT_GROUND), [entity({ x: 16.5 }), entity({ z: -0.1 })])).toEqual([]);
  });
});

describe("MapCanvas", () => {
  const drawn = (map: Raster | undefined, at: Moment | undefined, width = 320, height = 320) => {
    const strokes = stubCanvas();
    const place = document.createElement("div");
    const canvas = new MapCanvas(place);
    canvas.paint(PALETTE, "sans-serif");
    canvas.take(map);
    canvas.draw(at, width, height, 1);
    return { strokes, canvas, place };
  };
  const texts = (strokes: ReturnType<typeof stubCanvas>) =>
    strokes.filter(({ call }) => call === "fillText").map(({ args }) => args[0]);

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
      drawn(mapOf(SPOT_GROUND), moment([], yaw)).strokes.find(({ call }) => call === "rotate")
        ?.args[0];
    expect(turned(180)).toBeCloseTo(2 * Math.PI);
    expect(turned(0)).toBeCloseTo(Math.PI);
    // West: a quarter turn against the clock from north.
    expect(Math.sin(Number(turned(90)))).toBeCloseTo(-1);
  });

  it("writes a name as the letters it is, its kind's where it has none, and none at a thing", () => {
    const { strokes } = drawn(
      mapOf(SPOT_GROUND),
      moment([
        entity({ name: "<img src=x>", z: 2.5 }),
        entity({ id: 3, z: 14.5 }),
        entity({ id: 4, kind: "minecraft:item", x: 14.5 }),
      ]),
    );
    expect(texts(strokes)).toEqual(["<img src=x>", "Cow", "N"]);
  });

  it("leaves a name out where it would lie on another, the nearest first", () => {
    const { strokes } = drawn(
      mapOf(SPOT_GROUND),
      moment([entity({ name: "Far", x: 3.1 }), entity({ id: 3, name: "Near", x: 3.4 })]),
    );
    expect(texts(strokes)).toEqual(["Near", "N"]);
    expect(strokes.filter(({ call }) => call === "arc")).toHaveLength(2);
  });

  it("draws the ground only once while just the marks move", () => {
    const { strokes, canvas } = drawn(mapOf(SPOT_GROUND), moment([]));
    const images = () => strokes.filter(({ call }) => call === "putImageData").length;
    canvas.draw(moment([entity()]), 320, 320, 1);
    expect(images()).toBe(1);
    canvas.draw(moment([entity()]), 100, 320, 1);
    expect(images()).toBe(2);
  });

  it("leaves its place empty when it's closed", () => {
    const { canvas, place } = drawn(mapOf(SPOT_GROUND), undefined);
    canvas.close();
    expect(place.childElementCount).toBe(0);
  });
});
