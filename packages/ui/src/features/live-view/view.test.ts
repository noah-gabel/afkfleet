import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { FromCore, Scene, ToCore } from "./core/protocol";
import type { Eyes, EyesInfo } from "./eyes/eyes";
import type { Moment } from "./glide";
import type { LiveViewState } from "./state";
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
} = {}) {
  const sent: ToCore[] = [];
  const states: LiveViewState[] = [];
  const scenes: (Scene | undefined)[] = [];
  const looks: boolean[] = [];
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
      onLook: (away) => looks.push(away),
    },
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
    looks,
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
    // There's no other picture to make the big one.
    view.show("eyes");
    expect(state()?.big).toBe("map");
    says({ kind: "scene", scene: SCENE });
    await frame();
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

    it("is silent once three signs of life didn't come, until the next message", async () => {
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
    const { view, looks, says } = opened();
    view.look(5, 0);
    expect(looks).toEqual([]);
    says({ kind: "scene", scene: SCENE });
    view.look(5, 0);
    view.look(5, 0);
    view.lookBack();
    view.lookBack();
    expect(looks).toEqual([true, false]);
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
