import { describe, expect, it } from "vitest";

import { watchOf } from "../test/facts";
import { botId } from "../test/live";
import { allowed, type FactsWant, NO_BLOCKS, sameWatch, unionOf } from "./factsWants";
import { WATCH_MAX_BOTS } from "./limits";
import { watchRequest } from "./schemas";

const ONE = botId(1);
const TWO = botId(2);

/** The `n`th of many bots. */
const many = (n: number) => `01900000-0000-7000-8000-${String(n).padStart(12, "0")}`;

describe("the union of what's wanted", () => {
  it("names each bot once, by ID, with every part somebody wants of it, each once", () => {
    const wants: FactsWant[] = [
      { botId: TWO, parts: ["vitals"] },
      { botId: ONE, parts: ["inventory", "vitals"] },
      { botId: ONE, parts: ["place", "vitals"] },
    ];

    expect(unionOf(wants)).toEqual(
      watchOf([ONE, ["vitals", "place", "inventory"]], [TWO, ["vitals"]]),
    );
  });

  it("is empty for no want, and for one of no part", () => {
    expect(unionOf([])).toEqual({ bots: [] });
    expect(unionOf([{ botId: ONE, parts: [] }])).toEqual({ bots: [] });
  });

  it("asks the place and the inventory of the bot wanted last, and the rest of the other's", () => {
    const wants: FactsWant[] = [
      { botId: ONE, parts: ["vitals", "place", "inventory"] },
      { botId: TWO, parts: ["inventory"] },
      { botId: many(9), parts: ["vitals"] },
    ];

    expect(unionOf(wants)).toEqual(
      watchOf([many(9), ["vitals"]], [ONE, ["vitals"]], [TWO, ["inventory"]]),
    );
  });

  it("names no more bots than a watch takes, the newest wants first", () => {
    const wants = Array.from({ length: WATCH_MAX_BOTS + 3 }, (_, n) => ({
      botId: many(n),
      parts: ["vitals"] as const,
    }));

    const union = unionOf(wants);

    expect(union.bots).toHaveLength(WATCH_MAX_BOTS);
    expect(union.bots[0]?.bot_id).toBe(many(3));
    expect(watchRequest.safeParse(union).success).toBe(true);
  });
});

describe("what of it may be asked", () => {
  const WISHED = watchOf([ONE, ["vitals", "place"]], [TWO, ["place"]]);

  it("is all of it while nothing is blocked", () => {
    expect(allowed(WISHED, NO_BLOCKS)).toEqual(WISHED);
  });

  it("leaves out a bot that's gone, and a refused place with the bot it was all of", () => {
    expect(allowed(WISHED, { gone: new Set([ONE]), placeless: new Set() })).toEqual(
      watchOf([TWO, ["place"]]),
    );
    expect(allowed(WISHED, { gone: new Set(), placeless: new Set([ONE, TWO]) })).toEqual(
      watchOf([ONE, ["vitals"]]),
    );
  });
});

describe("two watches", () => {
  it("ask the same with the same bots and the same parts of each", () => {
    const watch = watchOf([ONE, ["vitals", "place"]], [TWO, ["vitals"]]);

    expect(sameWatch(watch, watchOf([ONE, ["vitals", "place"]], [TWO, ["vitals"]]))).toBe(true);
    expect(sameWatch(watch, watchOf([ONE, ["vitals"]], [TWO, ["vitals"]]))).toBe(false);
    expect(sameWatch(watch, watchOf([ONE, ["vitals", "place"]]))).toBe(false);
    expect(sameWatch(watch, watchOf([ONE, ["vitals", "place"]], [many(3), ["vitals"]]))).toBe(
      false,
    );
  });
});
