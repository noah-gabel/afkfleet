import { describe, expect, it } from "vitest";

import type { Scene, SceneEntity } from "./core/protocol";
import { MOVES_EVERY } from "./form/caps";
import { Motion, turned } from "./glide";

const COW: SceneEntity = {
  id: 7,
  kind: "minecraft:cow",
  name: "",
  x: 10,
  y: 64,
  z: 0,
  width: 1,
  height: 1.4,
  yaw: 0,
  open: "sky",
};
const scene = (moves: number, x: number, more: Partial<Scene> = {}, yaw = 0): Scene => ({
  moves,
  world: "minecraft:overworld",
  area: { center: { x: 0, z: 0 }, radius: 2, lowest: -4, sections: 24 },
  bot: { id: 1, x, y: 64, z: 0, yaw, pitch: 10 },
  eyes: 1.62,
  covered: undefined,
  jumped: false,
  entities: [],
  ...more,
});

function having(...scenes: Scene[]): Motion {
  const motion = new Motion();
  for (const one of scenes) {
    motion.take(one, 0);
  }
  return motion;
}

describe("Motion", () => {
  it("is nowhere before the first scene, and looking around does nothing then", () => {
    const motion = new Motion();
    motion.look(10, 0, 0);
    expect(motion.at(0)).toBeUndefined();
    expect(motion.looksAway).toBe(false);
  });

  it("stands still where the first scene puts the bot", () => {
    expect(having(scene(1, 5)).at(0)).toMatchObject({ bot: { x: 5 }, moving: false });
  });

  it("goes from one place to the next in the time until another is told", () => {
    const motion = having(scene(1, 0), scene(2, 1));
    expect(motion.at(0)).toMatchObject({ bot: { x: 0 }, moving: true });
    expect(motion.at(MOVES_EVERY / 2)?.bot.x).toBeCloseTo(0.5);
    expect(motion.at(MOVES_EVERY)).toMatchObject({ bot: { x: 1 }, moving: false });
  });

  it("goes on from where it is when the next word comes early", () => {
    const motion = having(scene(1, 0), scene(2, 1));
    motion.take(scene(3, 2), MOVES_EVERY / 2);
    expect(motion.at(MOVES_EVERY / 2)?.bot.x).toBeCloseTo(0.5);
    expect(motion.at(MOVES_EVERY)?.bot.x).toBeCloseTo(1.25);
  });

  it.each([
    ["a jump", scene(2, 1, { jumped: true })],
    ["another world", scene(2, 1, { world: "minecraft:the_nether" })],
    ["a way nobody goes in that time", scene(2, 9)],
  ])("is there at once after %s", (_, next) => {
    const { x, yaw } = next.bot;
    expect(having(scene(1, 0), next).at(0)).toMatchObject({ bot: { x, yaw }, moving: false });
  });

  it("doesn't glide for someone who asked for less motion", () => {
    const motion = new Motion();
    motion.calm = true;
    motion.take(scene(1, 0, { entities: [COW] }), 0);
    motion.take(scene(2, 1, { entities: [{ ...COW, x: 11 }] }), 0);
    expect(motion.at(0)).toMatchObject({ bot: { x: 1 }, entities: [{ x: 11 }], moving: false });
  });

  it("turns the shorter way around", () => {
    const motion = having(scene(1, 0, {}, 170), scene(2, 0, {}, -170));
    expect(turned(motion.at(MOVES_EVERY / 2)?.bot.yaw ?? 0)).toBeCloseTo(-180);
    expect([turned(540), turned(-190), turned(20)]).toEqual([-180, 170, 20]);
  });

  it("glides who is around, also while the bot jumps, and shows a new one where it is", () => {
    const motion = having(scene(1, 0, { entities: [COW] }));
    const sheep = { ...COW, id: 8, x: 3 };
    motion.take(scene(2, 50, { jumped: true, entities: [{ ...COW, x: 11 }, sheep] }), 0);
    expect(motion.at(MOVES_EVERY / 2)?.entities.map(({ x }) => x)).toEqual([10.5, 3]);
  });

  it("isn't under way when a word says that all stand where they stood", () => {
    const motion = having(scene(1, 0, { entities: [COW] }), scene(2, 0, { entities: [COW] }));
    expect(motion.at(0)?.moving).toBe(false);
    motion.take(scene(3, 0, { entities: [{ ...COW, yaw: 90 }] }), 0);
    expect(motion.at(0)?.moving).toBe(true);
  });

  it("starts no way anew for a scene in which nothing moved", () => {
    const motion = having(scene(1, 0), scene(2, 1));
    motion.take(scene(2, 1, { entities: [COW] }), MOVES_EVERY / 2);
    expect(motion.at(MOVES_EVERY)).toMatchObject({ bot: { x: 1 }, moving: false });
  });

  it("looks where the person turns, goes on with the bot, and back when asked", () => {
    const motion = having(scene(1, 0, {}, 20));
    motion.look(30, -200, 0);
    motion.take(scene(2, 1, {}, 90), 0);
    expect(motion.looksAway).toBe(true);
    expect(motion.at(MOVES_EVERY)).toMatchObject({
      look: { yaw: 50, pitch: -90 },
      bot: { x: 1, yaw: 90 },
    });
    motion.lookBack();
    expect(motion.at(MOVES_EVERY)).toMatchObject({ look: { yaw: 90, pitch: 10 } });
  });

  it("forgets a world that's gone", () => {
    const motion = having(scene(1, 0, { entities: [COW] }));
    motion.take(undefined, 0);
    expect(motion.at(0)).toBeUndefined();
  });
});
