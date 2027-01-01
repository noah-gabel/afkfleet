import { describe, expect, it } from "vitest";

import type { Edition } from "../generated/Edition";
import { editionLabel } from "./edition";

describe("an account's edition", () => {
  it("reads Java or Bedrock, and a value a newer server sends as it came", () => {
    expect(editionLabel("java")).toBe("Java");
    expect(editionLabel("bedrock")).toBe("Bedrock");
    expect(editionLabel("console" as Edition)).toBe("console");
  });
});
