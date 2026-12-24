// A bot's live facts on its page (Plan.md P18.7; ADR-0063), in Edge: the watch's answer shows, an
// event changes one value and leaves the rest, a container the bot opens never empties its armor, which
// fades once it isn't known for more than 10 seconds, a bot that leaves its world leaves
// placeholders, and one whose agent is too old says so. Someone below Manage is never asked where it
// stands, and leaving the page ends the watch.
import type { Page } from "@playwright/test";

import { type FakeBackend, MEMBER, OWNER } from "../fake/backend";
import { CONTAINER_OPENS, IN_A_WORLD } from "../fake/facts";
import { expect, fakeBackend, test } from "../fixtures";
import { ahead, enterCode, expectHome, idle, logIn, push } from "./steps";

/** Signed in as `username`, on AfkBot1's page: its Live card. */
async function onTheBot(page: Page, backend: FakeBackend, username: string) {
  await page.goto("/");
  await logIn(page, username);
  await enterCode(page, backend.code(username));
  await expectHome(page, username);
  await page.getByRole("link", { name: "Open AfkBot1" }).click();
  return page.getByRole("main").getByRole("region", { name: "Live" });
}

test("a bot's facts show, change with each event, and never read as empty or as 0", async ({
  page,
  context,
}) => {
  const backend = await fakeBackend(context);
  backend.addAccount(OWNER);
  backend.setBot("AfkBot1", {
    desiredState: "running",
    status: { kind: "reported", state: "online" },
    live: IN_A_WORLD,
  });
  const live = await onTheBot(page, backend, OWNER);
  const slots = live.getByRole("list", { name: "Inventory" }).getByRole("listitem");
  const helmet = slots.filter({ hasText: "Slot 5 · head" });

  await expect(live.getByText("13.5 of 20")).toBeVisible();
  await expect(live.getByText("17 of 20")).toBeVisible();
  await expect(live.getByText("12.5, 64, -300.2")).toBeVisible();
  await expect(live.getByText("minecraft:overworld")).toBeVisible();
  await expect(helmet).toContainText("minecraft:diamond_helmet × 1");
  await expect(slots.filter({ hasText: "in its hand" })).toContainText("1500 of 1561 uses left");

  await push(
    page,
    backend.tellFacts("AfkBot1", { vitals: { health: 4, max_health: 20, food: 17 } }),
  );
  await expect(live.getByText("4 of 20", { exact: true })).toBeVisible();
  await expect(live.getByText("12.5, 64, -300.2")).toBeVisible();

  // The bot opens a chest: its armor stays as it was, then fades.
  await push(page, backend.tellFacts("AfkBot1", CONTAINER_OPENS));
  await push(page, backend.tellFacts("AfkBot1", { held: 4 }));
  await expect(live.getByText("Hotbar 5 (slot 40)")).toBeVisible();
  await expect(helmet).toContainText("minecraft:diamond_helmet × 1");
  await expect(live.getByText(/^Not known since/)).toHaveCount(0);
  await ahead(page, 11_000);
  await push(page, backend.tellFacts("AfkBot1", { held: 5 }));
  await expect(helmet).toContainText("minecraft:diamond_helmet × 1");
  await expect(helmet.getByText(/^Not known since/)).toBeVisible();
  await expect(live.getByText(/^Not known since/)).toHaveCount(5);

  // It leaves its world: nothing is known, which is no number and no empty slot.
  await push(page, backend.tellFacts("AfkBot1", { forgotten: ["vitals", "place", "inventory"] }));
  await expect(live.getByText("4 of 20", { exact: true })).toHaveCount(0);
  await expect(live.getByText("Not known", { exact: true })).toHaveCount(11);
  await expect(live.getByText("Empty", { exact: true })).toHaveCount(0);
});

test("a bot whose agent is too old says what it needs", async ({ page, context }) => {
  const backend = await fakeBackend(context);
  backend.addAccount(OWNER);
  backend.setBot("AfkBot1", { live: { status: "agent_too_old", facts: {} } });

  const live = await onTheBot(page, backend, OWNER);

  await expect(
    live.getByText("The bot's agent is too old to send live values. It needs an update."),
  ).toBeVisible();
  await expect(live.getByRole("list")).toHaveCount(0);
});

test("someone below Manage gets everything but the place, and leaving the page ends the watch", async ({
  page,
  context,
}) => {
  const backend = await fakeBackend(context);
  backend.share(backend.addAccount(OWNER), MEMBER, "control");
  backend.setBot("AfkBot1", { live: IN_A_WORLD });

  const live = await onTheBot(page, backend, MEMBER);
  await expect(live.getByText("13.5 of 20")).toBeVisible();
  await expect(live.getByText("Position")).toHaveCount(0);
  await expect(page.getByText("-300.2")).toHaveCount(0);

  await idle(page);
  const asked = backend.timesCalled("watch_facts");
  await page.getByRole("navigation", { name: "Main" }).getByRole("link", { name: "Home" }).click();
  await expectHome(page, MEMBER);
  await expect.poll(() => backend.timesCalled("watch_facts")).toBe(asked + 1);
});
