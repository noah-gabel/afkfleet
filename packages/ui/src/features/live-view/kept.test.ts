import { afterEach, describe, expect, it, vi } from "vitest";

import { BIG_KEY, keepBig, keptBig } from "./kept";

describe("the kept choice", () => {
  afterEach(() => {
    vi.unstubAllGlobals();
    localStorage.removeItem(BIG_KEY);
  });

  it("is the bot's eyes at first, and then what the person chose", () => {
    expect(keptBig()).toBe("eyes");
    keepBig("map");
    expect(keptBig()).toBe("map");
    keepBig("eyes");
    expect(keptBig()).toBe("eyes");
  });

  it("is the bot's eyes where something else was stored, or nothing can be", () => {
    localStorage.setItem(BIG_KEY, "<b>");
    expect(keptBig()).toBe("eyes");
    const broken = () => {
      throw new Error("no storage");
    };
    vi.stubGlobal("localStorage", { getItem: broken, setItem: broken });
    expect(() => keepBig("map")).not.toThrow();
    expect(keptBig()).toBe("eyes");
  });
});
