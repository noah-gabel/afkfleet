import { describe, expect, it } from "vitest";

import { Pace } from "./pace";

const paced = (...times: number[]) => {
  const pace = new Pace();
  for (const ms of times) {
    pace.add(ms);
  }
  return pace.slow;
};
const many = (ms: number, count = 24) => Array.from({ length: count }, () => ms);

describe("Pace", () => {
  it("calls a PC slow that takes long for most pictures, and for good", () => {
    expect(paced(...many(80))).toBe(true);
    expect(paced(...many(80), ...many(5))).toBe(true);
  });

  it("calls none slow for a few pictures, nor for one that stutters", () => {
    expect(paced(...many(80, 23))).toBe(false);
    expect(paced(...many(16), 900, 16, 700, 16)).toBe(false);
    expect(paced(...many(33))).toBe(false);
  });
});
