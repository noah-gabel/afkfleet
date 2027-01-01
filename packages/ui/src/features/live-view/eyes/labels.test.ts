import { PerspectiveCamera, type Sprite } from "three";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { SceneEntity } from "../core/protocol";
import { MOST_NAMES } from "../names";
import { stubCanvas } from "../testing/canvas";
import { Labels } from "./labels";

const SIZE = { width: 800, height: 400 };

const entity = (id: number, more: Partial<SceneEntity> = {}): SceneEntity => ({
  id,
  kind: "minecraft:cow",
  name: `Cow ${id}`,
  x: 0,
  y: -1,
  z: -10,
  width: 1,
  height: 1,
  yaw: 0,
  open: "sky",
  ...more,
});

describe("Labels", () => {
  let strokes: ReturnType<typeof stubCanvas>;
  let labels: Labels;
  // It looks to the north, from the middle of the world.
  const camera = new PerspectiveCamera(70, SIZE.width / SIZE.height, 0.05, 500);
  beforeEach(() => {
    strokes = stubCanvas();
    labels = new Labels();
    labels.paint({ palette: {} as never, font: "sans-serif", ratio: 1 });
  });
  afterEach(() => {
    labels.clear();
    vi.restoreAllMocks();
  });
  const painted = () =>
    strokes.filter(({ call }) => call === "fillText").map(({ args }) => args[0]);
  /** Where each name lies on the screen, in pixels. */
  const boxes = () =>
    labels.group.children.map((child) => {
      const sprite = child as Sprite;
      const at = sprite.position.clone().project(camera);
      const pixel = (2 * Math.tan((camera.fov * Math.PI) / 360)) / SIZE.height;
      const [width, height] = [sprite.scale.x / pixel, sprite.scale.y / pixel];
      const x = ((at.x + 1) / 2) * SIZE.width - sprite.center.x * width;
      const y = ((1 - at.y) / 2) * SIZE.height - (1 - sprite.center.y) * height;
      return { x, y, width, height };
    });

  it("names twelve at most, players first, and nobody the eyes don't look at", () => {
    const crowd = Array.from({ length: 40 }, (_, n) => entity(n + 10, { z: -5 - n / 10 }));
    const player = entity(1, { kind: "minecraft:player", name: "AfkBot2", z: -20 });
    const behind = entity(2, { kind: "minecraft:player", name: "AfkBot3", z: 9 });
    const beside = entity(3, { kind: "minecraft:player", name: "AfkBot4", x: 30, z: -3 });
    labels.place([...crowd, player, behind, beside], camera, SIZE);
    expect(painted()).toHaveLength(MOST_NAMES);
    expect(painted()[0]).toBe("AfkBot2");
    expect(painted()).not.toContain("AfkBot3");
    expect(painted()).not.toContain("AfkBot4");
  });

  it("puts one name over the other where they'd lie on each other", () => {
    labels.place(
      Array.from({ length: 5 }, (_, n) => entity(n, { x: n / 20 })),
      camera,
      SIZE,
    );
    const all = boxes();
    expect(all).toHaveLength(5);
    all.forEach((a, n) => {
      for (const b of all.slice(n + 1)) {
        const beside = a.x + a.width <= b.x || b.x + b.width <= a.x;
        expect(beside || a.y + a.height <= b.y || b.y + b.height <= a.y).toBe(true);
      }
    });
  });

  it("paints a name once while its bearer walks, and anew when it's another", () => {
    labels.place([entity(1)], camera, SIZE);
    labels.place([entity(1, { x: 1 })], camera, SIZE);
    expect(painted()).toEqual(["Cow 1"]);
    labels.place([entity(1, { name: "Bessie" })], camera, SIZE);
    expect(painted()).toEqual(["Cow 1", "Bessie"]);
    expect(labels.count).toBe(1);
    labels.place([], camera, SIZE);
    expect(labels.count).toBe(0);
  });
});
