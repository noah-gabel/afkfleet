// A row of the new interface (ADR-0083): today's measures and screenshots (../theme.ts), and what its
// controls have to hold on top, since they're drawn anew (docs/design/decisions.md, D2-5).
import type { Page } from "@playwright/test";

import { expect, shooting } from "../../fixtures";
import type { ShotOptions } from "../shoot";
import { bothThemes, inScheme, lines } from "../theme";

/**
 * Holds what's on the page in both themes as `name`: every text and each focus stop at AA, and the line
 * around each field, tick and switch at 3:1 on its ground. In the screenshots' project, the row's
 * baselines instead, as `shot` asks.
 */
export async function row(page: Page, name: string, shot: ShotOptions = {}): Promise<void> {
  await bothThemes(page, name, shot);
  if (shooting()) {
    return;
  }
  for (const scheme of ["dark", "light"] as const) {
    await inScheme(page, scheme);
    expect((await lines(page)).low, `${name} in ${scheme}: a control's line`).toEqual([]);
  }
}
