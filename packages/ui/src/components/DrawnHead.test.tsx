import { render } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { DrawnHead } from "./DrawnHead";

/** What's drawn for `name`, as markup. */
function drawn(name: string): string {
  const { container, unmount } = render(<DrawnHead name={name} className="size-12" />);
  const markup = container.innerHTML;
  unmount();
  return markup;
}

describe("the drawn head", () => {
  it("is the same for the same name, and not for every other", () => {
    expect(drawn("AfkBot1")).toBe(drawn("AfkBot1"));
    expect(new Set([1, 2, 3, 4, 5, 6, 7, 8].map((n) => drawn(`AfkBot${n}`))).size).toBeGreaterThan(
      4,
    );
  });

  it("draws for any name, and leaves saying it to the text beside it", () => {
    for (const name of ["", "a", "Made Up#1234", "名前", "🙂"]) {
      const { container, unmount } = render(<DrawnHead name={name} className="size-12" />);
      expect(container.querySelector("svg")?.getAttribute("aria-hidden")).toBe("true");
      expect(container.querySelectorAll("rect").length).toBeGreaterThan(5);
      expect(container.querySelector("rect:not([class])")).toBeNull();
      unmount();
    }
  });
});
