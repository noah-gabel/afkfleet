// Linking a Bedrock account (P18.56, ADR-0074): the choice only for who `/me` says may link one,
// Java first, and what each way a link can end says to the one who linked it.
import { screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { ApiClient } from "../../api/ApiClient";
import type { AccountResponse } from "../../generated/AccountResponse";
import type { Edition } from "../../generated/Edition";
import type { LinkFlowResponse } from "../../generated/LinkFlowResponse";
import type { MeResponse } from "../../generated/MeResponse";
import type { RefusalReason } from "../../generated/RefusalReason";
import {
  accountId,
  BEDROCK_NAME,
  bedrockAccount,
  LINKS_BEDROCK,
  linked,
  STARTED,
  USER_CODE,
  WAITING,
} from "../../test/accounts";
import { deferred, me } from "../../test/fixtures";
import { fakeTime } from "../../test/renderApp";
import { limited } from "../../test/retryWait";
import { atAccount, atScreen } from "../../test/signedIn";
import { cacheText, refusal } from "../../test/signIn";
import {
  beforeMicrosoft,
  LINK_INTRO,
  LINK_WARNING,
  START_LIMITED,
  START_OVER_QUOTA,
  START_PENDING,
} from "./texts";

const BEDROCK_INTRO =
  "Get a code, enter it on Microsoft's page, and sign in with the account you play Minecraft Bedrock with.";
/** What has to stand over every button that leads to Microsoft's page, for a Bedrock account. */
const BEFORE =
  'Microsoft will show "Minecraft for Android". That\'s expected, because afkfleet signs in the way the game does. Only enter a code that your own afkfleet shows you.';
const NOT_YET =
  "No bot can play on a Bedrock account yet. That comes with a later version of afkfleet.";
const ONLY_WHERE_ALLOWED = "A Bedrock account is only for servers that allow bots.";
const SAME_PLAYER =
  "On some servers your Java bot and your Bedrock bot may be the same player, so only one of them can be online there.";

function calls(app: { fake: { calls: { method: string }[] } }, method: string): number {
  return app.fake.calls.filter((call) => call.method === method).length;
}

const BOTH_EDITIONS: Partial<ApiClient> = {
  startLink: async () => STARTED,
  startBedrockLink: async () => STARTED,
  openVerificationLink: async () => {},
  linkStatus: async () => WAITING,
};

/** The link screen as `user`, over `handlers`. */
async function linkScreen(handlers: Partial<ApiClient> = {}, user: MeResponse = LINKS_BEDROCK) {
  const time = fakeTime();
  const app = await atScreen(
    "/accounts/link",
    { ...BOTH_EDITIONS, ...handlers },
    { user, advanceTimers: time.advanceTimers },
  );
  await screen.findByRole("heading", { name: "Link a Microsoft account", level: 1 });
  return { app, time };
}

/** The screen that links `shown` again, as `user`. */
async function linkAgain(
  shown: AccountResponse,
  handlers: Partial<ApiClient> = {},
  user: MeResponse = LINKS_BEDROCK,
) {
  const time = fakeTime();
  const app = await atAccount(
    shown.id,
    {
      ...BOTH_EDITIONS,
      account: async () => shown,
      relinkAccount: async () => STARTED,
      ...handlers,
    },
    { again: true, user, advanceTimers: time.advanceTimers },
  );
  await screen.findByRole("heading", { name: `Link ${shown.name} again`, level: 1 });
  return { app, time };
}

/** Chooses Bedrock and asks for a code. */
async function getBedrockCode(app: Awaited<ReturnType<typeof linkScreen>>["app"]) {
  await app.user.click(screen.getByRole("radio", { name: "Bedrock" }));
  await app.user.click(screen.getByRole("button", { name: "Get a code" }));
}

describe("linking a Bedrock account", () => {
  afterEach(() => {
    vi.useRealTimers();
  });

  describe("the choice", () => {
    it("has Java first and chosen, so that who doesn't look links a Java account", async () => {
      const { app } = await linkScreen();

      const choices = screen.getAllByRole("radio") as HTMLInputElement[];
      expect(screen.getByRole("group", { name: "Edition" })).toBeDefined();
      expect(choices.map((one) => [one.labels?.[0]?.textContent, one.checked])).toEqual([
        ["Java", true],
        ["Bedrock", false],
      ]);
      expect(screen.getByText(LINK_INTRO)).toBeDefined();
      await app.user.click(screen.getByRole("button", { name: "Get a code" }));

      expect(await screen.findByText(USER_CODE)).toBeDefined();
      expect(calls(app, "startLink")).toBe(1);
      expect(calls(app, "startBedrockLink")).toBe(0);
    });

    it.each<[string, MeResponse]>([
      ["a Member", me("member")],
      ["an Admin whose host doesn't allow it", me("admin")],
      ["the Owner whose host doesn't allow it", me("owner")],
    ])("isn't there for %s, whose screen is today's", async (_who, user) => {
      const { app } = await linkScreen({}, user);

      expect(screen.queryAllByRole("radio")).toEqual([]);
      expect(screen.getByText(LINK_INTRO)).toBeDefined();
      expect(document.body.innerHTML).not.toMatch(/bedrock|android/i);
      await app.user.click(screen.getByRole("button", { name: "Get a code" }));

      expect(await screen.findByText(USER_CODE)).toBeDefined();
      expect(calls(app, "startLink")).toBe(1);
      expect(calls(app, "startBedrockLink")).toBe(0);
    });

    it("starts a Bedrock link through its own call, under the same warning", async () => {
      const { app } = await linkScreen();
      await app.user.click(screen.getByRole("radio", { name: "Bedrock" }));

      expect(screen.getByText(BEDROCK_INTRO)).toBeDefined();
      expect(screen.queryByText(LINK_INTRO)).toBeNull();
      expect(screen.getByText(LINK_WARNING)).toBeDefined();
      expect(screen.getByText(BEFORE)).toBeDefined();
      await app.user.click(screen.getByRole("button", { name: "Get a code" }));

      expect(await screen.findByText(USER_CODE)).toBeDefined();
      expect(screen.getByText(BEDROCK_INTRO)).toBeDefined();
      expect(screen.getByText(BEFORE)).toBeDefined();
      expect(calls(app, "startBedrockLink")).toBe(1);
      expect(calls(app, "startLink")).toBe(0);
      expect(cacheText(app)).not.toContain(USER_CODE);
    });

    it("names the app that Microsoft will show for the edition that's chosen", async () => {
      const { app } = await linkScreen();

      expect(screen.getByText(beforeMicrosoft("java"))).toBeDefined();
      expect(screen.queryByText(BEFORE)).toBeNull();
      await app.user.click(screen.getByRole("radio", { name: "Bedrock" }));

      expect(screen.getByText(BEFORE)).toBeDefined();
      expect(screen.queryByText(beforeMicrosoft("java"))).toBeNull();
    });

    it("says before the press that no bot can play on one yet, what it's for and who it may be", async () => {
      await linkScreen();

      const bedrock = screen.getByRole("radio", { name: "Bedrock" });
      const hint = document.getElementById(bedrock.getAttribute("aria-describedby") ?? "");
      expect(hint?.textContent).toBe(`${NOT_YET} ${ONLY_WHERE_ALLOWED} ${SAME_PLAYER}`);
    });

    it("keeps the edition for a new code, and never starts a Java link in its place", async () => {
      let user = LINKS_BEDROCK;
      const { app } = await linkScreen({
        me: async () => user,
        linkStatus: async () => ({ status: "expired" }),
      });
      await getBedrockCode(app);
      const again = await screen.findByRole("button", { name: "Get a new code" });
      // Meanwhile the host stops allowing it.
      user = me("admin");
      await app.runtime.queryClient.invalidateQueries({ queryKey: ["me"] });

      await app.user.click(again);

      await waitFor(() => expect(calls(app, "startBedrockLink")).toBe(2));
      expect(calls(app, "startLink")).toBe(0);
    });
  });

  describe("a refused start", () => {
    it("says that Bedrock isn't allowed any more, and takes the choice away", async () => {
      let user = LINKS_BEDROCK;
      const { app } = await linkScreen({
        me: async () => user,
        startBedrockLink: async () => {
          user = me("admin");
          throw refusal(404, "not_found");
        },
      });

      await getBedrockCode(app);

      expect(await screen.findByText("Bedrock accounts not allowed.")).toBeDefined();
      await waitFor(() => expect(screen.queryAllByRole("radio")).toEqual([]));
      expect(screen.getByText(LINK_INTRO)).toBeDefined();
    });

    it.each<[string, Error, string]>([
      ["409", refusal(409, "conflict"), START_OVER_QUOTA],
      ["429", limited(3), START_LIMITED],
    ])("says a %s as for Java, with Bedrock still chosen", async (_case, error, text) => {
      const { app } = await linkScreen({
        startBedrockLink: async () => {
          throw error;
        },
      });

      await getBedrockCode(app);

      expect(await screen.findByText(text, { exact: false })).toBeDefined();
      const bedrock = screen.getByRole("radio", { name: "Bedrock" }) as HTMLInputElement;
      expect(bedrock.checked).toBe(true);
    });
  });

  /** Each way a link ends, with what its line says and whether a new code is offered. */
  const ENDS: [LinkFlowResponse, string, boolean][] = [
    [{ status: "declined" }, "Sign-in declined at Microsoft.", true],
    [{ status: "expired" }, "Code expired.", true],
    [{ status: "failed" }, "Link failed. The server's log says why.", true],
    [{ status: "taken" }, "This Minecraft account is already linked.", false],
    [{ status: "over_quota" }, START_OVER_QUOTA, false],
    [{ status: "refused" }, "Refused. Try another account.", true],
    [
      { status: "refused", reason: "no_bedrock_player" },
      "Open Minecraft Bedrock once with this account, then try again.",
      true,
    ],
    [
      { status: "refused", reason: "bedrock_banned" },
      "Banned from Minecraft Bedrock. Link it again once the ban is over.",
      true,
    ],
    [
      { status: "refused", reason: "xbox_no_xbox_profile" },
      "No Xbox profile yet. Sign in at xbox.com once, then link it again.",
      true,
    ],
    [
      { status: "refused", reason: "xbox_banned" },
      "Xbox banned this account. Link it again once the ban is over.",
      true,
    ],
    [
      { status: "refused", reason: "xbox_country_unavailable" },
      "Xbox Live isn't available in this account's country. Try another account.",
      true,
    ],
    [
      { status: "refused", reason: "xbox_adult_verification" },
      "Xbox needs this account's age verified first. Then link it again.",
      true,
    ],
    [
      { status: "refused", reason: "xbox_child_account" },
      "A child's account. An adult must add it to a Microsoft family first. Then link it again.",
      true,
    ],
    [
      { status: "refused", reason: "xbox_other" },
      "Xbox refused this account. Try another account.",
      true,
    ],
    [
      { status: "refused", reason: "brand_new" as RefusalReason },
      "Refused (brand_new). Try another account.",
      true,
    ],
  ];

  it.each(ENDS)("that ends %o says so, with what to do next", async (ended, text, retry) => {
    const { app } = await linkScreen({ linkStatus: async () => ended });

    await getBedrockCode(app);

    expect(await screen.findByText(text, { selector: "p" })).toBeDefined();
    expect(screen.queryByText(USER_CODE)).toBeNull();
    expect(screen.queryAllByRole("button", { name: "Get a new code" })).toHaveLength(retry ? 1 : 0);
  });

  it("names the account it linked", async () => {
    const { app } = await linkScreen({
      linkStatus: async () => ({
        ...linked(5, "active"),
        name: BEDROCK_NAME,
        edition: "bedrock",
      }),
    });

    await getBedrockCode(app);

    expect(await screen.findByText(`${BEDROCK_NAME} is now connected to afkfleet`)).toBeDefined();
    expect(screen.getByText("Edition: Bedrock")).toBeDefined();
    expect(document.querySelector("[data-slot=drawn-head]")).not.toBeNull();
  });

  it("doesn't promise a bot to an account that waits for its approval", async () => {
    const { app } = await linkScreen({
      linkStatus: async () => ({
        ...linked(5, "pending"),
        name: BEDROCK_NAME,
        edition: "bedrock",
      }),
    });

    await getBedrockCode(app);

    expect(await screen.findByText(`${BEDROCK_NAME} is now connected to afkfleet`)).toBeDefined();
    expect(screen.getByText("Waits for an Admin's or the Owner's approval.")).toBeDefined();
  });

  describe("again", () => {
    it("goes through the account's own call, without a choice", async () => {
      const { app } = await linkAgain(bedrockAccount(1), {
        linkStatus: async () => ({
          ...linked(1, "active"),
          name: BEDROCK_NAME,
          edition: "bedrock",
        }),
      });

      expect(screen.queryAllByRole("radio")).toEqual([]);
      expect(await screen.findByText(BEFORE)).toBeDefined();
      await app.user.click(screen.getByRole("button", { name: "Get a code" }));

      expect(await screen.findByText(`${BEDROCK_NAME} is now connected to afkfleet`)).toBeDefined();
      expect(screen.getByText("Edition: Bedrock")).toBeDefined();
      expect(calls(app, "relinkAccount")).toBe(1);
      expect(calls(app, "startBedrockLink")).toBe(0);
    });

    it("names no app at Microsoft until the account is read, and never the wrong one", async () => {
      const read = deferred<AccountResponse>();
      const time = fakeTime();
      await atAccount(
        accountId(1),
        { account: () => read.promise },
        { again: true, advanceTimers: time.advanceTimers, user: LINKS_BEDROCK },
      );

      expect(await screen.findByText(beforeMicrosoft(undefined))).toBeDefined();
      expect(screen.queryByText(BEFORE)).toBeNull();
      read.resolve(bedrockAccount(1));

      expect(await screen.findByText(BEFORE)).toBeDefined();
    });

    it.each<[RefusalReason, string]>([
      [
        "profile_mismatch",
        `Sign-in belongs to another profile than ${BEDROCK_NAME}. Nothing changed.`,
      ],
      ["no_bedrock_player", "Open Minecraft Bedrock once with this account, then try again."],
      ["bedrock_banned", "Banned from Minecraft Bedrock. Link it again once the ban is over."],
      ["xbox_other", "Xbox refused this account."],
    ])("that ends refused with %s never asks for another account", async (reason, text) => {
      const { app } = await linkAgain(bedrockAccount(1), {
        linkStatus: async () => ({ status: "refused", reason }),
      });

      await app.user.click(screen.getByRole("button", { name: "Get a code" }));

      expect(await screen.findByText(text, { selector: "p" })).toBeDefined();
    });

    it.each<[string, MeResponse, string]>([
      ["a Member", me("member"), "Only an Admin or the Owner can link a Bedrock account."],
      ["the Owner while it's off", me("owner"), "Bedrock accounts not allowed."],
    ])("is refused before the press for %s", async (_who, user, text) => {
      await linkAgain(bedrockAccount(1), {}, user);

      expect(await screen.findByText(text)).toBeDefined();
      expect(screen.queryByRole("button", { name: "Get a code" })).toBeNull();
      expect(screen.getByRole("link", { name: "Back to accounts" })).toBeDefined();
    });

    it.each<[string, Error, Partial<AccountResponse>, string]>([
      [
        "403",
        refusal(403, "forbidden"),
        {},
        "Only an Admin or the Owner can link a Bedrock account.",
      ],
      ["409", refusal(409, "conflict"), {}, "Bedrock accounts not allowed."],
      ["409 while it's pending", refusal(409, "conflict"), { status: "pending" }, START_PENDING],
    ])("reads right when the server refuses it with %s", async (_case, error, changes, text) => {
      const { app } = await linkAgain(bedrockAccount(1, changes), {
        relinkAccount: async () => {
          throw error;
        },
      });

      await app.user.click(screen.getByRole("button", { name: "Get a code" }));

      expect(await screen.findByText(text)).toBeDefined();
    });

    it("stays today's for a Java account and for an edition this version doesn't know", async () => {
      await linkAgain(
        bedrockAccount(1, { id: accountId(1), edition: "console" as Edition }),
        {},
        me("member"),
      );

      expect(screen.getByRole("button", { name: "Get a code" })).toBeDefined();
      expect(document.body.innerHTML).not.toMatch(/bedrock|android/i);
    });
  });
});
