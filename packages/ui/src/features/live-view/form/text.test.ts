import { describe, expect, it } from "vitest";

import { BIDI_CONTROLS, cleaned, INVISIBLE } from "./text";

describe("cleaned", () => {
  it.each([
    ["a name as it is", "Bessie ❤️", "Bessie ❤️"],
    ["a formatting code with its character", "§aGreen§r", "Green"],
    ["a section sign at the end", "Cow§", "Cow"],
    ["a section sign before another", "§§aCow", "aCow"],
    ["line breaks and other controls", "a\nb\tc\u0085d\u007f", "abcd"],
    ["what turns the reading order", "\u202eevil\u2069", "evil"],
    ["what can't be seen", "A\u200bd\u{e0041}a\ufeff", "Ada"],
    ["nothing but such", "\u200b§k", ""],
  ])("keeps %s", (_, raw, text) => {
    expect(cleaned(raw, 64)).toBe(text);
  });

  it("cuts at characters, never inside one", () => {
    expect(cleaned("🐄🐄🐄", 2)).toBe("🐄🐄");
  });

  it("counts only what it keeps", () => {
    expect(cleaned("§a§b§cCow", 3)).toBe("Cow");
  });

  it("leaves no character of the two tables, and is done after once", () => {
    const all = [...BIDI_CONTROLS, ...INVISIBLE.flatMap(([first, last]) => [first, last])];
    const text = all.map((code) => `x${String.fromCodePoint(code)}`).join("");
    expect(cleaned(text, 1000)).toBe("x".repeat(all.length));
  });
});
