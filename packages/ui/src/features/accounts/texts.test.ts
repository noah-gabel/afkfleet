import { describe, expect, it } from "vitest";

import type { AccountKind } from "../../generated/AccountKind";
import type { AccountStatus } from "../../generated/AccountStatus";
import type { Edition } from "../../generated/Edition";
import type { GrantLevel } from "../../generated/GrantLevel";
import type { RefusalReason } from "../../generated/RefusalReason";
import {
  accessLabel,
  accountLine,
  badgeNumber,
  beforeMicrosoft,
  kindLabel,
  LINK_WARNING,
  reasonText,
  statusLabel,
} from "./texts";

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
  "no_bedrock_player",
  "bedrock_banned",
];

describe("the account texts", () => {
  it("show a value a newer server sends as it came", () => {
    expect(kindLabel("bedrock" as AccountKind)).toBe("bedrock");
    expect(statusLabel("suspended" as AccountStatus)).toBe("suspended");
    expect(accessLabel("own" as GrantLevel)).toBe("own");
    expect(reasonText("xbox_new" as RefusalReason, "AfkBot1")).toBe("Refused (xbox_new).");
  });

  it("give every refusal reason a text of its own", () => {
    const texts = new Set(REASONS.map((reason) => reasonText(reason, "AfkBot1")));

    expect(texts.size).toBe(REASONS.length);
    expect(reasonText("profile_mismatch", "AfkBot1")).toContain("AfkBot1");
  });

  it("say a Bedrock account's refusals in the decided words (ADR-0072, L3)", () => {
    expect(reasonText("no_bedrock_player", "Afk Bot#1234")).toBe(
      "Open Minecraft Bedrock once with this account, then try again.",
    );
    expect(reasonText("bedrock_banned", "Afk Bot#1234")).toBe("Banned from Minecraft Bedrock.");
  });

  it("stop the badge at 99+", () => {
    expect(badgeNumber(1)).toBe("1");
    expect(badgeNumber(99)).toBe("99");
    expect(badgeNumber(100)).toBe("99+");
  });

  it("warn on the link screen in the user's own words (ADR-0018)", () => {
    expect(LINK_WARNING).toBe(
      "Never enter a code someone sent you, it would hand them your Minecraft account.",
    );
  });

  it.each([
    ["java", "Microsoft will show an official Minecraft app, not afkfleet."],
    ["bedrock", 'Microsoft will show "Minecraft for Android".'],
    ["console" as Edition, "Microsoft will show an official Minecraft app, not afkfleet."],
    [undefined, "Microsoft will show an official Minecraft app, not afkfleet."],
  ] as const)("say what Microsoft's page will show for %s", (edition, first) => {
    expect(beforeMicrosoft(edition)).toBe(
      `${first} That's expected, because afkfleet signs in the way the game does. Only enter a code that your own afkfleet shows you.`,
    );
  });
});

describe("an account's status line (U106)", () => {
  it.each([
    ["active", "Active", "success"],
    ["pending", "Waiting for approval", "warning"],
    ["reauth_required", "Needs sign-in", "warning"],
    ["refused", "Refused", "destructive"],
  ] as const)("%s reads %s, in %s", (status, text, tone) => {
    expect(accountLine(status)).toEqual({ text, tone });
  });

  it("shows a status this version doesn't know as it came, neutral", () => {
    expect(accountLine("frozen" as AccountStatus)).toEqual({ text: "frozen", tone: "neutral" });
  });
});
