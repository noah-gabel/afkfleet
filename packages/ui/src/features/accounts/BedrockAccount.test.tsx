// A Bedrock account on its screen and its card (P18.56, ADR-0074): "Link again" only for who may link
// one, nobody new to share it with, and what it says once it stopped.
import { cleanup, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import type { ApiClient } from "../../api/ApiClient";
import type { AccountResponse } from "../../generated/AccountResponse";
import type { GrantResponse } from "../../generated/GrantResponse";
import type { MeResponse } from "../../generated/MeResponse";
import type { RefusalReason } from "../../generated/RefusalReason";
import {
  account,
  BEDROCK_NAME,
  BOB_ID,
  bedrockAccount,
  grant,
  LINKS_BEDROCK,
} from "../../test/accounts";
import { me } from "../../test/fixtures";
import { atAccount, atScreen } from "../../test/signedIn";
import { refusal } from "../../test/signIn";

const ADMINS_ONLY = "Only an Admin or the Owner can link a Bedrock account.";
const OFF = "Bedrock accounts not allowed.";
const NOT_SHARED = "Bedrock accounts can't be shared.";

/** The screen of `shown`, as `user`. */
async function accountScreen(
  shown: AccountResponse,
  user: MeResponse = LINKS_BEDROCK,
  grants: GrantResponse[] = [],
  handlers: Partial<ApiClient> = {},
) {
  const app = await atAccount(
    shown.id,
    { account: async () => shown, accountGrants: async () => ({ items: grants }), ...handlers },
    { user },
  );
  await screen.findByRole("heading", { name: shown.name, level: 1 });
  return app;
}

/** Who sees a Bedrock account they may not link: nobody else ever has one. */
const MAY_NOT: [string, MeResponse, string][] = [
  ["a Member, an Admin before", me("member"), ADMINS_ONLY],
  ["an Admin while it's off", me("admin"), OFF],
  ["the Owner while it's off", me("owner"), OFF],
];

describe("a Bedrock account", () => {
  describe("linked again", () => {
    it("is offered to who may link one", async () => {
      const app = await accountScreen(bedrockAccount(1));

      await app.user.click(screen.getByRole("link", { name: "Link again" }));

      expect(app.path()).toBe(`/accounts/${bedrockAccount(1).id}/link-again`);
    });

    it.each(MAY_NOT)("isn't offered to %s, on its screen", async (_who, user, text) => {
      await accountScreen(bedrockAccount(1, { status: "reauth_required" }), user);

      expect(screen.queryByRole("link", { name: "Link again" })).toBeNull();
      expect(screen.getByText(`Microsoft no longer accepts its sign-in. ${text}`)).toBeDefined();
    });

    it.each(MAY_NOT)("isn't offered to %s, on its card", async (_who, user, text) => {
      const shown = bedrockAccount(1, { status: "refused", reason: "no_bedrock_player" });
      await atScreen("/accounts", { accounts: async () => ({ items: [shown] }) }, { user });

      expect(
        await screen.findByText(
          `Open Minecraft Bedrock once with this account, then try again. ${text}`,
        ),
      ).toBeDefined();
      expect(screen.queryByRole("link", { name: "Link again" })).toBeNull();
    });

    it("isn't offered for an active one either", async () => {
      await accountScreen(bedrockAccount(1), me("admin"));

      expect(screen.queryByRole("link", { name: "Link again" })).toBeNull();
    });
  });

  describe("that stopped", () => {
    it.each<[RefusalReason, string]>([
      ["no_bedrock_player", "Open Minecraft Bedrock once with this account, then try again."],
      ["bedrock_banned", "Banned from Minecraft Bedrock. Link it again once the ban is over."],
      [
        "profile_mismatch",
        `Its sign-in belongs to another profile than ${BEDROCK_NAME}. Link it again.`,
      ],
      [
        "xbox_no_xbox_profile",
        "No Xbox profile yet. Sign in at xbox.com once, then link it again.",
      ],
      ["xbox_banned", "Xbox banned this account. Link it again once the ban is over."],
      [
        "xbox_child_account",
        "A child's account. An adult must add it to a Microsoft family first. Then link it again.",
      ],
      ["xbox_other", "Xbox refused this account. Link it again."],
    ])("for %s says what to do next", async (reason, text) => {
      await accountScreen(bedrockAccount(1, { status: "refused", reason }));

      expect(screen.getByText(text)).toBeDefined();
      expect(screen.getAllByRole("link", { name: "Link again" })).toHaveLength(1);
    });

    it("because Microsoft no longer accepts it is linked again", async () => {
      await accountScreen(bedrockAccount(1, { status: "reauth_required" }));

      expect(
        screen.getByText("Microsoft no longer accepts its sign-in. Link it again."),
      ).toBeDefined();
    });
  });

  it("says on its screen what it's for; a Java one says nothing of it", async () => {
    const sentence = "A Bedrock account is only for servers that allow bots.";
    await accountScreen(bedrockAccount(1));
    expect(screen.getByText(sentence)).toBeDefined();
    cleanup();

    await accountScreen(account(1));
    expect(screen.queryByText(sentence)).toBeNull();
  });

  it("waits for its approval without the promise of a bot", async () => {
    await accountScreen(bedrockAccount(1, { status: "pending" }));

    expect(screen.getByText("Waits for an Admin's or the Owner's approval.")).toBeDefined();
  });

  it("is approved knowing that no bot can play on it yet", async () => {
    const waiting = bedrockAccount(1, {
      status: "pending",
      owner: { id: BOB_ID, username: "bob" },
    });
    const app = await accountScreen(waiting, me("owner"), [], {
      accountsAwaitingApproval: async () => ({ items: [waiting] }),
    });

    await app.user.click(await screen.findByRole("button", { name: `Approve ${BEDROCK_NAME}` }));

    expect(
      screen.getByText(
        `Approve ${BEDROCK_NAME}, linked by bob? No bot can play on a Bedrock account yet. That comes with a later version of afkfleet.`,
      ),
    ).toBeDefined();
  });

  describe("and who has access", () => {
    it("has nobody new to share it with, whoever looks", async () => {
      for (const user of [LINKS_BEDROCK, me("owner"), me("member")]) {
        await accountScreen(bedrockAccount(1), user);

        const access = screen.getByRole("region", { name: "Who has access" });
        expect(await within(access).findByText("Nobody else has access.")).toBeDefined();
        expect(within(access).getByText(NOT_SHARED)).toBeDefined();
        expect(screen.queryByRole("button", { name: "Share" })).toBeNull();
        expect(screen.queryByLabelText("Username")).toBeNull();
        cleanup();
      }
    });

    it("lets a grant there is be lowered and taken away, never raised", async () => {
      const app = await accountScreen(bedrockAccount(1), LINKS_BEDROCK, [grant("control")], {
        changeGrant: async (_id, _user, request) => grant(request.level),
        revokeGrant: async () => {},
      });
      const level = (await screen.findByLabelText("Access of bob")) as HTMLSelectElement;

      expect([...level.options].map((option) => option.value)).toEqual(["view", "control"]);
      await app.user.selectOptions(level, "view");
      expect(await screen.findByText("bob now has View.")).toBeDefined();
      await app.user.click(screen.getByRole("button", { name: "Revoke bob's access" }));
      await app.user.click(screen.getByRole("button", { name: "Revoke" }));
      expect(await screen.findByText("bob no longer has access.")).toBeDefined();
      expect(app.fake.calls.find((call) => call.method === "revokeGrant")?.args).toEqual([
        bedrockAccount(1).id,
        BOB_ID,
      ]);
    });

    it("reads right when the server refuses a change", async () => {
      const app = await accountScreen(bedrockAccount(1), LINKS_BEDROCK, [grant("control")], {
        changeGrant: async () => {
          throw refusal(409, "conflict");
        },
      });

      await app.user.selectOptions(await screen.findByLabelText("Access of bob"), "view");

      const row = await screen.findByRole("alert");
      expect(row.textContent).toBe(NOT_SHARED);
    });
  });

  it.each<[string, MeResponse, string]>([
    ["who may link one", LINKS_BEDROCK, "You can link it again later."],
    ["a Member", me("member"), "You can't link it again yourself."],
    ["an Admin while it's off", me("admin"), "You can't link it again yourself."],
  ])("asks before it's deleted, and doesn't promise %s too much", async (_who, user, promise) => {
    const app = await accountScreen(bedrockAccount(1), user);

    await app.user.click(screen.getByRole("button", { name: "Delete" }));

    expect(
      screen.getByText(
        `Delete ${BEDROCK_NAME}? Its stored sign-in and every grant go with it. ${promise}`,
      ),
    ).toBeDefined();
  });
});
