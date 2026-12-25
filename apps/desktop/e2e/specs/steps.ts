// What the e2e specs do on a page, as a user does it (Plan.md P8.9).
import type { LiveUpdateMessage } from "@afkfleet/ui/generated/LiveUpdateMessage";
import type { Page } from "@playwright/test";

import { PUSH_HOOK } from "../app/push";
import { type FakeBackend, PASSWORD } from "../fake/backend";
import { expect, shooting, unanswered } from "../fixtures";
import { NOW } from "../shots";

/**
 * How long a wait for a link flow's end may take. The fake flow reads `waiting` first and
 * `linked` from its second read on, and the link screen reads every 2 s
 * (`LINK_FLOW_POLL_MS`), so the end shows a poll interval and two round trips through MSW
 * after the code: on a loaded windows-latest runner that passed Playwright's default 5 s.
 * Every other wait keeps the default.
 */
export const FLOW_END_MS = 15_000;

/**
 * The password step of the login form. It waits for that form first: a screen that is leaving may
 * hold fields of the same names, such as "Share with"'s Username, while a logout is on its way.
 */
export async function logIn(page: Page, username: string, password = PASSWORD): Promise<void> {
  await expect(page.getByRole("heading", { name: "Log in" })).toBeVisible();
  await page.getByLabel("Username").fill(username);
  await page.getByLabel("Password", { exact: true }).fill(password);
  await page.getByRole("button", { name: "Log in" }).click();
}

/** A code in the six boxes, which send when full. */
export async function enterCode(page: Page, code: string): Promise<void> {
  await page.getByLabel("Code").fill(code);
}

/**
 * The first login's 2FA setup, from its first screen to Home: the QR code and the key, the
 * confirming code, the recovery codes (copied, then checked off), and the next code.
 * Answers the recovery codes the clipboard held.
 */
export async function setUp2fa(page: Page, backend: FakeBackend, username: string) {
  await expect(page.getByRole("heading", { name: "Set up 2FA" })).toBeVisible();
  await expect(page.getByRole("img", { name: "QR code for your authenticator app" })).toBeVisible();
  await expect(page.getByText("JBSW Y3DP EHPK 3PXP")).toBeVisible();
  await enterCode(page, backend.setupCode());
  await expect(page.getByRole("list", { name: "Recovery codes" })).toBeVisible();
  await page.getByRole("button", { name: "Copy all" }).click();
  const copied = await page.evaluate(() => navigator.clipboard.readText());
  await page.getByLabel("I've saved these codes").check();
  await page.getByRole("button", { name: "Continue" }).click();
  await expect(page.getByText(/Wait for a new code/)).toBeVisible();
  await enterCode(page, backend.code(username));
  await expectHome(page, username);
  return copied;
}

/** Pushes `update` into the page's live events, as the app's Rust side sends one (push.ts). */
export async function push(page: Page, update: LiveUpdateMessage): Promise<void> {
  await page.evaluate(
    ([hook, sent]) => {
      (window as unknown as Record<string, (update: unknown) => void>)[hook]?.(sent);
    },
    [PUSH_HOOK, update] as const,
  );
}

/**
 * Moves the page's `Date` on by `ms`, for what changes with age alone: its timers go on as they
 * were, so push something that renders it again. The shots' clock stands at `NOW`; elsewhere it's the
 * real one, and Playwright's own clock would have to be there before the guards (fixtures.ts).
 */
export async function ahead(page: Page, ms: number): Promise<void> {
  if (shooting()) {
    await page.clock.setFixedTime(new Date(new Date(NOW).getTime() + ms));
    return;
  }
  await page.evaluate((by) => {
    const now = Date.now;
    Date.now = () => now() + by;
  }, ms);
}

/** Home, for `username`: the bots' heading, and the Account box's user, with `role` when given. */
export async function expectHome(page: Page, username: string, role?: string): Promise<void> {
  await expect(page.getByRole("heading", { name: "Bots" })).toBeVisible();
  const account = page.getByRole("group", { name: "Account" });
  await expect(account.getByRole("link", { name: new RegExp(`^${username}, `) })).toBeVisible();
  if (role !== undefined) {
    await expect(
      account.getByRole("link", { name: `${username}, ${role}, Profile` }),
    ).toBeVisible();
  }
}

/**
 * Waits until every command the page sent has its answer, but those the fake keeps open on
 * purpose (`FakeBackend.keepsOpen`: a held read, the live events watch).
 *
 * The fake answers a read with what it holds when the read arrives. So a spec that changes the fake
 * behind the app's back, or shoots a screen, right after something made the app read, races that
 * read: on a slow runner the read came second, and the screen showed the changed row where the
 * spec meant the earlier one, or "…" where its baseline names a mode (found on `main`,
 * 2026-11-13, and with the fake's answers held back 1.5 s; Phase 13, group G). Wait first for
 * something on the page that only shows once the read was sent, then for this.
 */
export async function idle(page: Page): Promise<void> {
  await expect.poll(() => unanswered(page), { message: "commands still unanswered" }).toEqual([]);
}
