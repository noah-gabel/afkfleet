import { describe, expect, it } from "vitest";

import rustCaps from "../../../../../../crates/fleet-core/src/live_view/caps.rs?raw";
import rustName from "../../../../../../crates/fleet-core/src/live_view/name.rs?raw";
import rustText from "../../../../../../crates/fleet-core/src/text.rs?raw";
import * as caps from "./caps";
import { BIDI_CONTROLS, INVISIBLE } from "./text";

/** What a constant of `caps.rs` is worth, a duration in ms. */
function rust(name: string): number {
  const found = new RegExp(`pub const ${name}: [^=]+ =\\s*([^;]+);`).exec(rustCaps)?.[1] ?? "";
  const duration = /^Duration::from_(millis|secs)\((\d+)\)$/.exec(found);
  if (duration !== null) {
    return Number(duration[2]) * (duration[1] === "secs" ? 1000 : 1);
  }
  const product = (text: string) =>
    text.split("*").reduce((all, one) => {
      const word = one.trim();
      return all * (word === "MAX_MESSAGE" ? rust("MAX_MESSAGE") : Number(word));
    }, 1);
  const [first = "", ...less] = found.split(" - ");
  return less.reduce((rest, one) => rest - product(one), product(first));
}

describe("the form's numbers", () => {
  const { MISSING, AIR, HIDDEN, MARKS, ...shared } = caps;

  it.each(Object.entries(shared))("%s is fleet-core's", (name, value) => {
    expect(rust(name)).toBe(value);
  });

  it("has fleet-core's marks, all of them and no other, and the first name right behind", () => {
    const marks = [...rustName.matchAll(/pub const (\w+): Self = Self\((\d+)\);/g)];
    const first = /const FIRST: u16 = (\d+);/.exec(rustName)?.[1];
    expect(Object.fromEntries(marks.map(([, name, code]) => [name, Number(code)]))).toEqual({
      MISSING,
      AIR,
      HIDDEN,
    });
    expect(Number(first)).toBe(MARKS);
    expect(MARKS).toBe(marks.length);
  });

  it("leaves no name's code outside two bytes", () => {
    expect(caps.MAX_NAMES + MARKS).toBeLessThanOrEqual(65_536);
  });
});

describe("what's cleaned out of a text", () => {
  const table = (name: string) =>
    new RegExp(`const ${name}: \\[[^\\]]+\\] = \\[([\\s\\S]*?)\\n\\];`).exec(rustText)?.[1] ?? "";
  const codes = (text: string) =>
    [...text.replace(/\/\/.*$/gm, "").matchAll(/\\u\{([0-9A-F]+)\}/g)].map(([, hex]) =>
      Number.parseInt(hex ?? "", 16),
    );

  it("is fleet-core's table of bidirectional controls", () => {
    expect(codes(table("BIDI_CONTROLS"))).toEqual(BIDI_CONTROLS);
  });

  it("is fleet-core's table of invisible characters", () => {
    expect(codes(table("INVISIBLE"))).toEqual(INVISIBLE.flat());
  });
});
