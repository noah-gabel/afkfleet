// Bedrock accounts as stories (P18.56, ADR-0074): the Owner links one and sets where its bot plays;
// an account without a player says what to do; and who may not link one never reads of it. Every
// account and server here is made up.

import { BEDROCK_NAME, LINK_CODE, MEMBER, OWNER } from "../fake/backend";
import { expect, fakeBackend, test } from "../fixtures";
import { enterCode, FLOW_END_MS, logIn } from "./steps";

test("the Owner links a Bedrock account, and its bot plays only where the host lets it", async ({
  page,
  context,
}) => {
  const backend = await fakeBackend(context);
  backend.allowBedrock("play.example.com");
  await page.goto("/");
  await logIn(page, OWNER);
  await enterCode(page, backend.code(OWNER));

  await page.getByRole("link", { name: "Accounts" }).click();
  await page.getByRole("link", { name: "Microsoft account" }).click();
  await expect(page.getByRole("radio", { name: "Java" })).toBeChecked();
  await page.getByRole("radio", { name: "Bedrock" }).check();
  await expect(page.getByText(/sign in with the account you play Minecraft Bedrock/)).toBeVisible();
  await expect(page.getByText('Microsoft will show "Minecraft for Android".')).toBeVisible();
  await expect(page.getByText(/^Never enter a code someone sent you/)).toBeVisible();
  await page.getByRole("button", { name: "Get a code" }).click();
  await expect(page.getByText(LINK_CODE, { exact: true })).toBeVisible();
  await expect(page.getByText(`${BEDROCK_NAME} is now connected to afkfleet`)).toBeVisible({
    timeout: FLOW_END_MS,
  });
  expect(backend.timesCalled("start_link")).toBe(0);
  await page.getByRole("link", { name: "Open account" }).click();
  await expect(page.getByRole("heading", { name: BEDROCK_NAME, level: 1 })).toBeVisible();
  await expect(page.getByText("Bedrock", { exact: true })).toBeVisible();
  await expect(page.getByText("Bedrock accounts can't be shared.")).toBeVisible();
  await expect(page.getByRole("button", { name: "Share" })).toHaveCount(0);

  await page.getByRole("link", { name: "Home", exact: true }).first().click();
  await page.getByRole("link", { name: `Open ${BEDROCK_NAME}` }).click();
  await expect(page.getByText("Bedrock", { exact: true })).toBeVisible();
  await page.getByRole("button", { name: "Set", exact: true }).click();
  await page.getByLabel("Server address").fill("mc.example.com");
  await page.getByRole("button", { name: "Save" }).click();
  await expect(
    page.getByText("This host allows Bedrock bots only on the servers in its configuration."),
  ).toBeVisible();
  await page.getByLabel("Server address").fill("play.example.com");
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page.getByLabel("Server address")).toHaveCount(0);
  await expect(page.getByText("play.example.com", { exact: true })).toBeVisible();
});

test("an account without a Bedrock player says what to do, and a new code is a Bedrock one", async ({
  page,
  context,
}) => {
  const backend = await fakeBackend(context);
  backend.allowBedrock("play.example.com");
  backend.endLinkWith({ status: "refused", reason: "no_bedrock_player" });
  await page.goto("/");
  await logIn(page, OWNER);
  await enterCode(page, backend.code(OWNER));
  await page.getByRole("link", { name: "Accounts" }).click();
  await page.getByRole("link", { name: "Microsoft account" }).click();
  await page.getByRole("radio", { name: "Bedrock" }).check();
  await page.getByRole("button", { name: "Get a code" }).click();

  await expect(
    page.getByText("Open Minecraft Bedrock once with this account, then try again.", {
      exact: true,
    }),
  ).toBeVisible({ timeout: FLOW_END_MS });
  await expect(page.getByText(LINK_CODE, { exact: true })).toHaveCount(0);
  backend.endLinkWith(null);
  await page.getByRole("button", { name: "Get a new code" }).click();

  await expect(page.getByText(`${BEDROCK_NAME} is now connected to afkfleet`)).toBeVisible({
    timeout: FLOW_END_MS,
  });
  expect(backend.timesCalled("start_bedrock_link")).toBe(2);
  expect(backend.timesCalled("start_link")).toBe(0);
});

for (const [who, username, allowed] of [
  ["a Member, though the host allows it", MEMBER, true],
  ["the Owner whose host doesn't allow it", OWNER, false],
] as const) {
  test(`linking is today's for ${who}`, async ({ page, context }) => {
    const backend = await fakeBackend(context);
    if (allowed) {
      backend.allowBedrock("play.example.com");
    }
    backend.addAccount(username);
    await page.goto("/");
    await logIn(page, username);
    await enterCode(page, backend.code(username));
    await expect(page.getByRole("link", { name: "Open AfkBot1" })).toBeVisible();
    await expect(page.locator("body")).not.toContainText(/bedrock|android/i);

    await page.getByRole("link", { name: "Accounts" }).click();
    await expect(page.getByText("Java", { exact: true })).toBeVisible();
    await expect(page.locator("body")).not.toContainText(/bedrock|android/i);
    await page.getByRole("link", { name: "Link Microsoft account" }).click();
    await expect(page.getByRole("button", { name: "Get a code" })).toBeVisible();
    await expect(page.getByRole("radio")).toHaveCount(0);
    await expect(page.locator("body")).not.toContainText(/bedrock|android/i);
    await page.getByRole("button", { name: "Get a code" }).click();

    await expect(page.getByText("AfkBot2 is now connected to afkfleet")).toBeVisible({
      timeout: FLOW_END_MS,
    });
    await expect(page.locator("body")).not.toContainText(/bedrock|android/i);
    expect(backend.timesCalled("start_bedrock_link")).toBe(0);
  });
}

test("a long Bedrock name wraps between its words, on its cards and its screens", async ({
  page,
  context,
}) => {
  const name = "Afk Bot With A Very Long Tag#123";
  const backend = await fakeBackend(context);
  backend.allowBedrock("play.example.com");
  backend.addBedrockAccount(OWNER, { name });
  await page.goto("/");
  await logIn(page, OWNER);
  await enterCode(page, backend.code(OWNER));
  // The lines each word of the heading stands on: one, unless it's cut.
  const wordLines = (level: number) =>
    page.getByRole("heading", { name, level }).evaluate((heading) => {
      const text = document.createTreeWalker(heading, NodeFilter.SHOW_TEXT).nextNode();
      const words = [...(text?.textContent ?? "").matchAll(/\S+/g)];
      return words.map((word) => {
        const range = document.createRange();
        range.setStart(text as Text, word.index);
        range.setEnd(text as Text, word.index + word[0].length);
        return range.getClientRects().length;
      });
    });
  const whole = [1, 1, 1, 1, 1, 1, 1];

  await expect(page.getByRole("link", { name: `Open ${name}` })).toBeVisible();
  for (const width of [1280, 1000, 800]) {
    await page.setViewportSize({ width, height: 720 });
    expect.soft(await wordLines(2), `Home at ${width}`).toEqual(whole);
  }
  await page.getByRole("link", { name: `Open ${name}` }).click();
  await expect(page.getByRole("heading", { name, level: 1 })).toBeVisible();
  for (const width of [1280, 1000, 800]) {
    await page.setViewportSize({ width, height: 720 });
    expect.soft(await wordLines(1), `its bot at ${width}`).toEqual(whole);
  }
  await page.getByRole("link", { name: "Accounts" }).click();
  await page.getByRole("link", { name, exact: true }).click();
  await expect(page.getByText("Nobody else has access.")).toBeVisible();
  for (const width of [1280, 1000, 800]) {
    await page.setViewportSize({ width, height: 720 });
    expect.soft(await wordLines(1), `its account at ${width}`).toEqual(whole);
  }
});
