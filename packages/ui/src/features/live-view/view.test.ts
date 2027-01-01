import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { FromCore, Scene, ToCore } from "./core/protocol";
import type { Eyes, EyesInfo } from "./eyes/eyes";
import { HEARTBEAT } from "./form/caps";
import type { Moment } from "./glide";
import { SLOW_EVERY } from "./pace";
import { ANSWER_WITHIN, OUT_OF_SIGHT, UNTOUCHED } from "./rest";
import { type Big, type LiveViewState, needsPicture } from "./state";
import { stubCanvas } from "./testing/canvas";
import { SILENT_AFTER, View } from "./view";

const SCENE: Scene = {
  moves: 1,
  world: "minecraft:overworld",
  area: { center: { x: 0, z: 0 }, radius: 2, lowest: -4, sections: 24 },
  bot: { id: 1, x: 0, y: 64, z: 0, yaw: 0, pitch: 0 },
  eyes: 1.62,
  covered: undefined,
  jumped: false,
  entities: [],
};
const NOTHING_LEFT_OUT = { entities: 0, blockEntities: 0, sections: 0 };
const standing = (kind: "building" | "current" | "behind" | "renewing"): FromCore => ({
  kind: "standing",
  picture: { kind },
  leftOut: NOTHING_LEFT_OUT,
});
const show = (turn: number, empty: boolean): FromCore => ({ kind: "show", turn, empty });
const noTextures: FromCore = {
  kind: "textures",
  textures: "none",
  pixels: new Uint8Array(0),
  count: 0,
};

/** A view whose thread and graphics card the test plays. */
function opened({
  graphics = true,
  loads = true,
  pack = async () => null as Uint8Array | null,
  big = "eyes" as Big,
  slow = undefined as boolean | undefined,
} = {}) {
  const sent: ToCore[] = [];
  const states: LiveViewState[] = [];
  const scenes: (Scene | undefined)[] = [];
  const away: boolean[] = [];
  const eyes = {
    took: [] as FromCore[],
    drawn: [] as (Moment | undefined)[],
    closed: 0,
    painted: 0,
  };
  let core: (message: FromCore) => void = () => {};
  let breaks: () => void = () => {};
  let lose: (lost: boolean) => void = () => {};
  let hostClosed = 0;
  const asked: (readonly string[])[] = [];
  const places = { eyes: document.createElement("div"), map: document.createElement("div") };
  class FakeEyes {
    constructor(_: unknown, told: (lost: boolean) => void) {
      lose = told;
    }
    take(message: FromCore) {
      eyes.took.push(message);
    }
    paint() {
      eyes.painted += 1;
    }
    draw(moment: Moment | undefined) {
      eyes.drawn.push(moment);
    }
    info(): EyesInfo {
      return { drawn: 0, sections: 0, quads: 0, labels: 0, geometries: 0, textures: 0 };
    }
    close() {
      eyes.closed += 1;
    }
  }
  const canvas = document.createElement("canvas");
  const givenBack = vi.fn();
  const view = new View(
    places,
    {
      packFor: (names) => {
        asked.push(names);
        return pack();
      },
      onState: (state) => states.push(state),
      onScene: (scene) => scenes.push(scene),
      onAway: (now) => away.push(now),
    },
    { big, slow },
    {
      openHost: (answer, broke) => {
        core = answer;
        breaks = broke;
        return {
          send: (message) => sent.push(message),
          close: () => {
            hostClosed += 1;
          },
        };
      },
      openGraphics: (place) => {
        if (!graphics) {
          return undefined;
        }
        place.append(canvas);
        const context = {
          getExtension: (name: string) =>
            name === "WEBGL_lose_context" ? { loseContext: () => givenBack() } : null,
        };
        return { canvas, context: context as unknown as WebGL2RenderingContext, pictures: 512 };
      },
      loadEyes: () =>
        loads
          ? Promise.resolve({ Eyes: FakeEyes as unknown as new () => Eyes })
          : Promise.reject(new Error("the chunk didn't load")),
    },
  );
  open.push(view);
  return {
    view,
    sent,
    states,
    scenes,
    away,
    eyes,
    asked,
    places,
    says: (...messages: FromCore[]) => {
      for (const message of messages) {
        core(message);
      }
    },
    breaks: () => breaks(),
    lose: (lost: boolean) => lose(lost),
    closed: () => hostClosed,
    givenBack,
    state: () => states.at(-1),
  };
}

beforeEach(() => {
  stubCanvas();
  vi.useFakeTimers();
});
/** The views a test opened: each listens to the page until it's closed. */
const open: View[] = [];
afterEach(() => {
  for (const view of open.splice(0)) {
    view.close();
  }
  vi.useRealTimers();
  vi.restoreAllMocks();
});

/** Lets promises settle and one frame pass. */
const frame = () => vi.advanceTimersByTimeAsync(20);

describe("View", () => {
  it("opens its core with what the graphics card takes", () => {
    expect(opened().sent).toEqual([{ kind: "open", pictures: 512, marks: undefined }]);
  });

  it("hands a message on as a copy, so that its caller's stays whole", () => {
    const { view, sent } = opened();
    const bytes = Uint8Array.of(1, 2, 3);
    view.take(bytes);
    const message = sent[1];
    expect(message).toEqual({ kind: "message", bytes });
    expect(message?.kind === "message" && message.bytes.buffer !== bytes.buffer).toBe(true);
  });

  it("keeps what the core made until the eyes are loaded, and gives it to them in its order", async () => {
    const { eyes, says, state } = opened();
    const first = [noTextures, show(1, true)];
    says(...first);
    expect(state()?.eyes ?? "starting").toBe("starting");
    await frame();
    expect(eyes.took).toEqual(first);
    expect(state()?.eyes).toBe("shown");
    says(show(2, false));
    expect(eyes.took).toHaveLength(3);
  });

  it.each([
    ["without a graphics card", { graphics: false }, 0],
    ["where the eyes' file doesn't load", { loads: false }, 512],
  ])("goes on with the map alone %s, and says so", async (_, missing, pictures) => {
    const { view, places, says, state, sent } = opened(missing);
    await frame();
    expect(state()).toMatchObject({ eyes: "unavailable", big: "map" });
    expect(places.eyes.childElementCount).toBe(0);
    expect(places.map.childElementCount).toBe(1);
    expect(sent[0]).toMatchObject({ pictures });
    // There's no other picture to make the large one.
    view.show("eyes");
    expect(state()?.big).toBe("map");
    says({ kind: "scene", scene: SCENE });
    await frame();
  });

  it("offers no way back to eyes that turned out not to be there", async () => {
    const { view, away, says } = opened({ loads: false });
    says({ kind: "scene", scene: SCENE });
    view.look(5, 0);
    expect(away).toEqual([true]);
    await frame();
    expect(away).toEqual([true, false]);
  });

  it("gives the graphics card's context back where the eyes never took it", async () => {
    // A browser has room for a few, and keeps each until its canvas is collected.
    const failed = opened({ loads: false });
    await frame();
    expect(failed.givenBack).toHaveBeenCalledOnce();
    const early = opened();
    early.view.close();
    await frame();
    expect(early.givenBack).toHaveBeenCalledOnce();
    expect(early.places.eyes.childElementCount).toBe(0);
    expect(early.eyes.closed).toBe(0);
  });

  it("draws one frame for whatever changed, and none while nothing does", async () => {
    const { view, eyes, says } = opened();
    await frame();
    const before = view.info().frames;
    says(show(1, true), { kind: "scene", scene: SCENE }, noTextures);
    await frame();
    expect(view.info().frames).toBe(before + 1);
    expect(eyes.drawn.at(-1)).toMatchObject({ bot: { x: 0 }, moving: false });
    await vi.advanceTimersByTimeAsync(5_000);
    expect(view.info().frames).toBe(before + 1);
  });

  it("draws frame by frame while the bot is on its way, and then stops", async () => {
    const { view, says } = opened();
    says({ kind: "scene", scene: SCENE });
    await frame();
    const before = view.info().frames;
    says({ kind: "scene", scene: { ...SCENE, moves: 2, bot: { ...SCENE.bot, x: 1 } } });
    await vi.advanceTimersByTimeAsync(1_000);
    const drawn = view.info().frames - before;
    expect(drawn).toBeGreaterThan(5);
    expect(drawn).toBeLessThan(16);
  });

  it("doesn't glide for someone whose system asks for less motion", async () => {
    vi.stubGlobal("matchMedia", (query: string) => ({
      matches: query === "(prefers-reduced-motion: reduce)",
      addEventListener: () => {},
      removeEventListener: () => {},
    }));
    const { view, says } = opened();
    says({ kind: "scene", scene: SCENE });
    await frame();
    const before = view.info().frames;
    says({ kind: "scene", scene: { ...SCENE, moves: 2, bot: { ...SCENE.bot, x: 1 } } });
    await vi.advanceTimersByTimeAsync(1_000);
    expect(view.info().frames).toBe(before + 1);
  });

  it("forgets who was around when the bot enters another world, and not for a new picture", () => {
    const { scenes, says } = opened();
    says(show(1, true), { kind: "scene", scene: SCENE }, show(2, false));
    expect(scenes).toEqual([undefined, SCENE]);
    says(show(3, true));
    expect(scenes).toEqual([undefined, SCENE, undefined]);
  });

  describe("the picture's state", () => {
    it("is what the core says", () => {
      const { says, state } = opened();
      says(standing("building"));
      expect(state()?.picture).toEqual({ kind: "building" });
      says({ ...standing("behind"), leftOut: { ...NOTHING_LEFT_OUT, sections: 3 } } as FromCore);
      expect(state()).toMatchObject({ picture: { kind: "behind" }, leftOut: { sections: 3 } });
    });

    it("is silent once the next sign of life is late, until the next message", async () => {
      expect(SILENT_AFTER).toBeGreaterThan(HEARTBEAT);
      expect(SILENT_AFTER).toBeLessThan(2 * HEARTBEAT);
      const { view, says, state } = opened();
      view.take(Uint8Array.of(1));
      says(standing("current"));
      await vi.advanceTimersByTimeAsync(SILENT_AFTER - 1);
      expect(state()?.picture.kind).toBe("current");
      await vi.advanceTimersByTimeAsync(1);
      expect(state()?.picture.kind).toBe("silent");
      view.take(Uint8Array.of(1));
      expect(state()?.picture.kind).toBe("current");
    });

    it("is silent however much the core makes by itself, until the agent is heard again", async () => {
      const { view, says, state } = opened();
      view.take(Uint8Array.of(1));
      says(standing("current"));
      await vi.advanceTimersByTimeAsync(SILENT_AFTER);
      // Another jar's pack came, so all of it is made anew.
      says(standing("renewing"));
      expect(state()?.picture.kind).toBe("silent");
      says(standing("current"));
      expect(state()?.picture.kind).toBe("silent");
      await vi.advanceTimersByTimeAsync(5 * SILENT_AFTER);
      expect(state()?.picture.kind).toBe("silent");
      view.take(Uint8Array.of(1));
      expect(state()?.picture.kind).toBe("current");
    });

    it("stays behind however long nothing comes: that says more than silence", async () => {
      const { view, says, state } = opened();
      view.take(Uint8Array.of(1));
      says(standing("behind"));
      await vi.advanceTimersByTimeAsync(2 * SILENT_AFTER);
      expect(state()?.picture.kind).toBe("behind");
    });

    it("is stopped for good when the core's thread breaks off", async () => {
      const { view, breaks, sent, state } = opened();
      view.take(Uint8Array.of(1));
      breaks();
      const before = sent.length;
      view.take(Uint8Array.of(1));
      await vi.advanceTimersByTimeAsync(2 * SILENT_AFTER);
      expect(state()?.picture.kind).toBe("stopped");
      expect(sent).toHaveLength(before);
    });
  });

  describe("the eyes' state", () => {
    it("says when the graphics card goes, and draws again when it's back", async () => {
      const { view, lose, state } = opened();
      await frame();
      lose(true);
      expect(state()?.eyes).toBe("lost");
      const before = view.info().frames;
      await frame();
      lose(false);
      expect(state()?.eyes).toBe("shown");
      await frame();
      expect(view.info().frames).toBeGreaterThan(before);
    });

    it("says when the bot's head is in a block, and not when it isn't known where it is", async () => {
      const { says, state } = opened();
      await frame();
      says({ kind: "scene", scene: { ...SCENE, covered: "block" } });
      expect(state()?.eyes).toBe("covered");
      says({ kind: "scene", scene: { ...SCENE, covered: "unknown" } });
      expect(state()?.eyes).toBe("shown");
    });
  });

  describe("the pack", () => {
    const names: FromCore = { kind: "names", names: ["minecraft:stone"] };

    it("is asked for by the names, and handed on", async () => {
      const { asked, says, sent, state } = opened({ pack: async () => Uint8Array.of(7) });
      says(names);
      expect(state()?.textures).toBe("asked");
      await frame();
      expect(asked).toEqual([["minecraft:stone"]]);
      expect(sent.at(-1)).toEqual({ kind: "pack", bytes: Uint8Array.of(7) });
      says({ ...noTextures, textures: "shown" } as FromCore);
      expect(state()?.textures).toBe("shown");
    });

    it.each([
      ["is none", async () => null],
      ["fails", () => Promise.reject(new Error("no jar"))],
      [
        "breaks at once",
        () => {
          throw new Error("no jar");
        },
      ],
    ])("is none where it %s", async (_, pack) => {
      const { says, sent } = opened({ pack });
      says(names);
      await frame();
      expect(sent.at(-1)).toEqual({ kind: "pack", bytes: null });
    });

    it("is asked for again when the app has another jar", () => {
      const { view, sent } = opened();
      view.askAgain();
      expect(sent.at(-1)).toEqual({ kind: "ask_again" });
    });
  });

  it("says once that the person looks elsewhere, and once that they look back", async () => {
    const { view, away, says } = opened();
    view.look(5, 0);
    expect(away).toEqual([]);
    says({ kind: "scene", scene: SCENE });
    view.look(5, 0);
    view.look(5, 0);
    view.home();
    view.home();
    expect(away).toEqual([true, false]);
  });

  it("begins with the picture the person chose, and keeps the map for a PC without eyes", () => {
    expect(opened({ big: "map" }).states[0]).toMatchObject({ big: "map", eyes: "starting" });
    expect(opened({ big: "eyes" }).states[0]).toMatchObject({ big: "eyes", eyes: "starting" });
  });

  it("brings the picture that gets small back to the bot", async () => {
    const { view, away, says, eyes } = opened();
    const map = { x: -40, z: -40, size: 80, spots: new Uint8Array(6400) };
    const blank = { pixels: new Uint8ClampedArray(25_600), heights: new Int16Array(6400) };
    says({ kind: "scene", scene: SCENE }, { kind: "map", map: { ...map, ...blank } });
    await frame();
    view.look(90, 0);
    view.show("map");
    await frame();
    expect(eyes.drawn.at(-1)?.look).toEqual({ yaw: 0, pitch: 0 });
    expect(away).toEqual([true, false]);
    view.pan(30, 0);
    view.zoom(2);
    expect(away).toEqual([true, false, true]);
    view.show("eyes");
    expect(away).toEqual([true, false, true, false]);
  });

  describe("while nobody watches", () => {
    const hide = (hidden: boolean) => {
      vi.spyOn(document, "hidden", "get").mockReturnValue(hidden);
      document.dispatchEvent(new Event("visibilitychange"));
    };
    const watched = async () => {
      const all = opened();
      all.view.take(Uint8Array.of(1));
      all.says(standing("current"), { kind: "scene", scene: SCENE });
      await frame();
      return all;
    };
    const lastKinds = (sent: ToCore[], count: number) => sent.slice(-count).map(({ kind }) => kind);

    it("pauses with its window out of sight, draws and takes nothing, and comes back", async () => {
      const { view, says, sent, state } = await watched();
      hide(true);
      await vi.advanceTimersByTimeAsync(OUT_OF_SIGHT);
      expect(state()?.rest).toEqual({ kind: "paused" });
      expect(sent.at(-1)).toEqual({ kind: "left" });
      says(standing("behind"));
      const [frames, handed] = [view.info().frames, sent.length];
      view.take(Uint8Array.of(1));
      says({ kind: "scene", scene: { ...SCENE, moves: 2, bot: { ...SCENE.bot, x: 1 } } });
      await vi.advanceTimersByTimeAsync(2 * SILENT_AFTER);
      expect([view.info().frames, sent.length]).toEqual([frames, handed]);
      expect(needsPicture(state() as LiveViewState)).toBe(false);
      hide(false);
      expect(state()).toMatchObject({ rest: { kind: "none" }, picture: { kind: "behind" } });
      expect(needsPicture(state() as LiveViewState)).toBe(true);
      await frame();
      expect(view.info().frames).toBe(frames + 1);
      view.take(Uint8Array.of(1));
      expect(lastKinds(sent, 1)).toEqual(["message"]);
    });

    it("goes by its holder's word on the window, where it has one: a covered one isn't gone", async () => {
      const { view, state } = await watched();
      view.minimised(false);
      hide(true);
      await vi.advanceTimersByTimeAsync(2 * OUT_OF_SIGHT);
      expect(state()?.rest).toEqual({ kind: "none" });
      view.minimised(true);
      await vi.advanceTimersByTimeAsync(OUT_OF_SIGHT);
      expect(state()?.rest).toEqual({ kind: "paused" });
      view.minimised(false);
      expect(state()?.rest).toEqual({ kind: "none" });
    });

    it("goes on without the focus, such as on a second monitor", async () => {
      const { state } = await watched();
      dispatchEvent(new Event("blur"));
      await vi.advanceTimersByTimeAsync(2 * OUT_OF_SIGHT);
      expect(state()?.rest).toEqual({ kind: "none" });
    });

    it("asks after an hour without a touch, and ends; the person can watch again", async () => {
      const { view, sent, state } = await watched();
      await vi.advanceTimersByTimeAsync(UNTOUCHED - 1_000);
      dispatchEvent(new KeyboardEvent("keydown", { key: "a" }));
      await vi.advanceTimersByTimeAsync(UNTOUCHED - 1_000);
      expect(state()?.rest.kind).toBe("none");
      // A page that changes under a pointer that lies still tells of a move by nothing.
      const still = new MouseEvent("pointermove", { movementX: 0, movementY: 0 });
      dispatchEvent(still);
      await vi.advanceTimersByTimeAsync(1_000);
      expect(state()?.rest.kind).toBe("asks");
      expect(lastKinds(sent, 1)).toEqual(["message"]);
      await vi.advanceTimersByTimeAsync(ANSWER_WITHIN);
      expect(state()?.rest.kind).toBe("ended");
      expect(lastKinds(sent, 1)).toEqual(["left"]);
      view.goOn();
      expect(state()?.rest.kind).toBe("none");
    });
  });

  describe("on a PC that draws slowly", () => {
    it("draws ten pictures a second and less far, and says so", async () => {
      const { view, says, sent, state } = opened({ slow: true });
      expect(state()?.slow).toBe(true);
      expect(sent.at(-1)).toEqual({ kind: "reach", chunks: 1 });
      await frame();
      const before = view.info().frames;
      for (let moves = 2; moves < 12; moves += 1) {
        says({ kind: "scene", scene: { ...SCENE, moves, bot: { ...SCENE.bot, x: moves / 2 } } });
        await vi.advanceTimersByTimeAsync(200);
      }
      const drawn = view.info().frames - before;
      expect(drawn).toBeGreaterThan(12);
      expect(drawn).toBeLessThanOrEqual(2_000 / SLOW_EVERY + 1);
    });

    it("finds out by how long the page takes after its pictures, and not for a fast one", async () => {
      const slow = async (ms: number) => {
        const late = vi.spyOn(globalThis, "requestAnimationFrame");
        late.mockImplementation((run) => setTimeout(run, ms) as unknown as number);
        const { view, state } = opened();
        for (let n = 0; n < 40; n += 1) {
          view.home();
          await vi.advanceTimersByTimeAsync(2 * ms);
        }
        late.mockRestore();
        return state()?.slow;
      };
      expect(await slow(16)).toBe(false);
      expect(await slow(90)).toBe(true);
    });
  });

  it("reads the colours again when the theme changes", async () => {
    const { eyes } = opened();
    await frame();
    const before = eyes.painted;
    document.documentElement.classList.add("dark");
    await frame();
    expect(eyes.painted).toBe(before + 1);
  });

  it("leaves nothing behind when it's closed", async () => {
    const { view, eyes, places, says, states, closed, sent } = opened();
    await frame();
    view.close();
    expect([eyes.closed, closed(), places.map.childElementCount]).toEqual([1, 1, 0]);
    const [told, drawn, handed] = [states.length, eyes.drawn.length, sent.length];
    says(standing("current"), { kind: "scene", scene: SCENE }, show(1, true));
    view.take(Uint8Array.of(1));
    document.documentElement.classList.add("dark");
    dispatchEvent(new Event("resize"));
    await vi.advanceTimersByTimeAsync(2 * SILENT_AFTER);
    expect([states.length, eyes.drawn.length, sent.length]).toEqual([told, drawn, handed]);
    expect(vi.getTimerCount()).toBe(0);
  });

  it("frees the canvas of eyes that were still loading when it was closed", async () => {
    const { view, eyes, places } = opened();
    view.close();
    await frame();
    expect(places.eyes.childElementCount).toBe(0);
    expect(eyes.drawn).toEqual([]);
  });
});
