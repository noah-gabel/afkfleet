import { describe, expect, it } from "vitest";

import type { Scene, SceneEntity } from "./core/protocol";
import { shapeOf } from "./shapes";
import { AT_FIRST, type LiveViewState, needsPicture } from "./state";
import {
  calledOf,
  eyesNotice,
  leftOutLine,
  noticeOf,
  shortened,
  standsAt,
  swapTo,
  wayOf,
  whoIsNear,
} from "./texts";

const COW: SceneEntity = {
  id: 2,
  kind: "minecraft:cow",
  name: "",
  x: 0,
  y: 64,
  z: 5,
  width: 1,
  height: 1,
  yaw: 0,
};
const scene = (entities: SceneEntity[], yaw = 0): Scene => ({
  moves: 1,
  world: "minecraft:the_nether",
  area: { center: { x: 0, z: 0 }, radius: 2, lowest: 0, sections: 16 },
  bot: { id: 1, x: 0.5, y: 64, z: -0.5, yaw, pitch: 40 },
  eyes: 1.62,
  covered: undefined,
  jumped: false,
  entities,
});
const state = (more: Partial<LiveViewState>): LiveViewState => ({ ...AT_FIRST, ...more });

describe("the view's words", () => {
  it.each([
    [0, "south"],
    [90, "west"],
    [180, "north"],
    [-90, "east"],
    [-45, "south-east"],
    [350, "south"],
    [765, "south-west"],
  ])("know where a yaw of %s looks", (yaw, way) => {
    expect(wayOf(yaw)).toBe(way);
  });

  it("say where the bot stands and where it looks", () => {
    expect(standsAt(scene([], 90))).toBe(
      "The bot stands at 0, 64, -1 in the nether and looks west and down.",
    );
  });

  it("say who is near, the nearest first, and where", () => {
    const words = whoIsNear(
      scene([
        { ...COW, x: 20 },
        { ...COW, name: "AfkBot2", kind: "minecraft:player", x: 0.5, z: -10.5 },
        { ...COW, kind: "", x: 0.5, y: 64, z: -0.5 },
        { ...COW, x: -0.5, z: -0.5 },
      ]),
    );
    expect(words).toBe(
      "Near it: Something, right here; Cow, 1 block west; AfkBot2 (player), 10 blocks north; Cow, 20 blocks east.",
    );
    expect(whoIsNear(scene([]))).toBe("Nobody is near.");
  });

  it("name eight of a crowd, and count the others", () => {
    const words = whoIsNear(scene(Array.from({ length: 20 }, () => COW)));
    expect(words.split(";")).toHaveLength(9);
    expect(words).toMatch(/; and 12 more\.$/);
  });

  it("call someone by their name, and otherwise by what they are", () => {
    expect(calledOf({ name: "Bessie", kind: "minecraft:cow" })).toBe("Bessie");
    expect(calledOf({ name: "", kind: "minecraft:iron_golem" })).toBe("Iron golem");
    expect(calledOf({ name: "", kind: "" })).toBe("Something");
  });

  it("cut a name that's too long between two characters", () => {
    expect(shortened("x".repeat(32))).toBe("x".repeat(32));
    expect(shortened("🐮".repeat(33))).toBe(`${"🐮".repeat(31)}…`);
  });

  it("have a notice for every state but the one in which all is well", () => {
    const kinds = ["waiting", "building", "behind", "renewing", "silent", "stopped"] as const;
    const told = kinds.map((kind) => noticeOf(state({ picture: { kind } })));
    expect(new Set(told).size).toBe(kinds.length);
    expect(told).not.toContain(undefined);
    expect(noticeOf(state({ picture: { kind: "other_version", version: 9 } }))).toMatch(/version/);
    expect(noticeOf(state({ picture: { kind: "current" } }))).toBeUndefined();
    expect(eyesNotice(state({ eyes: "unavailable" }))).toMatch(/only the map/);
    expect(eyesNotice(state({ eyes: "lost" }))).toMatch(/map goes on/);
    expect(eyesNotice(state({ eyes: "covered" }))).toMatch(/in a block/);
    expect(eyesNotice(state({ eyes: "shown" }))).toBeUndefined();
  });

  it("say what's left out, and nothing where all is there", () => {
    const leftOut = { entities: 3, blockEntities: 0, sections: 2 };
    expect(leftOutLine(state({ leftOut }))).toBe(
      "Not shown: 3 farther creatures and things and some of the farther blocks.",
    );
    expect(leftOutLine(AT_FIRST)).toBeUndefined();
  });

  it("name the picture that gets big", () => {
    expect([swapTo("map"), swapTo("eyes")]).toEqual([
      "Show the map big",
      "Show the bot's eyes big",
    ]);
  });
});

describe("shapeOf", () => {
  it.each([
    ["minecraft:player", "player", true],
    ["minecraft:cow", "mob", true],
    ["minecraft:villager", "mob", true],
    ["example:dragonfly", "mob", true],
    ["minecraft:item", "thing", false],
    ["minecraft:spectral_arrow", "thing", false],
    ["minecraft:oak_chest_boat", "thing", false],
    ["minecraft:hopper_minecart", "thing", false],
    ["minecraft:glow_item_frame", "thing", false],
    ["", "thing", false],
  ])("has a tone and maybe a label for %j", (kind, tone, labelled) => {
    expect(shapeOf(kind)).toEqual({ kind: "box", tone, labelled });
  });
});

describe("needsPicture", () => {
  it("says when whoever holds the view asks the agent for a picture", () => {
    const needs = (
      ["waiting", "building", "current", "behind", "renewing", "silent"] as const
    ).filter((kind) => needsPicture(state({ picture: { kind } })));
    expect(needs).toEqual(["waiting", "behind"]);
  });
});
