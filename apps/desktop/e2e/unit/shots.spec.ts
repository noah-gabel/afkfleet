// The screenshot baselines' settings (Plan.md P11.11; ADR-0020, U97, S130, S131): they're made only
// in the pinned image, compared to the last pixel, and named after their row.
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";

import { expect, test } from "@playwright/test";
import type { FullConfig, FullResult, TestCase, TestResult } from "@playwright/test/reporter";

import OrphansReporter from "../orphans-reporter";
import {
  COMPARE,
  IMAGE_MARKER,
  orphans,
  refusal,
  SHOT_ANNOTATION,
  shotsFolder,
  slug,
} from "../shots";

test("the shots run only in the pinned Linux image", () => {
  expect(refusal("linux", { [IMAGE_MARKER]: "1" })).toBeUndefined();
  for (const [platform, env] of [
    ["win32", { [IMAGE_MARKER]: "1" }],
    ["darwin", { [IMAGE_MARKER]: "1" }],
    ["linux", {}],
    ["linux", { [IMAGE_MARKER]: "yes" }],
  ] as const) {
    expect(refusal(platform, env), `${platform} ${JSON.stringify(env)}`).toMatch(/just shots/);
  }
});

test("a shot is compared to the last pixel, never with a tolerance", () => {
  expect(COMPARE).toEqual({ threshold: 0, animations: "disabled", caret: "hide", scale: "css" });
  expect(COMPARE).not.toHaveProperty("maxDiffPixels");
  expect(COMPARE).not.toHaveProperty("maxDiffPixelRatio");
});

test("a row's name becomes its file's name", () => {
  expect(slug("Home, every status")).toBe("home-every-status");
  expect(slug("a bot's screen, stacked")).toBe("a-bot-s-screen-stacked");
  expect(slug("2FA setup")).toBe("2fa-setup");
});

test("a baseline no row shot is an orphan, and only that", () => {
  expect(
    orphans(
      ["login-light.png", "gone-dark.png", "login-dark.png", "gone-light.png"],
      ["login-dark.png", "login-light.png", "new-dark.png"],
    ),
  ).toEqual(["gone-dark.png", "gone-light.png"]);
  expect(orphans(["login-dark.png"], ["login-dark.png"])).toEqual([]);
});

test("a spec's shots are in a folder of its own, for each place of the new interface too", () => {
  const specs = resolve("e2e", "specs");
  expect(shotsFolder(specs, join(specs, "theme-sweep.spec.ts"))).toBe("theme-sweep.spec.ts");
  expect(shotsFolder(specs, join(specs, "next", "start.rows.spec.ts"))).toBe(
    "next/start.rows.spec.ts",
  );
});

test("a compare fails on an orphan in any place's folder, though another has its name", async () => {
  const root = mkdtempSync(join(tmpdir(), "afkfleet-orphans-"));
  const files = [
    "theme-sweep.spec.ts/the-start-dark.png",
    "next/start.rows.spec.ts/the-start-dark.png",
  ];
  /** How a passing compare ends that shot `taken`. */
  const ended = async (taken: readonly string[]) => {
    const reporter = new OrphansReporter();
    reporter.onBegin({
      updateSnapshots: "none",
      configFile: join(root, "playwright.shots.config.ts"),
    } as FullConfig);
    reporter.onTestEnd(
      {
        annotations: taken.map((description) => ({ type: SHOT_ANNOTATION, description })),
      } as unknown as TestCase,
      { annotations: [] } as unknown as TestResult,
    );
    return reporter.onEnd({ status: "passed" } as FullResult);
  };
  const said: string[] = [];
  const { error } = console;
  console.error = (message: string) => said.push(message);
  try {
    for (const file of files) {
      mkdirSync(dirname(join(root, "e2e", "baselines", file)), { recursive: true });
      writeFileSync(join(root, "e2e", "baselines", file), "");
    }

    expect(await ended(files)).toBeUndefined();
    expect(await ended(files.slice(0, 1))).toEqual({ status: "failed" });
    expect(await ended(files.slice(1))).toEqual({ status: "failed" });
    expect(said.map((message) => message.split("\n").slice(1))).toEqual([
      ["next/start.rows.spec.ts/the-start-dark.png"],
      ["theme-sweep.spec.ts/the-start-dark.png"],
    ]);
  } finally {
    console.error = error;
    rmSync(root, { recursive: true, force: true });
  }
});
