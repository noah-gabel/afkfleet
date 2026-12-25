import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { Facts } from "./Facts";

describe("labelled facts", () => {
  it.each(["card", "screen"] as const)(
    "on a %s give a value without a break less room than it asks, and break it there",
    (place) => {
      const world = `minecraft:${"a".repeat(118)}`;

      render(<Facts facts={[{ term: "Dimension", value: world }]} place={place} />);

      // jsdom has no layout: the e2e suite's bot-live.spec.ts measures it.
      const value = screen.getByText(world);
      expect(value.tagName).toBe("DD");
      expect([...value.classList]).toContain("break-words");
      expect([...(value.closest("dl")?.classList ?? [])]).toContain(
        "grid-cols-[max-content_minmax(0,1fr)]",
      );
    },
  );
});
