import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

import { readPalette, rgb, TOKENS } from "./palette";

describe("the palette", () => {
  it("names tokens that both themes have", () => {
    const styles = readFileSync("src/styles.css", "utf8");
    const [light = "", dark = ""] = styles.split("\n.dark {");
    for (const token of Object.values(TOKENS)) {
      expect(light, token).toContain(`\n  ${token}: #`);
      expect(dark, token).toContain(`\n  ${token}: #`);
    }
  });

  it("reads the colours that hold where the view stands, in one form", () => {
    const place = document.createElement("div");
    place.style.setProperty("--view-sky", " #ABC");
    place.style.setProperty("--view-unknown", "#16191c");
    document.body.append(place);
    const palette = readPalette(place, null);
    place.remove();
    expect(palette).toMatchObject({ sky: "#aabbcc", unknown: "#16191c" });
  });

  it("takes a colour apart", () => {
    expect(rgb("#16191c")).toEqual([0x16, 0x19, 0x1c]);
    expect(rgb("")).toEqual([0, 0, 0]);
  });
});
