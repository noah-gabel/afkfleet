// Nobody who may not link a Bedrock account learns from the app that there is one (ADR-0074, E14;
// D8-8): on every screen there is, for a Member, and for an Admin and the Owner whose host doesn't
// allow it. A new screen fails the first test until it has its row here.
import { act, cleanup, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import type { ApiClient } from "../api/ApiClient";
import type { AccountResponse } from "../generated/AccountResponse";
import type { BotResponse } from "../generated/BotResponse";
import type { LinkFlowResponse } from "../generated/LinkFlowResponse";
import type { MeResponse } from "../generated/MeResponse";
import type { RefusalReason } from "../generated/RefusalReason";
import type { UnplacedReason } from "../generated/UnplacedReason";
import { account, accountId, BOB_ID, grant, STARTED } from "../test/accounts";
import { entry, listedUser } from "../test/audit";
import { me } from "../test/fixtures";
import { bot, botId, line, mode, modeId } from "../test/live";
import { settings, settingsId } from "../test/servers";
import { signedIn } from "../test/signedIn";
import { refusal } from "../test/signIn";

/**
 * How long one screen with every press on it may take: it grows with the screen's buttons. Home's ten
 * take 0.8 s here, and CI's runner has been more than four times slower, near Vitest's own 5 s.
 */
const PRESSES_MS = 20_000;

/** Its name, and the app that Microsoft's page names for such an account alone. */
const GIVES_IT_AWAY = /bedrock|android/i;

/** The routes nobody is signed in on, where the app knows nobody's rights. */
const SIGNED_OUT = ["/", "/login", "/register", "/setup"];

/**
 * Every signed-in route: its address here, a text that says its own content is there, and a button
 * that opens more where one does.
 */
const SCREENS: Readonly<
  Record<string, readonly [url: string, shows: string | RegExp, opens?: string]>
> = {
  "/home": ["/home", "AfkBot20"],
  "/bots/$id": [`/bots/${botId(1)}`, "AfkBot1", "Change"],
  "/modes": ["/modes", "Mode 1"],
  "/modes/new": ["/modes/new", "New mode"],
  "/modes/$id": [`/modes/${modeId(1)}`, /Mode 1/],
  "/accounts": ["/accounts", "AfkBot12"],
  "/accounts/link": ["/accounts/link", "Get a code", "Get a code"],
  "/accounts/offline": ["/accounts/offline", "Minecraft name"],
  "/accounts/$id": [`/accounts/${accountId(1)}`, "Who has access", "Delete"],
  "/accounts/$id/link-again": [`/accounts/${accountId(1)}/link-again`, "Link AfkBot1 again"],
  "/server": ["/server", /example\.com/],
  "/profile": ["/profile", "Appearance"],
  "/profile/password": ["/profile/password", "Change password"],
  "/profile/2fa": ["/profile/2fa", /authenticator/],
  "/admin/users": ["/admin/users", "bob"],
  "/admin/users/$id/grants": [`/admin/users/${BOB_ID}/grants`, "AfkBot2"],
  "/admin/invites": ["/admin/invites", "Invites"],
  "/admin/servers": ["/admin/servers", "play.example.com:25565"],
  "/admin/servers/new": ["/admin/servers/new", "Server"],
  "/admin/servers/$id": [`/admin/servers/${settingsId(1)}`, /play\.example\.com/],
  "/admin/agents": ["/admin/agents", "agent-1"],
  "/admin/audit": ["/admin/audit", "Account linked"],
};

/** Why a Java account is refused: every reason but Bedrock's own. */
const REASONS: RefusalReason[] = [
  "not_owned",
  "no_profile",
  "xbox_banned",
  "xbox_no_xbox_profile",
  "xbox_country_unavailable",
  "xbox_adult_verification",
  "xbox_child_account",
  "xbox_other",
  "profile_mismatch",
];

/** Why a Java account's bot isn't placed: every reason but Bedrock's own. */
const WAITS: UnplacedReason[] = [
  "no_server",
  "stopped",
  "owner_disabled",
  "pending",
  "reauth_required",
  "refused",
  "offline_not_allowed",
  "awaiting_agent",
  "agent_too_old",
];

/** A Java account in every state one has. */
const ACCOUNTS: AccountResponse[] = [
  account(1),
  account(2, { kind: "offline" }),
  account(3, { status: "reauth_required" }),
  ...REASONS.map((reason, at) => account(4 + at, { status: "refused", reason })),
];

/** A Java account's bot in every state one waits in, and one online. */
const BOTS: BotResponse[] = [
  ...WAITS.map((why, at) =>
    bot(11 + at, { desired_state: "running", status: { kind: "unplaced", why } }),
  ),
  bot(20, {
    server_address: "play.example.com",
    status: { kind: "reported", state: "online", online_since: "2026-10-15T10:00:00.000Z" },
  }),
];

const HANDLERS: Partial<ApiClient> = {
  accounts: async () => ({ items: ACCOUNTS }),
  accountsAwaitingApproval: async () => ({ items: [account(30, { status: "pending" })] }),
  account: async () => account(1),
  accountGrants: async () => ({ items: [grant("view")] }),
  bots: async () => ({ items: BOTS }),
  bot: async () => bot(1, { server_address: "play.example.com" }),
  botChat: async () => ({ items: [line(1)] }),
  modes: async () => ({ items: [mode(1)] }),
  sessions: async () => ({ items: [] }),
  users: async () => ({ items: [listedUser(BOB_ID, "bob")] }),
  userGrants: async () => ({
    items: [
      {
        account: { id: accountId(2), name: "AfkBot2", edition: "java" },
        owner: { id: BOB_ID, username: "bob" },
        level: "view",
        granted_by: { id: BOB_ID, username: "bob" },
        granted_at: "2026-10-15T10:00:00.000Z",
        dormant: false,
      },
    ],
  }),
  sharedAccounts: async () => ({ items: [account(3)] }),
  invites: async () => ({ items: [] }),
  serverSettings: async () => ({ items: [settings(1, "play.example.com:25565", [["Full"]])] }),
  agents: async () => ({
    items: [
      {
        id: "01900000-0000-7000-8000-000000000301",
        name: "agent-1",
        enabled: true,
        status: "online",
        bots: 1,
        created_at: "2026-10-01T08:00:00.000Z",
      },
    ],
  }),
  audit: async () => ({
    items: [entry(1, { action: "account.link", actor: BOB_ID })],
    unreadable: [],
  }),
  openVerificationLink: async () => {},
};

/** Every way a Java link stands or ends. */
const ENDS: LinkFlowResponse[] = [
  { status: "waiting" },
  { status: "finishing" },
  { status: "linked", account_id: accountId(2), name: "AfkBot2" },
  { status: "declined" },
  { status: "expired" },
  { status: "failed" },
  { status: "taken" },
  { status: "over_quota" },
  { status: "refused" },
  ...REASONS.map((reason) => ({ status: "refused" as const, reason })),
];

/** Every refusal of a new link and of a link again. */
const REFUSALS = (
  [
    [403, "forbidden"],
    [404, "not_found"],
    [409, "conflict"],
    [429, "rate_limited"],
    [500, "internal"],
    [503, "busy"],
  ] as const
).flatMap(([status, code]) =>
  ["/accounts/link", `/accounts/${accountId(1)}/link-again`].map(
    (url) => [status, url, code] as const,
  ),
);

const VIEWERS: [string, MeResponse][] = [
  ["a Member", me("member")],
  ["an Admin while the host doesn't allow it", me("admin")],
  ["the Owner while the host doesn't allow it", me("owner")],
];

/** Everything the page holds: its texts, its labels, its values and what only a screen reader reads. */
function page(): string {
  return document.documentElement.outerHTML;
}

/**
 * What the screen tells how a link stands (`status`), or why it can't start (`alert`): that line alone,
 * never the notice about Microsoft's page, an alert too, which stands there before any press.
 */
function told(role: "status" | "alert"): string {
  const line = role === "status" ? "main [role=status]" : "main p[role=alert]";
  return document.querySelector(line)?.textContent ?? "";
}

/** Goes to `url`, as a link there would. */
async function goTo(app: Awaited<ReturnType<typeof signedIn>>, url: string) {
  await act(async () => app.runtime.router.history.push(url));
}

describe("that there are Bedrock accounts", () => {
  afterEach(cleanup);

  it("is checked on every screen the app has", async () => {
    const app = await signedIn(HANDLERS);

    const routes = Object.keys(app.runtime.router.routesByPath).filter(
      (path) => !SIGNED_OUT.includes(path) && path !== "/admin",
    );
    expect(Object.keys(SCREENS).sort()).toEqual(routes.sort());
  });

  describe.each(VIEWERS)("is told nowhere to %s", (_who, user) => {
    const own = Object.entries(SCREENS).filter(
      ([path]) => user.role !== "member" || !path.startsWith("/admin"),
    );

    const pressAll = { timeout: PRESSES_MS };
    it.each(own)("on %s, nor by what a press opens there", pressAll, async (_path, row) => {
      const [url, shows, opens] = row;
      const app = await signedIn(HANDLERS, { user });
      const pressed: string[] = [];
      await goTo(app, url);

      await waitFor(() => expect(screen.queryAllByText(shows).length).toBeGreaterThan(0));
      expect(app.path()).toBe(url);
      expect(page()).not.toMatch(GIVES_IT_AWAY);

      // One after the other, as somebody who tries them all: a form, a question or a refusal opens.
      for (const button of within(screen.getByRole("main")).queryAllByRole("button")) {
        if (!button.isConnected || button.hasAttribute("disabled")) {
          continue;
        }
        await app.user.click(button);
        pressed.push(button.textContent ?? "");
        expect(page()).not.toMatch(GIVES_IT_AWAY);
      }
      expect(pressed).toEqual(expect.arrayContaining(opens === undefined ? [] : [opens]));
    });

    it.each(BOTS.map((shown) => [shown.status.why ?? "online", shown] as const))(
      "on the page of a bot: %s",
      async (_state, shown) => {
        const app = await signedIn({ ...HANDLERS, bot: async () => shown }, { user });
        await goTo(app, `/bots/${shown.id}`);

        await screen.findByRole("heading", { name: shown.account.name, level: 1 });
        expect(page()).not.toMatch(GIVES_IT_AWAY);
      },
    );

    it.each([...ACCOUNTS, account(30, { status: "pending" })])(
      "on the page of an account: $status ($reason)",
      async (shown) => {
        const app = await signedIn({ ...HANDLERS, account: async () => shown }, { user });
        await goTo(app, `/accounts/${shown.id}`);

        await screen.findByRole("heading", { name: shown.name, level: 1 });
        expect(page()).not.toMatch(GIVES_IT_AWAY);
      },
    );

    it.each(ENDS)("by a link that ends $status ($reason)", async (ended) => {
      const app = await signedIn(
        { ...HANDLERS, startLink: async () => STARTED, linkStatus: async () => ended },
        { user },
      );
      await goTo(app, "/accounts/link");

      await app.user.click(await screen.findByRole("button", { name: "Get a code" }));

      await waitFor(() => expect(told("status")).not.toBe(""));
      expect(page()).not.toMatch(GIVES_IT_AWAY);
    });

    it.each(REFUSALS)("by a link refused with %i, at %s", async (status, url, code) => {
      const refuse = async () => {
        throw refusal(status, code);
      };
      const app = await signedIn(
        { ...HANDLERS, startLink: refuse, relinkAccount: refuse },
        { user },
      );
      await goTo(app, url);

      await app.user.click(await screen.findByRole("button", { name: "Get a code" }));

      await waitFor(() => expect(told("alert")).not.toBe(""));
      expect(page()).not.toMatch(GIVES_IT_AWAY);
    });
  });
});
