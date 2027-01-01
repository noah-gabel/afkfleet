// The one curve that the new interface's stylesheet moves by itself is the spring of everything else
// (docs/design/decisions.md, D2-1): packages/ui/src/next/styles.css holds what motion/spring.ts works out.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { easing, TIMES } from "../packages/ui/src/next/motion/spring.ts";

test("the stylesheet's curve is the user's spring, worked out", () => {
  const { css, ms } = easing(TIMES.room);
  const styles = readFileSync(
    new URL("../packages/ui/src/next/styles.css", import.meta.url),
    "utf8",
  )
    .replace(/\s+/g, " ")
    .replaceAll("( ", "(")
    .replaceAll(" )", ")");
  assert.ok(styles.includes(`--time-settle: ${ms}ms;`), `--time-settle: ${ms}ms`);
  assert.ok(styles.includes(`--ease-settle: ${css};`), `--ease-settle: ${css}`);
});
