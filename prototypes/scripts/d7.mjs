// What D7's scripts share: what the picture really shows, how much was drawn and whether all of it was given
// back, a look at a picture's own pixels, and the presses in the app, in the bar and in the pretended game.
import { app, named } from "./edge.mjs";

export const NAMES = {
  a: "A · Through its eyes",
  b: "B · From outside",
  c: "C · A map and a window",
};
export const WAYS = { page: "On the page", screen: "A screen of its own" };
export const NEAR = "Fieldmouse";
/** What draws the main picture in each option. */
export const PICTURE = { a: "view-picture", b: "view-picture", c: "view-map" };

/** A click on the part called `name`, the one with `words` in it. */
export async function press(page, name, words = "") {
  try {
    await named(page, name).filter({ hasText: words }).first().click({ timeout: 6_000 });
  } catch (error) {
    // The last thing the browser waited for: that it stands still, that nothing lies over it, or an answer.
    const waited = error.message
      .split("\n")
      .map((line) => line.replace(/^[\s-]+/, "").trim())
      .filter((line) => line !== "" && !/^(waiting|\d+ ×|Call log)/.test(line))
      .at(-1);
    throw /Timeout/.test(error.message)
      ? new Error(
          `“${name}” ${(await count(page, name)) === 0 ? "isn't there" : `can't be pressed: ${waited}`}`,
        )
      : error;
  }
  await page.waitForTimeout(350);
}

async function inThe(page, slot, name) {
  await page
    .locator(`[data-slot="${slot}"]`)
    .getByRole("button", { name, exact: true })
    .evaluate(
      (one) => {
        if (one.disabled) {
          throw new Error(`"${one.textContent}" is off: ${one.title}`);
        }
        one.click();
      },
      undefined,
      { timeout: 5_000 },
    )
    .catch((error) => {
      throw /Timeout/.test(error.message)
        ? new Error(`there's no "${name}" in the ${slot}`)
        : error;
    });
  await page.waitForTimeout(250);
}
/** Something out of the bar, without the pointer: it stays where it is, and the focus too. */
export async function make(page, what) {
  await inThe(page, "make-it-happen", "Make it happen");
  try {
    await inThe(page, "make-it-happen", what);
  } catch (error) {
    // The list would stay open, and the next press on its button would close it.
    await inThe(page, "make-it-happen", "Make it happen");
    throw error;
  }
}
/** What the person does in their own Minecraft. */
export const game = (page, what) => inThe(page, "pretended-game", what);
export const bar = (page, name) => inThe(page, "prototype-bar", name);

/** The words of the first part called `name` in one line; null while there's none. */
export async function wordsOf(page, name) {
  const one = named(page, name).first();
  return (await one.count()) === 0
    ? null
    : (await one.evaluate((part) => part.innerText)).replace(/\s+/g, " ").trim();
}

/** Until `read` gives something, for `seconds`. */
export async function until(page, read, words, seconds = 8) {
  for (let i = 0; i < seconds * 10; i += 1) {
    const found = await read();
    if (found) {
      return found;
    }
    await page.waitForTimeout(100);
  }
  throw new Error(`${seconds} s went by and not: ${words}`);
}

/**
 * Counts what the page draws, from before its first script on: every canvas that got a pen, how often a 3D one
 * was drawn on, and how many of those were given back to the PC.
 */
export const watchDrawing = (page) =>
  page.addInitScript(() => {
    const drawn = { pens: [], calls: 0 };
    window.drawn = drawn;
    const getContext = HTMLCanvasElement.prototype.getContext;
    HTMLCanvasElement.prototype.getContext = function (kind, ...more) {
      const pen = getContext.call(this, kind, ...more);
      if (pen !== null && !drawn.pens.some((one) => one.pen === pen)) {
        drawn.pens.push({ pen, canvas: this, isDeep: kind.startsWith("webgl") });
      }
      return pen;
    };
    for (const call of ["drawElements", "drawArrays"]) {
      const does = WebGL2RenderingContext.prototype[call];
      WebGL2RenderingContext.prototype[call] = function (...all) {
        drawn.calls += 1;
        return does.apply(this, all);
      };
    }
  });
/** What was drawn until now: 3D pens and how many of them are still the page's, their calls, and the pictures. */
export const drawnOf = (page) =>
  page.evaluate(() => {
    const deep = window.drawn.pens.filter(({ isDeep }) => isDeep);
    const views = window.drawn.pens.filter(({ canvas }) =>
      canvas.dataset.name?.startsWith("view-"),
    );
    return {
      calls: window.drawn.calls,
      deep: deep.length,
      kept: deep.filter(({ pen }) => !pen.isContextLost()).length,
      pictures: views.length,
      frames: views.reduce((sum, { canvas }) => sum + Number(canvas.dataset.frames ?? 0), 0),
      there: document.querySelectorAll('canvas[data-name^="view-"]').length,
    };
  });

/** The names in the pictures now: in the map, and in the picture in 3D. */
export const seenIn = (page) =>
  app(page).evaluate((frame) =>
    Object.fromEntries(
      [...frame.querySelectorAll("[data-sees]")].map((one) => [
        one.dataset.name.replace("drawn-", ""),
        one.dataset.sees.split(", ").filter((name) => name !== ""),
      ]),
    ),
  );
export async function isNear(page, name = NEAR) {
  return Object.values(await seenIn(page)).some((names) => names.includes(name));
}

/** Until the option's picture has been drawn twice. */
export const untilDrawn = (page, option) =>
  until(
    page,
    async () => {
      const one = named(page, PICTURE[option]).first();
      return (await one.count()) > 0 && Number(await one.getAttribute("data-frames")) >= 2;
    },
    `${PICTURE[option]} is drawn`,
    12,
  );

/**
 * The colours of the picture called `name` alone, without what lies over it: how many there are (each of its
 * three parts in 16 steps), and how much of the picture the commonest one takes. `pen` is an empty page.
 */
export async function coloursOf(page, pen, name) {
  const canvas = named(page, name).first();
  await page.evaluate((what) => {
    const alone = new CSSStyleSheet();
    alone.replaceSync(
      `[data-slot="app-window"] *, [data-slot="app-window"] { visibility: hidden !important }
       canvas[data-name="${what}"] { visibility: visible !important }`,
    );
    window.alone = alone;
    document.adoptedStyleSheets = [...document.adoptedStyleSheets, alone];
  }, name);
  const picture = await canvas.screenshot({ timeout: 10_000 });
  await page.evaluate(() => {
    document.adoptedStyleSheets = document.adoptedStyleSheets.filter((one) => one !== window.alone);
  });
  return pen.evaluate(async (data) => {
    const image = new Image();
    image.src = `data:image/png;base64,${data}`;
    await image.decode();
    const paper = Object.assign(document.createElement("canvas"), {
      width: image.width,
      height: image.height,
    });
    const on = paper.getContext("2d");
    on.drawImage(image, 0, 0);
    const { data: dots } = on.getImageData(0, 0, image.width, image.height);
    const counts = new Map();
    for (let i = 0; i < dots.length; i += 4) {
      const key = ((dots[i] >> 4) << 8) | ((dots[i + 1] >> 4) << 4) | (dots[i + 2] >> 4);
      counts.set(key, (counts.get(key) ?? 0) + 1);
    }
    return {
      wide: image.width,
      high: image.height,
      colours: counts.size,
      most: Math.max(...counts.values()) / (image.width * image.height),
    };
  }, picture.toString("base64"));
}

export function expect(isSo, words) {
  if (!isSo) {
    throw new Error(words);
  }
}
export const count = (page, name) => named(page, name).count();
export const isThere = async (page, name) => (await count(page, name)) > 0;

/** BerryBot's row in the column. */
export const rowOf = (page) =>
  named(page, "bot-row").and(page.locator('[aria-label^="BerryBot"]')).first();

/** The person's game has joined. */
export async function joined(page, seconds = 25) {
  await press(page, "play-as");
  await until(page, () => isThere(page, "on-its-way"), "their Minecraft is on its way");
  await game(page, "Your Minecraft joins");
  await until(page, () => isThere(page, "give-back"), "they're in", seconds);
  // Right after it has become “Give it back”, a press on the button does nothing.
  await page.waitForTimeout(750);
}
/** What came of it, once it's said. */
export const overOf = (page, seconds = 8) =>
  until(
    page,
    async () => {
      const over = named(page, "game-over").first();
      return (await over.count()) === 0
        ? null
        : {
            after: await over.getAttribute("data-after"),
            kind: await over.getAttribute("data-how"),
            how: (await wordsOf(page, "how-it-ended")) ?? "",
            where: (await wordsOf(page, "where-it-is")) ?? "",
            all: (await wordsOf(page, "game-over")) ?? "",
            again: await isThere(page, "play-again"),
            here: await isThere(page, "use-here"),
          };
    },
    "it says what came of it",
    seconds,
  );
