import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { ANSWER_WITHIN, CLOCK, OUT_OF_SIGHT, type Rest, UNTOUCHED, Watching } from "./rest";

describe("Watching", () => {
  let told: Rest[];
  let watching: Watching;
  beforeEach(() => {
    vi.useFakeTimers({ now: 1_000 });
    told = [];
    watching = new Watching(CLOCK, (rest) => told.push(rest));
  });
  afterEach(() => {
    watching.close();
    vi.useRealTimers();
  });
  const kinds = () => told.map(({ kind }) => kind);

  it("pauses a minute after its window went out of sight, and goes on by itself", () => {
    watching.hidden(true);
    vi.advanceTimersByTime(OUT_OF_SIGHT - 1);
    expect(told).toEqual([]);
    vi.advanceTimersByTime(1);
    expect(kinds()).toEqual(["paused"]);
    vi.advanceTimersByTime(10 * UNTOUCHED);
    expect(kinds()).toEqual(["paused"]);
    watching.hidden(false);
    expect(kinds()).toEqual(["paused", "none"]);
    // Whoever brought it back was there then: the hour begins anew.
    vi.advanceTimersByTime(UNTOUCHED - 1);
    expect(kinds()).toEqual(["paused", "none"]);
  });

  it("doesn't pause for a window that was out of sight for less, however often", () => {
    for (let n = 0; n < 5; n += 1) {
      watching.hidden(true);
      vi.advanceTimersByTime(OUT_OF_SIGHT - 1);
      watching.hidden(false);
      vi.advanceTimersByTime(1_000);
    }
    expect(told).toEqual([]);
  });

  it("counts from when it went out of sight, however often that's told", () => {
    watching.hidden(true);
    vi.advanceTimersByTime(OUT_OF_SIGHT / 2);
    watching.hidden(true);
    vi.advanceTimersByTime(OUT_OF_SIGHT / 2);
    expect(kinds()).toEqual(["paused"]);
  });

  it("asks after an hour without a touch, and ends half a minute later", () => {
    vi.advanceTimersByTime(UNTOUCHED - 1);
    watching.touch();
    vi.advanceTimersByTime(UNTOUCHED - 1);
    expect(told).toEqual([]);
    vi.advanceTimersByTime(1);
    const endsAt = Date.now() + ANSWER_WITHIN;
    expect(told).toEqual([{ kind: "asks", endsAt }]);
    vi.advanceTimersByTime(ANSWER_WITHIN - 1);
    expect(kinds()).toEqual(["asks"]);
    vi.advanceTimersByTime(1);
    expect(kinds()).toEqual(["asks", "ended"]);
  });

  it("goes on with any touch while it asks, and only by the person's word once it ended", () => {
    vi.advanceTimersByTime(UNTOUCHED);
    watching.touch();
    expect(kinds()).toEqual(["asks", "none"]);
    vi.advanceTimersByTime(UNTOUCHED + ANSWER_WITHIN);
    expect(kinds()).toEqual(["asks", "none", "asks", "ended"]);
    watching.touch();
    watching.hidden(true);
    watching.hidden(false);
    expect(watching.rest.kind).toBe("ended");
    watching.goOn();
    expect(watching.rest.kind).toBe("none");
  });

  it("does what was due while the PC slept as soon as it's awake", () => {
    watching.hidden(true);
    vi.setSystemTime(1_000 + 5 * UNTOUCHED);
    vi.advanceTimersByTime(OUT_OF_SIGHT);
    expect(kinds()).toEqual(["paused"]);
  });

  it("waits for nothing once it's closed", () => {
    watching.hidden(true);
    watching.close();
    expect(vi.getTimerCount()).toBe(0);
    vi.advanceTimersByTime(OUT_OF_SIGHT);
    expect(told).toEqual([]);
  });
});
