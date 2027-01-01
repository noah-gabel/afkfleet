import { describe, expect, it } from "vitest";

import type { SceneEntity } from "./core/protocol";
import { type Box, firstOf, isCalled, roomFor } from "./names";

const entity = (id: number, kind: string, x: number, name = ""): SceneEntity => ({
  id,
  kind: `minecraft:${kind}`,
  name,
  x,
  y: 0,
  z: 0,
  width: 1,
  height: 1,
  yaw: 0,
  open: "sky",
});
const HERE = { x: 0, y: 0, z: 0 };

describe("names", () => {
  it("put a player before a hundred nearer signs, and then whoever is nearer", () => {
    const signs = Array.from({ length: 100 }, (_, n) =>
      entity(n + 10, "armor_stand", n / 50, "Shop"),
    );
    const first = firstOf(
      [...signs, entity(1, "player", 30), entity(2, "cow", 0.001), entity(3, "player", 9)],
      HERE,
    );
    expect(first.slice(0, 4).map(({ id }) => id)).toEqual([3, 1, 10, 2]);
  });

  it("are a kind's where there's none, and nobody's for what only lies around", () => {
    expect(isCalled(entity(1, "cow", 0))).toBe(true);
    expect(isCalled(entity(1, "item", 0))).toBe(false);
    expect(isCalled(entity(1, "armor_stand", 0))).toBe(false);
    expect(isCalled(entity(1, "armor_stand", 0, "Shop"))).toBe(true);
  });

  it("take the first place that's free, and none where all are taken", () => {
    const box = (y: number): Box => ({ x: 0, y, width: 10, height: 10 });
    expect(roomFor([box(0), box(5), box(10)], [box(0)])).toEqual(box(10));
    expect(roomFor([box(0), box(5)], [box(0)])).toBeUndefined();
  });
});
