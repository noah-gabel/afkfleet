// The rules of docs/ui-contract.md, "A bot's live facts", each with its test (Plan.md P18.7).
import { describe, expect, it } from "vitest";

import type { BotFacts } from "../generated/BotFacts";
import type { BotFactsSlot } from "../generated/BotFactsSlot";
import type { FactsPart } from "../generated/FactsPart";
import type { WatchRequest } from "../generated/WatchRequest";
import type { WatchStatus } from "../generated/WatchStatus";
import { answerOf, everySlot, item, PLACE, slotOf, watchOf } from "../test/facts";
import { botId } from "../test/live";
import {
  answered,
  asked,
  EMPTY_BOOK,
  FADE_AFTER_MS,
  type FactsBook,
  FIRST_SLOT,
  isFaded,
  isLastKnown,
  type KnownFacts,
  LAST_SLOT,
  NOTHING_KNOWN,
  narrowed,
  notServed,
  removed,
  type SlotFacts,
  told,
  unanswered,
} from "./liveFacts";

const BOT = botId(1);
const OTHER = botId(2);
const T0 = 1_800_000_000_000;
/** When a watch sent at T0 ends: an answer of these tests says 30 seconds. */
const T0_ENDS = T0 + 30_000;
/** A bot whose watch was granted at T0, nothing known of it. */
const GRANTED: KnownFacts = { ...NOTHING_KNOWN, status: "watching", leaseEnds: T0_ENDS };

const HELMET = item("minecraft:diamond_helmet");
const SWORD = item("minecraft:diamond_sword");
const PAPER = item("minecraft:paper", 12);

/** What `book` knows of `id`. */
function known(book: FactsBook, id = BOT): KnownFacts {
  return book.bots.get(id) ?? NOTHING_KNOWN;
}

/** The slot `n` of BOT in `book`; null for one the page never knew. */
function slot(book: FactsBook, n: number): SlotFacts | null {
  return known(book).slots.get(n) ?? null;
}

/** A slot holding `held` (null for an empty one), known. */
function holds(held: ReturnType<typeof item> | null): SlotFacts {
  return { last: held === null ? null : { item: held }, unknownSince: null };
}

/** A book whose watch of BOT, with `parts`, was answered with `facts` at T0. */
function watching(
  facts: BotFacts,
  parts: FactsPart[] = ["vitals", "place", "inventory"],
  status: WatchStatus = "watching",
): FactsBook {
  const watch = watchOf([BOT, parts]);
  return answered(asked(EMPTY_BOOK, watch, T0), answerOf([BOT, facts, status]), T0);
}

/** A bot whose every value is known: its helmet on, a sword in its hand, the rest empty. */
const WHOLE: BotFacts = {
  vitals: { health: 13.5, max_health: 20, food: 17 },
  place: PLACE,
  held: 0,
  slots: everySlot({ 5: HELMET, 36: SWORD }),
};

describe("a watch's answer", () => {
  it("is the state: each value it holds, whole, and whether the bot's facts come", () => {
    const book = watching(WHOLE);

    expect(known(book)).toMatchObject({
      status: "watching",
      vitals: { health: 13.5, max_health: 20, food: 17 },
      place: PLACE,
      held: 0,
    });
    expect(known(book).slots.size).toBe(LAST_SLOT - FIRST_SLOT + 1);
    expect(slot(book, 5)).toEqual(holds(HELMET));
    expect(slot(book, 9)).toEqual(holds(null));
  });

  it("keeps the uses an item has when new beside it", () => {
    const worn: BotFactsSlot = {
      slot: 36,
      item: { ...SWORD, durability: 9 },
      max_durability: 1561,
    };

    const book = watching({ held: 0, slots: [worn] });

    expect(slot(book, 36)?.last).toEqual({
      item: { ...SWORD, durability: 9 },
      maxDurability: 1561,
    });
  });

  it("takes the place of what was known: what it leaves out isn't known any more", () => {
    const watch = watchOf([BOT, ["vitals", "place", "inventory"]]);

    const book = answered(
      asked(watching(WHOLE), watch, T0 + 1),
      answerOf([BOT, { vitals: { food: 3 } }]),
      T0 + 2,
    );

    expect(known(book)).toEqual({
      status: "watching",
      vitals: { food: 3 },
      place: null,
      held: null,
      slots: new Map(),
      leaseEnds: T0_ENDS + 1,
    });
  });

  it("knows nothing of a part it names in forgotten", () => {
    const book = watching({ forgotten: ["vitals", "place", "inventory"] });

    expect(known(book)).toEqual(GRANTED);
  });

  it.each(["agent_too_old", "resting" as WatchStatus] as const)(
    "keeps the status %s, a newer server's included",
    (status) => {
      expect(known(watching({}, ["vitals"], status)).status).toBe(status);
    },
  );

  it("counts for the bots its request names, and for no other", () => {
    const watch = watchOf([BOT, ["vitals"]]);

    const book = answered(
      asked(EMPTY_BOOK, watch, T0),
      answerOf([BOT, { vitals: { food: 1 } }], [OTHER, { vitals: { food: 2 } }]),
      T0,
    );

    expect([...book.bots.keys()]).toEqual([BOT]);
  });

  it("holds no part its request doesn't name", () => {
    expect(known(watching(WHOLE, ["vitals"]))).toEqual({
      ...GRANTED,
      vitals: { health: 13.5, max_health: 20, food: 17 },
    });
  });
});

describe("a frame", () => {
  it("changes only what it names", () => {
    const before = watching(WHOLE);

    const after = told(before, BOT, { slots: [slotOf(9, PAPER)] }, T0 + 1);

    expect(slot(after, 9)).toEqual(holds(PAPER));
    expect({ ...known(after), slots: null }).toEqual({ ...known(before), slots: null });
    expect(slot(after, 5)).toEqual(holds(HELMET));
  });

  it("replaces the vitals whole: what they leave out isn't known now", () => {
    const book = told(watching(WHOLE), BOT, { vitals: { health: 2 } }, T0 + 1);

    expect(known(book).vitals).toEqual({ health: 2 });
  });

  it("replaces the place whole, and the held slot", () => {
    const nether = { ...PLACE, x: -3, dimension: "minecraft:the_nether" };

    const book = told(watching(WHOLE), BOT, { place: nether, held: 8 }, T0 + 1);

    expect(known(book)).toMatchObject({ place: nether, held: 8 });
  });

  it("empties a slot it names with neither an item nor unknown", () => {
    const book = told(watching(WHOLE), BOT, { slots: [slotOf(5)] }, T0 + 1);

    expect(slot(book, 5)).toEqual(holds(null));
  });

  it("forgets first, then takes its values", () => {
    const book = told(
      watching(WHOLE),
      BOT,
      {
        forgotten: ["vitals", "place", "inventory"],
        vitals: { food: 20 },
        held: 3,
        slots: [slotOf(9, PAPER), { slot: 5, unknown: true }],
      },
      T0 + 1,
    );

    expect(known(book)).toEqual({
      status: "watching",
      vitals: { food: 20 },
      place: null,
      held: 3,
      // What slot 5 held was forgotten: nothing is left to show in it.
      slots: new Map([[9, holds(PAPER)]]),
      leaseEnds: T0_ENDS,
    });
  });

  it("leaves the parts it doesn't forget, and a part this app doesn't know alone", () => {
    const book = told(
      watching(WHOLE),
      BOT,
      { forgotten: ["vitals", "scoreboard" as FactsPart] },
      T0 + 1,
    );

    expect(known(book).vitals).toBeNull();
    expect(known(book).place).toEqual(PLACE);
    expect(slot(book, 5)).toEqual(holds(HELMET));
  });

  it("is ignored for a bot the latest request doesn't name", () => {
    const book = watching(WHOLE);

    expect(told(book, OTHER, { vitals: { food: 1 } }, T0 + 1)).toEqual(book);
  });

  it("is ignored for a part the latest request doesn't name", () => {
    const book = watching({ vitals: { food: 5 } }, ["vitals"]);

    const after = told(
      book,
      BOT,
      { vitals: { food: 6 }, place: PLACE, held: 1, slots: [slotOf(9, PAPER)] },
      T0 + 1,
    );

    expect(known(after)).toEqual({ ...GRANTED, vitals: { food: 6 } });
  });

  it("is ignored for a slot no bot has", () => {
    const book = watching(WHOLE);

    const after = told(book, BOT, { slots: [slotOf(4, PAPER), slotOf(46, PAPER)] }, T0 + 1);

    expect(known(after).slots).toEqual(known(book).slots);
  });
});

describe("a slot that isn't known", () => {
  const UNKNOWN: BotFacts = {
    slots: [
      { slot: 5, unknown: true },
      { slot: 45, unknown: true },
    ],
  };

  it("keeps what it last held, its item or nothing, and says since when", () => {
    const book = told(watching(WHOLE), BOT, UNKNOWN, T0 + 5);

    expect(slot(book, 5)).toEqual({ last: { item: HELMET }, unknownSince: T0 + 5 });
    expect(slot(book, 45)).toEqual({ last: null, unknownSince: T0 + 5 });
    // The rest of the inventory stays: a container is open, no more.
    expect(slot(book, 36)).toEqual(holds(SWORD));
  });

  it("counts from when it stopped being known, however often it's said again", () => {
    const watch = watchOf([BOT, ["vitals", "place", "inventory"]]);
    const slots = everySlot({ 36: SWORD }).map((one) =>
      one.slot === 5 || one.slot === 45 ? { slot: one.slot, unknown: true } : one,
    );

    const first = told(watching(WHOLE), BOT, UNKNOWN, T0 + 5);
    const again = told(first, BOT, UNKNOWN, T0 + 6000);
    const renewed = answered(
      asked(again, watch, T0),
      answerOf([BOT, { held: 0, slots }]),
      T0 + 9000,
    );

    expect(slot(renewed, 5)).toEqual({ last: { item: HELMET }, unknownSince: T0 + 5 });
    expect(slot(renewed, 45)).toEqual({ last: null, unknownSince: T0 + 5 });
  });

  it("is known again with its item, or as empty, once told", () => {
    const book = told(watching(WHOLE), BOT, UNKNOWN, T0 + 5);

    const closed = told(book, BOT, { slots: [slotOf(5), slotOf(45, PAPER)] }, T0 + 99);

    expect(slot(closed, 5)).toEqual(holds(null));
    expect(slot(closed, 45)).toEqual(holds(PAPER));
  });

  it("is never there, so never empty, when the page never knew it", () => {
    const book = watching({ held: 0, slots: [{ slot: 5, unknown: true }, slotOf(9)] });

    expect(slot(book, 5)).toBeNull();
    expect(slot(told(book, BOT, UNKNOWN, T0 + 1), 5)).toBeNull();
  });

  it("isn't empty when an answer that knows the inventory doesn't name it", () => {
    const watch = watchOf([BOT, ["inventory"]]);

    const book = answered(
      asked(watching(WHOLE), watch, T0),
      answerOf([BOT, { held: 0, slots: [slotOf(36, SWORD)] }]),
      T0 + 7,
    );

    expect(slot(book, 5)).toEqual({ last: { item: HELMET }, unknownSince: T0 + 7 });
  });

  it("fades after more than 10 seconds, and never while it's known", () => {
    const since: SlotFacts = { last: null, unknownSince: T0 };

    expect(FADE_AFTER_MS).toBe(10_000);
    expect(isFaded(since, T0 + 10_000)).toBe(false);
    expect(isFaded(since, T0 + 10_001)).toBe(true);
    expect(isFaded(holds(HELMET), T0 + 99_999)).toBe(false);
  });
});

describe("frames that came after the request was sent", () => {
  const WATCH = watchOf([BOT, ["vitals", "place", "inventory"]]);

  it("count at once, and go on top of the answer", () => {
    const sent = asked(EMPTY_BOOK, WATCH, T0);

    const early = told(sent, BOT, { vitals: { food: 4 }, slots: [slotOf(9, PAPER)] }, T0 + 1);
    const book = answered(early, answerOf([BOT, WHOLE]), T0 + 2);

    expect(known(early).vitals).toEqual({ food: 4 });
    expect(known(book).vitals).toEqual({ food: 4 });
    expect(slot(book, 9)).toEqual(holds(PAPER));
    // What they didn't name is the answer's.
    expect(known(book).place).toEqual(PLACE);
    expect(slot(book, 5)).toEqual(holds(HELMET));
  });

  it("forget on top of the answer, the parts they name alone", () => {
    const early = told(asked(EMPTY_BOOK, WATCH, T0), BOT, { forgotten: ["place"] }, T0 + 1);

    const book = answered(early, answerOf([BOT, WHOLE]), T0 + 2);

    expect(known(book).place).toBeNull();
    expect(known(book).vitals).toEqual(WHOLE.vitals);
  });

  it("keep the item the answer knew in a slot they say isn't known", () => {
    const early = told(
      asked(EMPTY_BOOK, WATCH, T0),
      BOT,
      { slots: [{ slot: 5, unknown: true }] },
      T0 + 1,
    );

    const book = answered(early, answerOf([BOT, WHOLE]), T0 + 2);

    expect(slot(book, 5)).toEqual({ last: { item: HELMET }, unknownSince: T0 + 1 });
  });

  it("count no more once it's answered or refused: the next answer is the state again", () => {
    const early = told(asked(EMPTY_BOOK, WATCH, T0), BOT, { vitals: { food: 4 } }, T0 + 1);
    const once = answered(early, answerOf([BOT, WHOLE]), T0 + 2);
    const refused = unanswered(told(asked(once, WATCH, T0), BOT, { vitals: { food: 5 } }, T0 + 3));

    const after = [once, refused].map((book) =>
      known(answered(asked(book, WATCH, T0), answerOf([BOT, WHOLE]), T0 + 4)),
    );

    expect(known(refused).vitals).toEqual({ food: 5 });
    expect(after.map((facts) => facts.vitals)).toEqual([WHOLE.vitals, WHOLE.vitals]);
  });

  it("read as the answer and then each frame in turn, whatever they hold", () => {
    // The rule as the contract writes it, against what the book does: a seeded run of frames
    // before the answer, and the same frames after it.
    const random = seeded(7);
    for (let round = 0; round < 300; round += 1) {
      const start =
        random(2) === 0 ? asked(EMPTY_BOOK, WATCH, T0) : asked(watching(WHOLE), WATCH, T0);
      const answer = answerOf([BOT, anyFacts(random, true)]);
      const frames = Array.from({ length: random(5) }, () => anyFacts(random, false));
      const at = T0 + 50;

      let before = start;
      for (const frame of frames) {
        before = told(before, BOT, frame, at);
      }
      const book = answered(before, answer, at);
      let inTurn = answered(start, answer, at);
      for (const frame of frames) {
        inTurn = told(inTurn, BOT, frame, at);
      }

      expect(known(book), JSON.stringify({ round, answer, frames })).toEqual(known(inTurn));
    }
  });
});

describe("what's watched", () => {
  it("is the latest request's: a bot or a part it leaves out is dropped at once", () => {
    const both = watchOf([BOT, ["vitals", "place", "inventory"]], [OTHER, ["vitals"]]);
    const book = answered(
      asked(EMPTY_BOOK, both, T0),
      answerOf([BOT, WHOLE], [OTHER, { vitals: { food: 2 } }]),
      T0,
    );

    const after = asked(book, watchOf([BOT, ["vitals"]]), T0 + 1);

    expect([...after.bots.keys()]).toEqual([BOT]);
    expect(known(after)).toEqual({ ...GRANTED, vitals: WHOLE.vitals });
    expect(told(after, OTHER, { vitals: { food: 3 } }, T0 + 1)).toEqual(after);
  });

  it("drops what a page stopped wanting before the next request goes out", () => {
    const watch: WatchRequest = watchOf([BOT, ["vitals"]]);

    const book = narrowed(watching(WHOLE), watch);

    expect(known(book)).toEqual({ ...GRANTED, vitals: WHOLE.vitals });
    expect(known(told(book, BOT, { place: PLACE }, T0 + 1)).place).toBeNull();
    expect(narrowed(book, watchOf())).toEqual(EMPTY_BOOK);
  });

  it("never grows by narrowing, and stays the same book when nothing goes", () => {
    const book = watching(WHOLE, ["vitals"]);

    expect(narrowed(book, watchOf([BOT, ["vitals", "place"]], [OTHER, ["vitals"]]))).toBe(book);
  });

  it("holds nothing of a removed bot, whatever comes, until a watch names it again", () => {
    const watch = watchOf([BOT, ["vitals", "place", "inventory"]]);
    const sent = asked(watching(WHOLE), watch, T0);

    const gone = removed(sent, BOT);
    const late = answered(
      told(gone, BOT, { place: PLACE }, T0 + 1),
      answerOf([BOT, WHOLE]),
      T0 + 2,
    );
    const again = answered(asked(late, watch, T0), answerOf([BOT, WHOLE]), T0 + 3);

    expect([gone.bots.size, late.bots.size]).toEqual([0, 0]);
    expect(known(again).place).toEqual(PLACE);
  });
});

describe("what's shown is only the last known state", () => {
  const WATCH = watchOf([BOT, ["vitals"]]);

  it("once the last granted watch has run out, counted from when its request was sent", () => {
    // Its answer took 4 seconds.
    const book = answered(asked(EMPTY_BOOK, WATCH, T0), answerOf([BOT, WHOLE]), T0 + 4_000);

    expect(isLastKnown(known(book), T0_ENDS - 1)).toBe(false);
    expect(isLastKnown(known(book), T0_ENDS)).toBe(true);
    expect(known(book).vitals).toEqual(WHOLE.vitals);
  });

  it("for as long as its answer said the watch lasts", () => {
    const answer = { ...answerOf([BOT, WHOLE]), expires_in: 12 };

    const book = answered(asked(EMPTY_BOOK, WATCH, T0), answer, T0 + 1);

    expect(isLastKnown(known(book), T0 + 11_999)).toBe(false);
    expect(isLastKnown(known(book), T0 + 12_000)).toBe(true);
  });

  it("through a request under way, a refusal and a frame, until the next answer", () => {
    const sent = asked(watching(WHOLE), WATCH, T0 + 20_000);
    const refused = unanswered(sent);
    const framed = told(refused, BOT, { vitals: { food: 2 } }, T0 + 25_000);
    const again = answered(asked(framed, WATCH, T0 + 40_000), answerOf([BOT, WHOLE]), T0 + 41_000);

    for (const book of [sent, refused, framed]) {
      expect(isLastKnown(known(book), T0_ENDS - 1)).toBe(false);
      expect(isLastKnown(known(book), T0_ENDS)).toBe(true);
    }
    expect(isLastKnown(known(again), T0 + 69_999)).toBe(false);
    expect(isLastKnown(known(again), T0 + 70_000)).toBe(true);
  });

  it("for the bots that watch named alone: one never granted shows nothing to mark", () => {
    const both = watchOf([BOT, ["vitals"]], [OTHER, ["vitals"]]);

    const book = unanswered(asked(watching(WHOLE), both, T0 + 20_000));

    expect(isLastKnown(known(book), T0_ENDS)).toBe(true);
    expect(isLastKnown(known(book, OTHER), T0 + 99_999)).toBe(false);
  });

  it("at once where only frames told it, of a watch whose answer never came", () => {
    const early = told(asked(EMPTY_BOOK, WATCH, T0), BOT, { vitals: { food: 4 } }, T0 + 1);
    expect(isLastKnown(known(early), T0 + 2)).toBe(false);

    const lost = unanswered(early);

    expect(known(lost).vitals).toEqual({ food: 4 });
    expect(isLastKnown(known(lost), T0 + 2)).toBe(true);
  });
});

describe("a watch the server doesn't know, though it has its bots", () => {
  const WATCH = watchOf([BOT, ["vitals"]]);
  /** BOT's and OTHER's watch refused so; BOT was granted one before. */
  const refused = () =>
    notServed(
      unanswered(
        asked(watching(WHOLE), watchOf([BOT, ["vitals"]], [OTHER, ["vitals"]]), T0 + 10_000),
      ),
    );

  it("says of a bot no watch was granted for that nothing comes, and marks nothing", () => {
    const book = refused();

    expect(known(book, OTHER)).toEqual({ ...NOTHING_KNOWN, status: "not_served" });
    expect(isLastKnown(known(book, OTHER), T0 + 99_999)).toBe(false);
  });

  it("leaves a bot a watch was granted for as it was", () => {
    expect(known(refused())).toEqual({ ...GRANTED, vitals: WHOLE.vitals });
  });

  it("holds while the next request is under way and refused, until one is granted", () => {
    const sent = asked(notServed(asked(EMPTY_BOOK, WATCH, T0)), WATCH, T0 + 10_000);
    const again = unanswered(sent);
    const granted = answered(sent, answerOf([BOT, WHOLE]), T0 + 10_001);

    expect([sent, again].map((book) => known(book))).toEqual(
      [1, 2].map(() => ({ ...NOTHING_KNOWN, status: "not_served" })),
    );
    expect(known(granted)).toEqual({
      ...GRANTED,
      vitals: WHOLE.vitals,
      leaseEnds: T0_ENDS + 10_000,
    });
  });
});

describe("a place that was forgotten", () => {
  it("doesn't come back by itself: a new watch's answer brings it", () => {
    const lost = told(watching(WHOLE), BOT, { forgotten: ["place"] }, T0 + 1);
    const later = told(lost, BOT, { vitals: { food: 9 }, held: 2 }, T0 + 2);
    const watch = watchOf([BOT, ["vitals", "place", "inventory"]]);

    const again = answered(asked(later, watch, T0), answerOf([BOT, WHOLE]), T0 + 3);

    expect([known(lost).place, known(later).place]).toEqual([null, null]);
    expect(known(again).place).toEqual(PLACE);
  });

  it("comes with a frame when the bot enters its next world", () => {
    const left = told(
      watching(WHOLE),
      BOT,
      { forgotten: ["vitals", "place", "inventory"] },
      T0 + 1,
    );

    const joined = told(left, BOT, { place: PLACE }, T0 + 2);

    expect(known(joined).place).toEqual(PLACE);
  });
});

/** A small seeded generator: `random(n)` is a whole number from 0 to n - 1. */
function seeded(seed: number): (below: number) => number {
  let state = seed;
  return (below) => {
    state = (state * 48_271) % 2_147_483_647;
    return state % below;
  };
}

/** Any facts; an answer's name every slot or none, a frame's some, and may forget parts. */
function anyFacts(random: (below: number) => number, whole: boolean): BotFacts {
  const items = [HELMET, SWORD, PAPER];
  const anySlot = (n: number): BotFactsSlot => {
    const kind = random(5);
    return kind === 0
      ? { slot: n }
      : kind < 3
        ? { slot: n, unknown: true }
        : slotOf(n, items[random(3)]);
  };
  const numbers = Array.from({ length: LAST_SLOT - FIRST_SLOT + 1 }, (_, n) => n + FIRST_SLOT);
  const facts: BotFacts = {};
  if (random(2) === 0) {
    facts.vitals = { food: random(21) };
  }
  if (random(2) === 0) {
    facts.place = { ...PLACE, x: random(100) };
  }
  if (whole) {
    if (random(4) !== 0) {
      facts.held = random(9);
      facts.slots = numbers.map(anySlot);
    }
    return facts;
  }
  if (random(3) === 0) {
    facts.forgotten = (["vitals", "place", "inventory"] as const).filter(() => random(2) === 0);
  }
  if (random(2) === 0) {
    facts.held = random(9);
  }
  facts.slots = numbers.filter(() => random(6) === 0).map(anySlot);
  return facts;
}
