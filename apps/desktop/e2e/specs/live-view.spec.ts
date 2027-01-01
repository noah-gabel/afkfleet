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
async function agent<T>(page: Page, does: (agent: LiveViewHook) => T): Promise<T> {
  return (await (await agentOf(page)).evaluate(does)) as T;
}

const eyesOf = (page: Page) => page.locator('[data-slot="live-view-eyes"]');
const mapOf = (page: Page) => page.locator('[data-slot="live-view-map"]');

/** Opens the page, with `world` told as soon as the view listens. */
async function opened(page: Page, world?: "farm" | "hills" | "terrain"): Promise<void> {
  await page.goto(`/?page=live-view${world === undefined ? "" : `&world=${world}`}`);
  await expect(page.getByRole("region", { name: "Live view" })).toBeVisible();
  await expect(eyesOf(page).locator("canvas")).toBeVisible();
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

test("the bot's eyes are the big picture, and one press makes the map the big one", async ({
  page,
}) => {
  await opened(page, "farm");
  const area = async (of: Locator) => {
    const box = await of.boundingBox();
    return (box?.width ?? 0) * (box?.height ?? 0);
  };
  expect(await area(eyesOf(page))).toBeGreaterThan(3 * (await area(mapOf(page))));
  await page.getByRole("button", { name: "Show the map big" }).click();
  expect(await area(mapOf(page))).toBeGreaterThan(3 * (await area(eyesOf(page))));
  // The same key turns back, from wherever in the view the focus is.
  await page.keyboard.press("m");
  await expect(page.getByRole("application", { name: "The bot's eyes" })).toBeVisible();
  expect(await area(eyesOf(page))).toBeGreaterThan(3 * (await area(mapOf(page))));
});

test("the person looks around by dragging and by keys, and back, and the bot doesn't turn", async ({
  page,
}) => {
  await opened(page, "farm");
  const eyes = page.getByRole("application", { name: "The bot's eyes" });
  const back = page.getByRole("button", { name: "Look where the bot looks" });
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
  const eyes = page.getByRole("application", { name: "The bot's eyes" });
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
  await expect(
    page.getByText("The bot's head is in a block, so its eyes see nothing."),
  ).toBeVisible();
  await still(page);
  const all = await colours(page, eyes, GRID);
  expect(all.filter((one) => !near(one, unseen))).toEqual([]);
});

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
  await expect(page.getByRole("status")).toContainText("This PC can't draw the bot's eyes");
  await stands(page, "current");
  const map = page.getByRole("img", { name: "Map, north up" });
  await expect(map).toBeVisible();
  // Grass in the north, and no swap.
  await expect
    .poll(async () => {
      const [[red, green, blue] = [0, 0, 0]] = await colours(page, map, [[0.5, 0.2]]);
      return green > red && green > blue;
    })
    .toBe(true);
  await expect(page.getByRole("button", { name: /big$/ })).toHaveCount(0);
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
  await still(page);
  // The browser takes the oldest context away, with a warning, when a page holds too many.
  expect(warnings.filter((text) => /context/i.test(text))).toEqual([]);
  const info = await agent(page, (view) => view.info()?.eyes);
  expect(info?.sections).toBeGreaterThan(20);
});

test("its words and its focus hold in both themes, with either picture big", async ({ page }) => {
  await opened(page, "farm");
  await page.getByRole("button", { name: "Lose a message" }).click();
  await page.getByRole("application", { name: "The bot's eyes" }).focus();
  await page.keyboard.press("ArrowLeft");
  for (const big of ["eyes", "map"] as const) {
    for (const scheme of ["dark", "light"] as const) {
      await inScheme(page, scheme);
      await measured(page, `the live view with the ${big} big`, scheme);
    }
    if (big === "eyes") {
      await page.getByRole("button", { name: "Show the map big" }).click();
    }
  }
});
