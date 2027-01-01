// Where a bot stands is shown to nobody below Manage, and to Manage only after a press (D4,
// criterion 10). The view can do neither, so no text of it says that: not one that's seen, not one
// that's only heard, and nothing its holder is told. How far someone is from the bot may be said.
import { act, fireEvent, render, screen } from "@testing-library/react";
import { Suspense } from "react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import { MARKS } from "./form/caps";
import type { Message } from "./form/message";
import { LiveView, MapSigns } from "./index";
import type { Clock } from "./rest";
import { ANSWER_WITHIN, UNTOUCHED } from "./rest";
import type { LiveViewState } from "./state";
import { type Stroke, stubCanvas } from "./testing/canvas";
import { farm } from "./testing/farm";
import { type MadeUpWorld, movesOf, shifted, tellWorld } from "./testing/world";
import { Telling } from "./testing/writer";

// The bot is in chunk 3013, -4402 and section 44, there at 13, 5, 11: none of these numbers is a
// distance in the farm. The world's name is a server's own, and might say whose it is.
const WORLD = "example:deep_vault";
const AWAY: MadeUpWorld = {
  ...shifted(farm(MARKS), [48_221, 645, -70_422]),
  dimension: WORLD,
};
const SPOT = { world: WORLD, x: 48_221, z: -70_421 };

/** The graphics card, which the test plays: jsdom has none. */
const card = vi.hoisted(() => ({ lose: (_: boolean) => {} }));
vi.mock("./eyes/context", () => ({
  openGraphics: () => ({ pictures: 512 }),
  closeGraphics: () => {},
}));
vi.mock("./eyes/eyes", () => ({
  Eyes: class {
    constructor(_: unknown, told: (lost: boolean) => void) {
      card.lose = told;
    }
    take() {}
    paint() {}
    draw() {}
    info() {}
    close() {}
  },
}));

/** Attributes that no one reads or hears: how it looks, and what belongs to what. */
const UNREAD = /^(?:class|style|id|width|height|tabindex|aria-describedby)$/;

/** Every text there ever is in the page from now on, in an element or in an attribute. */
function listened(): { readonly texts: ReadonlySet<string>; end(): void } {
  const texts = new Set<string>();
  const read = () => {
    const all = document.createTreeWalker(document.body, NodeFilter.SHOW_ALL);
    for (let node: Node | null = all.currentNode; node !== null; node = all.nextNode()) {
      if (node instanceof Element) {
        // A sentence may be of many texts, and is heard as one.
        texts.add(node.textContent);
        for (const { name, value } of node.attributes) {
          // A sign's own are its lines.
          if (node instanceof SVGElement ? name === "aria-label" : !UNREAD.test(name)) {
            texts.add(value);
          }
        }
      }
    }
  };
  const observer = new MutationObserver(read);
  observer.observe(document.body, {
    attributes: true,
    characterData: true,
    childList: true,
    subtree: true,
  });
  return { texts, end: () => observer.disconnect() };
}

/** Every number in the texts, but those of the made-up bots' names. */
const numbersIn = (texts: Iterable<string>) =>
  [
    ...new Set(
      [...texts].flatMap((text) => text.replace(/AfkBot\d/g, "").match(/\d+/g) ?? []).map(Number),
    ),
  ].sort((one, other) => one - other);

let strokes: Stroke[] = [];
beforeEach(() => {
  strokes = stubCanvas();
  // Without a size nothing is drawn, and nothing in jsdom has one.
  vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(600);
  vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(400);
});
afterEach(() => {
  vi.restoreAllMocks();
});

const SOON = { timeout: 8_000 };

it("says nowhere where the bot is, whatever state it's in", { timeout: 60_000 }, async () => {
  let now = 0;
  const waits = new Set<() => void>();
  const clock: Clock = {
    now: () => now,
    after: (_, run) => {
      waits.add(run);
      return () => waits.delete(run);
    },
  };
  const pass = (ms: number) =>
    act(() => {
      now += ms;
      for (const run of [...waits]) {
        waits.delete(run);
        run();
      }
    });
  const states: LiveViewState[] = [];
  let take: (bytes: Uint8Array) => void = () => {};
  const messages = (next: (bytes: Uint8Array) => void) => {
    take = next;
    return () => {};
  };
  let telling = new Telling();
  let pictures = 1;
  /** Tells a picture of the farm far away, which is whole or still coming in. */
  const play = (world: Partial<MadeUpWorld> = {}, whole = true) =>
    act(() => {
      telling = new Telling(pictures);
      pictures += 1;
      const tell = (message: Message) =>
        telling.tell(message.kind === "moves" ? { ...message, whole } : message);
      const told = { ...AWAY, ...world };
      for (const bytes of tellWorld(told, { tell } as unknown as Telling, MARKS)) {
        take(bytes);
      }
    });
  const moves = (more: Parameters<typeof movesOf>[1], world: Partial<MadeUpWorld> = {}) =>
    act(() => take(telling.tell(movesOf({ ...AWAY, ...world }, more))));
  const { texts, end } = listened();
  const view = (slow: boolean) => (
    <Suspense fallback="">
      <LiveView
        bot="AfkBot1"
        spot={SPOT}
        clock={clock}
        slow={slow}
        messages={messages}
        packFor={async () => null}
        onState={(state) => states.push(state)}
      />
      <MapSigns bot="AfkBot1" />
    </Suspense>
  );
  const { unmount } = render(view(false));
  const seen = (text: RegExp) => screen.findByText(text, {}, SOON);

  await seen(/^Waiting for the first picture/);
  await screen.findByRole("application", { name: "What AfkBot1 sees" }, SOON);
  play({}, false);
  await seen(/still coming in/);
  await seen(/AfkBot1 .*looks south/);
  play();
  await vi.waitFor(() => expect(states.at(-1)?.picture.kind).toBe("current"), SOON);
  await seen(/Bessie/);
  fireEvent.keyDown(screen.getByRole("application"), { key: "ArrowLeft" });
  await seen(/^Look where AfkBot1 looks/);

  fireEvent.click(screen.getByRole("button", { name: "Map: make it large" }));
  fireEvent.click(screen.getByRole("button", { name: "Closer" }));
  await seen(/^Back to AfkBot1/);
  await screen.findByRole("button", { name: /^Eyes: make what/ });
  // The names stand beside the signs on the large map.
  const painted = () =>
    strokes.filter(({ call }) => call === "fillText").map(({ args }) => args[0]);
  await vi.waitFor(() => expect(painted()).toContain("AfkBot2"), SOON);
  expect(painted()).toContain("N");

  moves({ leftOut: 9 }, { bot: { ...AWAY.bot, y: AWAY.bot.y - 14 } });
  await seen(/head is in a block/);
  // The words under the pictures come once a second.
  await seen(/20 blocks/);
  await seen(/^Not shown: 9 farther/);
  act(() => card.lose(true));
  await seen(/^The graphics card stopped/);
  act(() => card.lose(false));
  telling.tell({ kind: "skipped" });
  moves({});
  await seen(/the next one hasn't come yet/);
  play({}, false);
  await seen(/the next one is on its way/);
  play({ entities: [] });
  await seen(/^AfkBot1 sees nobody within 32 blocks/);

  pass(UNTOUCHED);
  await seen(/^Are you still watching/);
  pass(ANSWER_WITHIN);
  await seen(/^The view ended/);
  unmount();

  render(view(true));
  await seen(/^This PC draws slowly/);
  const [begin] = tellWorld(AWAY, new Telling(), MARKS);
  // Behind the kind and the two numbers: the form's version.
  begin?.fill(99, 9, 10);
  act(() => take(begin ?? new Uint8Array()));
  await seen(/different versions/);
  end();

  const paintedTexts = painted().map(String);
  // How far four of them are, and from 14 blocks below; 9 things left out; a slow PC's 16 blocks,
  // and the 32 within which there's nobody.
  const may = [7, 14, 19, 21, 16, 20, 24, 25, 9, 32].sort((one, other) => one - other);
  expect(numbersIn([...texts, ...paintedTexts])).toEqual(may);
  expect([...texts, ...paintedTexts].filter((text) => /deep.?vault/i.test(text))).toEqual([]);
  // What the holder is told: when the question ends is its own clock's, and another form's version.
  const told = JSON.stringify(states, (key, value) => (key === "endsAt" ? undefined : value));
  expect(numbersIn([told])).toEqual([0, 9, 99]);
  expect(told).not.toMatch(/deep.?vault/i);
});
