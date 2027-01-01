import { describe, expect, it } from "vitest";

import { Telling } from "../testing/writer";
import { MARKS, WHOLE_WITHIN } from "./caps";
import type { Message } from "./message";
import { Pictures } from "./pictures";

const area = { center: { x: 0, z: 0 }, radius: 1, lowest: 0, sections: 4 } as const;
const OVERWORLD = { name: "minecraft:overworld", lowest: 0, sections: 4 };
const NETHER = { name: "minecraft:the_nether", lowest: 0, sections: 4 };
const BEGIN: Message = { kind: "begin", dimension: OVERWORLD, area };
const ENTER: Message = { kind: "enter", dimension: NETHER, area };
const NAMES: Message = { kind: "names", names: [{ text: "minecraft:stone", outline: [] }] };
const CHUNK: Message = {
  kind: "chunk",
  at: { x: 0, z: 0 },
  sections: [[0, { kind: "one", code: MARKS }]],
};
const moves = (whole: boolean, x = 0): Message => ({
  kind: "moves",
  bot: { id: 1, x, y: 0, z: 0, yaw: 0, pitch: 0 },
  jumped: true,
  whole,
  leftOut: 0,
  gone: [],
  seen: [],
  moved: [],
});

function tell(pictures: Pictures, telling: Telling, now: number, ...messages: Message[]): void {
  for (const message of messages) {
    pictures.take(telling.tell(message), now);
  }
}

/** Pictures that show a whole one, and what tells it. */
function current(): { pictures: Pictures; telling: Telling } {
  const pictures = new Pictures();
  const telling = new Telling(1);
  tell(pictures, telling, 0, BEGIN, NAMES, CHUNK, moves(true));
  expect(pictures.standing).toEqual({ kind: "current" });
  return { pictures, telling };
}

describe("Pictures", () => {
  it("shows the first picture as it comes", () => {
    const pictures = new Pictures();
    const telling = new Telling();
    expect(pictures.standing).toEqual({ kind: "waiting" });
    tell(pictures, telling, 0, BEGIN, NAMES, CHUNK);
    expect(pictures.standing).toEqual({ kind: "building" });
    expect(pictures.shown.hasChunks).toBe(true);
    expect([pictures.turn, pictures.turnedAtOnce]).toEqual([1, true]);
    tell(pictures, telling, 0, moves(true));
    expect(pictures.standing).toEqual({ kind: "current" });
  });

  it("keeps the old picture until the new one is whole", () => {
    const { pictures } = current();
    const old = pictures.shown;
    const next = new Telling(2);
    tell(pictures, next, 10, BEGIN, NAMES, moves(false, 5));
    expect(pictures.standing).toEqual({ kind: "renewing" });
    expect(pictures.shown).toBe(old);
    expect(pictures.shown.bot?.x).toBe(0);
    tell(pictures, next, 20, CHUNK, moves(true, 6));
    expect(pictures.standing).toEqual({ kind: "current" });
    expect(pictures.shown.bot?.x).toBe(6);
    expect([pictures.turn, pictures.turnedAtOnce]).toEqual([2, false]);
  });

  it("keeps the old picture behind a loss, and says that it's behind", () => {
    const { pictures, telling } = current();
    telling.tell(NAMES);
    tell(pictures, telling, 1, moves(true, 9));
    expect(pictures.standing).toEqual({ kind: "behind" });
    expect(pictures.shown.hasChunks).toBe(true);
    expect(pictures.shown.bot?.x).toBe(0);
    expect(pictures.turn).toBe(1);
  });

  it("keeps the old picture behind a loss in the next one too, until another begins", () => {
    const { pictures } = current();
    const next = new Telling(2);
    tell(pictures, next, 1, BEGIN);
    next.tell(NAMES);
    tell(pictures, next, 2, CHUNK);
    expect(pictures.standing).toEqual({ kind: "behind" });
    tell(pictures, next, 3, CHUNK, moves(true));
    expect(pictures.standing).toEqual({ kind: "behind" });
    expect(pictures.turn).toBe(1);
    tell(pictures, new Telling(3), 4, BEGIN, NAMES, CHUNK, moves(true));
    expect(pictures.standing).toEqual({ kind: "current" });
  });

  it("is behind after a message it can't read, or one that doesn't fit", () => {
    const unreadable = current().pictures;
    unreadable.take(Uint8Array.of(1, 2), 1);
    expect(unreadable.standing).toEqual({ kind: "behind" });
    const { pictures, telling } = current();
    tell(pictures, telling, 1, { kind: "chunk", at: { x: 9, z: 9 }, sections: [] });
    expect(pictures.standing).toEqual({ kind: "behind" });
  });

  it("drops the old world at once when the bot enters another", () => {
    const { pictures, telling } = current();
    tell(pictures, telling, 1, ENTER);
    expect(pictures.shown.hasChunks).toBe(false);
    expect([pictures.turn, pictures.turnedAtOnce]).toEqual([2, true]);
    expect(pictures.standing).toEqual({ kind: "building" });

    const other = current().pictures;
    tell(other, new Telling(2), 1, BEGIN, NAMES, ENTER);
    expect(other.shown.dimension).toEqual(NETHER);
    expect([other.turn, other.turnedAtOnce]).toEqual([2, true]);
  });

  it("shows a picture that isn't whole after half a minute, which may never be", () => {
    const { pictures } = current();
    const next = new Telling(2);
    tell(pictures, next, 1000, BEGIN, NAMES, CHUNK);
    tell(pictures, next, 999 + WHOLE_WITHIN, moves(false, 7));
    expect(pictures.standing).toEqual({ kind: "renewing" });
    tell(pictures, next, 1000 + WHOLE_WITHIN, moves(false, 8));
    expect(pictures.standing).toEqual({ kind: "building" });
    expect(pictures.shown.bot?.x).toBe(8);
  });

  it("shows the newest it has when pictures follow each other and none gets whole", () => {
    const { pictures } = current();
    tell(pictures, new Telling(2), 0, BEGIN, NAMES, CHUNK, moves(false, 7));
    tell(pictures, new Telling(3), WHOLE_WITHIN, BEGIN);
    expect(pictures.shown.bot?.x).toBe(7);
    expect(pictures.standing).toEqual({ kind: "renewing" });
  });

  it("says when the agent tells another release's form, until a picture of this one begins", () => {
    const { pictures } = current();
    const other = new Telling(2).tell(BEGIN);
    other[9] = 7;
    pictures.take(other, 1);
    expect(pictures.standing).toEqual({ kind: "other_version", version: 7 });
    expect(pictures.shown.hasChunks).toBe(true);
    tell(pictures, new Telling(3), 2, BEGIN);
    expect(pictures.standing).toEqual({ kind: "renewing" });
  });
});
