// The live view in Edge, under the release CSP (Plan.md P18.9, ADR-0078): what jsdom can't do, the
// graphics card, the worker and the canvases. The page is app/liveView.tsx, with made-up messages.
// Everything is drawn in software, so that a runner without a graphics card does the same.
import type { Locator, Page } from "@playwright/test";

import type { LiveViewHook } from "../app/liveView";
import { LIVE_VIEW_HOOK } from "../app/marker";
import { expect, test } from "../fixtures";
import { inScheme, measured } from "./theme";

test.use({
  launchOptions: { args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] },
  viewport: { width: 1000, height: 760 },
});

/** The page's agent, which a spec tells what to tell. */
const agentOf = (page: Page) =>
  page.evaluateHandle((name) => Reflect.get(window, name) as LiveViewHook, LIVE_VIEW_HOOK);

/** Lets the page's agent do something. */
async function agent<T>(page: Page, does: (agent: LiveViewHook) => T): Promise<Awaited<T>> {
  return (await (await agentOf(page)).evaluate(does)) as Awaited<T>;
}

const eyesOf = (page: Page) => page.locator('[data-slot="live-view-eyes"]');
const mapOf = (page: Page) => page.locator('[data-slot="live-view-map"]');

/** Opens the page, with `world` told as soon as the view listens. */
async function opened(
  page: Page,
  world?: "farm" | "far" | "hills" | "terrain",
  more: string = "",
): Promise<void> {
  await page.goto(`/?page=live-view${world === undefined ? "" : `&world=${world}`}${more}`);
  await expect(page.getByRole("region", { name: "Live view" })).toBeVisible();
  await expect(eyesOf(page).locator("canvas")).toBeVisible();
  // The page's buttons over the view may take another line in the app's own letters.
  await page.evaluate(async () => {
    await document.fonts.ready;
  });
  if (world !== undefined) {
    await stands(page, "current");
    await still(page);
  }
}

/** Waits until the view says that its picture stands so. */
async function stands(page: Page, kind: string): Promise<void> {
  await expect.poll(() => agent(page, (view) => view.states.at(-1)?.picture.kind)).toBe(kind);
}

const drawn = (page: Page) => agent(page, (view) => view.info()?.eyes?.drawn ?? 0);

/** Waits until nothing is drawn any more, and answers how many pictures were. */
async function still(page: Page): Promise<number> {
  let before = -1;
  await expect
    .poll(
      async () => {
        const now = await drawn(page);
        const same = now === before && now > 0;
        before = now;
        return same;
      },
      { intervals: [400] },
    )
    .toBe(true);
  return before;
}

type Colour = readonly [number, number, number];

/** How many pixels of a picture are others in another one. */
async function different(page: Page, one: Buffer, other: Buffer): Promise<number> {
  return page.evaluate(
    async (pictures) => {
      const [a = [], b = []] = await Promise.all(
        pictures.map(async (data) => {
          const image = new Image();
          image.src = `data:image/png;base64,${data}`;
          await image.decode();
          const canvas = document.createElement("canvas");
          canvas.width = image.width;
          canvas.height = image.height;
          const context = canvas.getContext("2d");
          context?.drawImage(image, 0, 0);
          return context?.getImageData(0, 0, canvas.width, canvas.height).data ?? [];
        }),
      );
      let count = 0;
      for (let at = 0; at < a.length; at += 4) {
        const same = [0, 1, 2].every((n) => Math.abs((a[at + n] ?? 0) - (b[at + n] ?? 0)) <= 3);
        count += same ? 0 : 1;
      }
      return count;
    },
    [one.toString("base64"), other.toString("base64")],
  );
}

/** The colours at places of a picture, told in parts of its width and height. */
async function colours(
  page: Page,
  of: Locator,
  places: readonly (readonly [number, number])[],
): Promise<readonly Colour[]> {
  const png = (await of.screenshot()).toString("base64");
  return page.evaluate(
    async ([data, at]) => {
      const image = new Image();
      image.src = `data:image/png;base64,${data}`;
      await image.decode();
      const canvas = document.createElement("canvas");
      canvas.width = image.width;
      canvas.height = image.height;
      const context = canvas.getContext("2d");
      context?.drawImage(image, 0, 0);
      return at.map(([x, y]) => {
        const pixel = context?.getImageData(x * image.width, y * image.height, 1, 1).data ?? [];
        return [pixel[0] ?? 0, pixel[1] ?? 0, pixel[2] ?? 0] as const;
      });
    },
    [png, places] as const,
  );
}

/** A token's colour where the page stands. */
const token = (page: Page, name: string): Promise<Colour> =>
  page.evaluate((property) => {
    const hex = getComputedStyle(document.documentElement).getPropertyValue(property).trim();
    const number = Number.parseInt(hex.slice(1), 16);
    return [(number >> 16) & 255, (number >> 8) & 255, number & 255] as const;
  }, name);

const near = (one: Colour, other: Colour) =>
  one.every((part, n) => Math.abs(part - (other[n] ?? 0)) <= 3);

/** Places all over a picture, but where the small one lies and the words. */
const GRID = [0.15, 0.3, 0.45, 0.6].flatMap((x) =>
  [0.25, 0.45, 0.6, 0.75].map((y) => [x, y] as const),
);

test("nothing of it is loaded before it's opened", async ({ page }) => {
  const asked: string[] = [];
  page.on("request", (request) => asked.push(request.url()));
  const scripts = () => asked.filter((url) => /\/(?:LiveView|eyes|worker)-[^/]*\.js$/.test(url));
  await page.goto("/?page=live-view&open=no");
  await expect(page.getByRole("button", { name: "Open the view" })).toBeVisible();
  expect(scripts()).toEqual([]);
  await page.getByRole("button", { name: "Open the view" }).click();
  await expect(eyesOf(page).locator("canvas")).toBeVisible();
  await expect.poll(() => scripts().length).toBe(3);
  await expect.poll(() => page.workers().length).toBe(1);
});

/** How much of the page something takes. */
const area = async (of: Locator) => {
  const box = await of.boundingBox();
  return (box?.width ?? 0) * (box?.height ?? 0);
};

test("what the bot sees is large beside the map, one press swaps them, and the PC keeps it", async ({
  page,
}) => {
  await opened(page, "farm");
  expect(await area(eyesOf(page))).toBeGreaterThan(2 * (await area(mapOf(page))));
  await page.getByRole("button", { name: "Map: make it large" }).click();
  expect(await area(mapOf(page))).toBeGreaterThan(2 * (await area(eyesOf(page))));
  await expect(page.getByRole("application", { name: "Map, north up" })).toBeFocused();
  // Another view begins with it, as another bot's would.
  await opened(page, "farm");
  expect(await area(mapOf(page))).toBeGreaterThan(2 * (await area(eyesOf(page))));
  // The same key turns back, from wherever in the view the focus is.
  await page.getByRole("button", { name: "Closer" }).focus();
  await page.keyboard.press("m");
  await expect(page.getByRole("application", { name: "What AfkBot1 sees" })).toBeFocused();
  expect(await area(eyesOf(page))).toBeGreaterThan(2 * (await area(mapOf(page))));
});

test("the large map is moved by hand and by keys, looked at closer, and goes back to the bot", async ({
  page,
}) => {
  await opened(page, "farm");
  await page.getByRole("button", { name: "Map: make it large" }).click();
  await still(page);
  const map = page.getByRole("application", { name: "Map, north up" });
  const back = page.getByRole("button", { name: "Back to AfkBot1" });
  const before = await colours(page, map, GRID);
  const moves: readonly (() => Promise<unknown>)[] = [
    () => page.keyboard.press("ArrowLeft"),
    () => page.keyboard.press("+"),
    () => page.getByRole("button", { name: "Farther away" }).click(),
    async () => {
      const box = await map.boundingBox();
      await page.mouse.move((box?.x ?? 0) + 200, (box?.y ?? 0) + 200);
      await page.mouse.wheel(0, -400);
    },
    async () => {
      await page.mouse.down();
      await page.mouse.move(600, 400, { steps: 4 });
      await page.mouse.up();
    },
  ];
  for (const move of moves) {
    await expect(back).toHaveCount(0);
    await map.focus();
    await move();
    await expect(back).toBeVisible();
    await still(page);
    expect(await colours(page, map, GRID)).not.toEqual(before);
    await back.click();
    await still(page);
    expect(await colours(page, map, GRID)).toEqual(before);
  }
});

test("nothing that comes or goes moves what's in the view", async ({ page }) => {
  await opened(page);
  const places = async () => [
    await page.getByRole("region", { name: "Live view" }).boundingBox(),
    await eyesOf(page).boundingBox(),
    await page.locator('[data-slot="live-view-near"]').boundingBox(),
    await page.locator('[data-slot="live-view-drawn"]').boundingBox(),
  ];
  const before = await places();
  await agent(page, (view) => view.play("farm"));
  await stands(page, "current");
  const near = page.locator('[data-slot="live-view-near"]');
  await expect(near).toContainText("AfkBot2 (player), ");
  expect(await places()).toEqual(before);
  await page.getByRole("button", { name: "Lose a message" }).click();
  await expect(page.getByRole("status")).toContainText("This picture is old");
  expect(await places()).toEqual(before);
});

test("after an hour without a touch it asks, ends, and draws nothing until it's wanted", async ({
  page,
}) => {
  await opened(page, "farm");
  await agent(page, (view) => view.skip(60 * 60_000));
  await expect(page.getByRole("alert")).toContainText("Are you still watching?");
  await agent(page, (view) => view.skip(30_000));
  await expect(page.getByRole("alert")).toContainText("The view ended");
  const before = await drawn(page);
  await agent(page, (view) => view.move({ x: 1.5 }));
  await page.waitForTimeout(300);
  expect(await drawn(page)).toBe(before);
  await page.getByRole("button", { name: "Watch again" }).click();
  await stands(page, "behind");
  await agent(page, (view) => view.play("farm"));
  await stands(page, "current");
});

test("a PC that draws slowly shows less far, and says so", async ({ page }) => {
  await opened(page, "farm", "&pace=slow");
  await expect(page.getByText(/^This PC draws slowly/)).toBeVisible();
  const slow = await agent(page, (view) => view.info()?.eyes?.sections ?? 0);
  await opened(page, "farm");
  expect(await agent(page, (view) => view.info()?.eyes?.sections ?? 0)).toBeGreaterThan(slow);
});

test("the person looks around by dragging and by keys, and back, and the bot doesn't turn", async ({
  page,
}) => {
  await opened(page, "farm");
  const eyes = page.getByRole("application", { name: "What AfkBot1 sees" });
  const back = page.getByRole("button", { name: "Look where AfkBot1 looks" });
  const before = await colours(page, eyes, GRID);
  const arrow = await colours(page, mapOf(page), [[0.5, 0.5]]);
  await expect(back).toHaveCount(0);

  await eyes.focus();
  await page.keyboard.press("ArrowLeft");
  await page.keyboard.press("ArrowUp");
  await expect(back).toBeVisible();
  await still(page);
  expect(await colours(page, eyes, GRID)).not.toEqual(before);
  await page.keyboard.press("Home");
  await expect(back).toHaveCount(0);
  await still(page);
  expect(await colours(page, eyes, GRID)).toEqual(before);

  const box = await eyes.boundingBox();
  const [x, y] = [(box?.x ?? 0) + 200, (box?.y ?? 0) + 200];
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + 90, y + 20, { steps: 4 });
  await page.mouse.up();
  await expect(back).toBeVisible();
  // The hand let go: the view doesn't follow it any more.
  const after = await still(page);
  await page.mouse.move(x, y, { steps: 4 });
  await page.waitForTimeout(200);
  expect(await drawn(page)).toBe(after);
  expect(await colours(page, mapOf(page), [[0.5, 0.5]])).toEqual(arrow);
  await back.click();
  await still(page);
  expect(await colours(page, eyes, GRID)).toEqual(before);
});

test("a bot far away sees the same, and nothing in the page says where it is", async ({ page }) => {
  // Every text that's painted on a canvas of the page.
  await page.addInitScript(() => {
    const painted: string[] = [];
    Object.defineProperty(window, "painted", { value: painted });
    const real = CanvasRenderingContext2D.prototype.fillText;
    CanvasRenderingContext2D.prototype.fillText = function (text, ...more) {
      painted.push(text);
      Reflect.apply(real, this, [text, ...more]);
    };
  });
  /** What's painted and all the view's words, those that are only heard too. */
  const said = async () => {
    const painted = await page.evaluate(() => Reflect.get(window, "painted") as string[]);
    const view = page.getByRole("region", { name: "Live view" });
    return [...painted, (await view.textContent()) ?? "", await view.ariaSnapshot()].join("\n");
  };
  const seen: (readonly Colour[])[] = [];
  for (const world of ["farm", "far"] as const) {
    await opened(page, world);
    seen.push(await colours(page, eyesOf(page), GRID));
    await page.getByRole("button", { name: "Map: make it large" }).click();
    await still(page);
    seen.push(await colours(page, mapOf(page), GRID));
    const words = await said();
    expect(words).toContain("AfkBot1 looks south.");
    expect(words).toContain("AfkBot2");
    // Who's near the bot, by how far that is, and nothing else with a number.
    const numbers = new Set(words.replace(/AfkBot\d/g, "").match(/\d+/g));
    expect([...numbers].sort()).toEqual(["14", "19", "21", "7"]);
    await page.keyboard.press("m");
  }
  const [eyes, map, farEyes, farMap] = seen;
  expect(farEyes).toEqual(eyes);
  expect(farMap).toEqual(map);
});

test("at the world's border everything is drawn where it stands, as in the world's middle", async ({
  page,
}) => {
  const steps = [
    (view: LiveViewHook) => view.move({ x: 0.5, z: 5.5 }, true),
    (view: LiveViewHook) => view.move({ x: 0.75, z: 5.75, yaw: 30, pitch: 25 }, true),
    (view: LiveViewHook) => view.move({ x: 15.5, z: 15.25, yaw: 75 }, true),
    (view: LiveViewHook) => view.move({ x: 16.5, z: 15.25, yaw: 75 }, true),
  ] as const;
  const pictures: Buffer[][] = [];
  for (const play of [
    (view: LiveViewHook) => {
      view.prepare("farm", [[0, 1]]);
      view.play("farm");
    },
    (view: LiveViewHook) => {
      view.prepare("far", [[0, 1]]);
      view.play("far");
    },
  ]) {
    await opened(page);
    // A chunk isn't there yet: its lines go on from block to block.
    await agent(page, play);
    await stands(page, "current");
    const taken: Buffer[] = [];
    for (const step of steps) {
      await agent(page, step);
      await still(page);
      taken.push(await eyesOf(page).locator("canvas").screenshot());
    }
    pictures.push(taken);
  }
  const [near = [], far = []] = pictures;
  const others = await Promise.all(
    near.map((picture, n) => different(page, picture, far[n] ?? Buffer.of())),
  );
  // A line's edge may fall on the next pixel.
  expect(Math.max(...others), `${others}`).toBeLessThan(50);
});

test("what isn't known keeps its lines in place when the bot walks into the next section", async ({
  page,
}) => {
  await opened(page);
  await agent(page, (view) => {
    view.prepare("farm", [[0, 1]]);
    view.play("farm");
  });
  await stands(page, "current");
  const taken: Buffer[] = [];
  // A step over the corner that the card counts from, so small that it moves next to nothing: ten
  // times as long, it changes 900 pixels anywhere.
  for (const step of [
    (view: LiveViewHook) => view.move({ x: 15.9999, z: 5.5, yaw: 30 }, true),
    (view: LiveViewHook) => view.move({ x: 16.0001, z: 5.5, yaw: 30 }, true),
  ]) {
    await agent(page, step);
    await still(page);
    taken.push(await eyesOf(page).locator("canvas").screenshot());
  }
  const [before = Buffer.of(), behind = Buffer.of()] = taken;
  expect(await different(page, before, behind)).toBeLessThan(200);
});

/** Before the page runs: a graphics card that takes only four pictures at once. */
function smallCard(): void {
  const { getParameter, texStorage3D } = WebGL2RenderingContext.prototype;
  Object.assign(WebGL2RenderingContext.prototype, {
    getParameter(this: WebGL2RenderingContext, name: number): unknown {
      return name === this.MAX_ARRAY_TEXTURE_LAYERS ? 4 : Reflect.apply(getParameter, this, [name]);
    },
    texStorage3D(this: WebGL2RenderingContext, ...all: Parameters<typeof texStorage3D>): void {
      const layers = all[5];
      // What's too much is refused whole, by the real card's own error.
      all[5] = layers > 4 ? 2 ** 24 : layers;
      Reflect.apply(texStorage3D, this, all);
    },
  });
}

test("a graphics card that takes fewer pictures than the pack has draws the others flat", async ({
  page,
}) => {
  await page.addInitScript(smallCard);
  await opened(page, "farm");
  await expect.poll(() => agent(page, (view) => view.states.at(-1)?.textures)).toBe("shown");
  await still(page);
  const eyes = page.getByRole("application", { name: "What AfkBot1 sees" });
  // To the hut's wall, of stone.
  await agent(page, (view) => view.move({ yaw: 180 }, true));
  await still(page);
  const all = await colours(page, eyes, GRID);
  expect(all.filter((one) => one.every((part) => part < 12))).toEqual([]);
});

/** Before the page runs: counts what the page's graphics cards hold. */
function countBuffers(): void {
  const made = { lists: 0 };
  /** The buffers that weren't given back, and their sizes. */
  const held = new Map<WebGLBuffer, number>();
  /** The list of corners each living set of bindings goes by: it's kept as long as they are. */
  const listOf = new Map<WebGLVertexArrayObject | null, WebGLBuffer | null>();
  let bound: WebGLVertexArrayObject | null = null;
  let filled: WebGLBuffer | null = null;
  const real = { ...Object.getOwnPropertyDescriptors(WebGL2RenderingContext.prototype) };
  const over = (name: string, hear: (given: unknown[], answer: unknown) => void) => {
    const was = real[name as "bindBuffer"].value as (...all: unknown[]) => unknown;
    Object.defineProperty(WebGL2RenderingContext.prototype, name, {
      value(this: WebGL2RenderingContext, ...all: unknown[]) {
        const answer = Reflect.apply(was, this, all);
        hear(all, answer);
        return answer;
      },
    });
  };
  const LIST = 0x8893;
  over("bindVertexArray", ([one]) => {
    bound = one as WebGLVertexArrayObject | null;
  });
  over("deleteVertexArray", ([one]) => listOf.delete(one as WebGLVertexArrayObject));
  over("bindBuffer", ([kind, one]) => {
    filled = one as WebGLBuffer | null;
    if (kind === LIST) {
      listOf.set(bound, filled);
    }
  });
  over("bufferData", ([kind, data]) => {
    made.lists += kind === LIST ? 1 : 0;
    if (filled !== null) {
      held.set(filled, (data as ArrayBufferView).byteLength);
    }
  });
  const gone = new Map<WebGLBuffer, number>();
  over("deleteBuffer", ([one]) => {
    const size = held.get(one as WebGLBuffer);
    if (size !== undefined) {
      held.delete(one as WebGLBuffer);
      gone.set(one as WebGLBuffer, size);
    }
  });
  const sum = (sizes: Iterable<number>) => [...sizes].reduce((all, size) => all + size, 0);
  Object.defineProperty(window, "buffers", {
    value: () => ({
      lists: made.lists,
      held: held.size,
      bytes: sum(held.values()),
      // Given back, and still kept by bindings that go by them.
      dead: sum([...new Set(listOf.values())].map((one) => (one && gone.get(one)) ?? 0)),
    }),
  });
}

test("a section that's made anew hundreds of times leaves nothing on the graphics card", async ({
  page,
}) => {
  test.setTimeout(90_000);
  await page.addInitScript(countBuffers);
  const buffers = () =>
    page.evaluate(() =>
      (
        Reflect.get(window, "buffers") as () => Record<"lists" | "held" | "bytes" | "dead", number>
      )(),
    );
  await opened(page, "farm");
  await agent(page, (view) => view.rebuild(10));
  await still(page);
  const before = await buffers();
  await agent(page, (view) => view.rebuild(300));
  await still(page);
  expect(await buffers()).toEqual(before);
  await page.getByRole("button", { name: "Close the view" }).click();
  await expect.poll(buffers).toMatchObject({ held: 0, bytes: 0, dead: 0 });
});

test("nothing is drawn while nothing moves, and a step is glided", async ({ page }) => {
  await opened(page, "farm");
  const before = await still(page);
  await page.waitForTimeout(1_500);
  expect(await drawn(page)).toBe(before);
  await agent(page, (view) => view.move({ x: 1.5 }, true));
  const jumped = await still(page);
  // The state's line of a picture and the canvas's own frame: no more than that for a jump.
  expect(jumped - before).toBeLessThanOrEqual(2);
  await agent(page, (view) => view.move({ x: 0.5 }));
  expect((await still(page)) - jumped).toBeGreaterThan(2);
});

test("a step isn't glided for someone who asked for less motion", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await opened(page, "farm");
  const before = await still(page);
  await agent(page, (view) => view.move({ x: 1.5 }));
  expect((await still(page)) - before).toBeLessThanOrEqual(2);
});

test("a chunk that isn't there is drawn as not known, never as air", async ({ page }) => {
  await opened(page);
  const [sky, unknown, line] = [
    await token(page, "--view-sky"),
    await token(page, "--view-unknown"),
    await token(page, "--view-unknown-line"),
  ];
  // Out of the hut's door, a little over the horizon.
  const overThePen = [[0.5, 0.36]] as const;
  await agent(page, (view) => view.play("farm"));
  await stands(page, "current");
  await still(page);
  const [there = [0, 0, 0]] = await colours(page, eyesOf(page), overThePen);
  expect(near(there, sky), `${there}`).toBe(true);
  await agent(page, (view) => {
    view.prepare("farm", [
      [-1, 1],
      [0, 1],
      [1, 1],
    ]);
    view.play("farm");
  });
  await stands(page, "current");
  await still(page);
  const [missing = [0, 0, 0]] = await colours(page, eyesOf(page), overThePen);
  const between = missing.every((part, n) => {
    const ends = [unknown[n] ?? 0, line[n] ?? 0];
    return part >= Math.min(...ends) - 3 && part <= Math.max(...ends) + 3;
  });
  expect(between, `${missing}`).toBe(true);
});

test("what nobody can see is drawn as that, and the eyes see nothing from within a block", async ({
  page,
}) => {
  await opened(page, "farm");
  const unseen = await token(page, "--view-unseen");
  const eyes = page.getByRole("application", { name: "What AfkBot1 sees" });
  await eyes.focus();
  for (let n = 0; n < 9; n += 1) {
    await page.keyboard.press("ArrowDown");
  }
  // Under the bot's feet a block goes, and its agent hasn't said yet what's below it.
  await agent(page, (view) => view.dig(0, 63, 1));
  await expect
    .poll(async () => {
      const [below = [0, 0, 0] as const] = await colours(page, eyes, [[0.5, 0.5]]);
      return near(below, unseen);
    })
    .toBe(true);

  await agent(page, (view) => view.move({ y: 50 }, true));
  await expect(page.getByText("AfkBot1's head is in a block, so it sees nothing.")).toBeVisible();
  await still(page);
  const all = await colours(page, eyes, GRID);
  expect(all.filter((one) => !near(one, unseen))).toEqual([]);
});

/** Where the bot looks from, in a world that's told as an agent does and then whole. */
const FARM = ["farm", "whole"] as const;
const HILLS = ["hills", "terrain"] as const;
const LOOKS = [
  ["from under a roof", FARM, {}],
  ["from a field", FARM, { x: 8.5, z: 10.5, yaw: 60 }],
  ["from a shaft's ground", FARM, { x: 12.5, y: 41, z: 2.5, pitch: -80 }],
  ["from a hill", HILLS, {}],
  ["from a closed cave", HILLS, { x: -3.5, y: 76, z: 3.5, yaw: 300, pitch: 0 }],
  ["from a cave far below", HILLS, { x: 5.5, y: -29, z: 21.5, yaw: 200, pitch: 0 }],
] as const;

for (const [from, worlds, bot] of LOOKS) {
  test(`what an agent hides is missed in neither picture, ${from}`, async ({ page }) => {
    const taken: { size: number; eyes: Buffer; map: Buffer }[] = [];
    for (const world of worlds) {
      await opened(page);
      const size = await (await agentOf(page)).evaluate(
        (view, [name, at]) => {
          const bytes = view.prepare(name, [], at);
          view.play(name);
          return bytes;
        },
        [world, bot] as const,
      );
      await stands(page, "current");
      await still(page);
      const eyes = await eyesOf(page).locator("canvas").screenshot();
      await page.getByRole("button", { name: "Map: make it large" }).click();
      await still(page);
      taken.push({ size, eyes, map: await mapOf(page).locator("canvas").screenshot() });
      await page.keyboard.press("m");
    }
    const [as, all] = taken;
    if (worlds === HILLS) {
      // Most of its ores and caves aren't told. The farm's rock is one name, as small as a mark.
      expect(as?.size).toBeLessThan((all?.size ?? 0) * 0.9);
    }
    const none = Buffer.of();
    // On the seam of two large faces a pixel may show what's far behind them: the sky, or in the
    // whole world another cave's wall.
    expect(await different(page, as?.eyes ?? none, all?.eyes ?? none)).toBeLessThan(50);
    expect(await different(page, as?.map ?? none, all?.map ?? none)).toBe(0);
  });
}

test("an old picture stays, and says that it's old", async ({ page }) => {
  await opened(page, "farm");
  const before = await colours(page, eyesOf(page), GRID);
  await page.getByRole("button", { name: "Lose a message" }).click();
  await expect(page.getByRole("status")).toContainText("This picture is old");
  await still(page);
  expect(await colours(page, eyesOf(page), GRID)).toEqual(before);
  // The next one is told, all but its end.
  await agent(page, (view) => view.play("hills", 1));
  await stands(page, "renewing");
  await still(page);
  expect(await colours(page, eyesOf(page), GRID)).toEqual(before);
});

test("another release's message is a state of its own", async ({ page }) => {
  await opened(page);
  await agent(page, (view) => view.otherVersion());
  await expect(page.getByRole("status")).toContainText("different versions");
  await stands(page, "other_version");
});

test("a lost graphics card leaves the map, and the eyes come back with it", async ({ page }) => {
  await opened(page, "farm");
  const before = await colours(page, eyesOf(page), GRID);
  const lose = await eyesOf(page)
    .locator("canvas")
    .evaluateHandle((canvas) => {
      const context = canvas instanceof HTMLCanvasElement ? canvas.getContext("webgl2") : null;
      return context?.getExtension("WEBGL_lose_context") ?? null;
    });
  await lose.evaluate((extension) => extension?.loseContext());
  await expect(page.getByRole("status")).toContainText("The graphics card stopped drawing.");
  // What comes meanwhile is there when the card is.
  await agent(page, (view) => view.move({ x: 1.5 }, true));
  await agent(page, (view) => view.move({ x: 0.5 }, true));
  await lose.evaluate((extension) => extension?.restoreContext());
  await expect(page.getByRole("status")).not.toContainText("graphics card");
  await still(page);
  expect(await colours(page, eyesOf(page), GRID)).toEqual(before);
});

test("a PC that can't draw the eyes has the map, and says so", async ({ page }) => {
  await page.addInitScript(() => {
    const real = HTMLCanvasElement.prototype.getContext;
    Object.defineProperty(HTMLCanvasElement.prototype, "getContext", {
      value(this: HTMLCanvasElement, kind: string, ...more: unknown[]) {
        return kind === "2d" ? Reflect.apply(real, this, [kind, ...more]) : null;
      },
    });
  });
  await page.goto("/?page=live-view&world=farm");
  await expect(page.getByText(/^This PC can't draw what AfkBot1 sees/)).toBeVisible();
  await stands(page, "current");
  const map = page.getByRole("application", { name: "Map, north up" });
  await expect(map).toBeVisible();
  // Grass in the north, and no swap.
  await expect
    .poll(async () => {
      const [[red, green, blue] = [0, 0, 0]] = await colours(page, map, [[0.5, 0.2]]);
      return green > red && green > blue;
    })
    .toBe(true);
  await expect(page.getByRole("button", { name: /large$/ })).toHaveCount(0);
  const room = await area(page.getByRole("region", { name: "Live view" }));
  expect(await area(map)).toBeGreaterThan(0.6 * room);
});

test("ten times opened and closed, it leaves no thread and no graphics context", async ({
  page,
}) => {
  const warnings: string[] = [];
  page.on("console", (message) => {
    if (message.type() === "warning") {
      warnings.push(message.text());
    }
  });
  await opened(page, "farm");
  for (let n = 0; n < 10; n += 1) {
    await page.getByRole("button", { name: "Close the view" }).click();
    await expect.poll(() => page.workers().length).toBe(0);
    await page.getByRole("button", { name: "Open the view" }).click();
    await expect.poll(() => drawn(page)).toBeGreaterThan(0);
  }
  // Its new thread may take longer to begin than a picture without anything in it stands still.
  await stands(page, "current");
  await still(page);
  // The browser takes the oldest context away, with a warning, when a page holds too many.
  expect(warnings.filter((text) => /context/i.test(text))).toEqual([]);
  const info = await agent(page, (view) => view.info()?.eyes);
  expect(info?.sections).toBeGreaterThan(20);
});

test("its words and its focus hold in both themes, with either picture large", async ({ page }) => {
  await opened(page, "farm");
  await page.getByRole("button", { name: "Lose a message" }).click();
  await page.getByRole("application", { name: "What AfkBot1 sees" }).focus();
  await page.keyboard.press("ArrowLeft");
  for (const big of ["eyes", "map"] as const) {
    for (const scheme of ["dark", "light"] as const) {
      await inScheme(page, scheme);
      await measured(page, `the live view with the ${big} large`, scheme);
    }
    if (big === "eyes") {
      await page.getByRole("button", { name: "Map: make it large" }).click();
    }
  }
});
