// The account screens' mirror of `authorize()` against fleet-core's own authorization
// matrix: the snapshot its tests write, read through test/authzMatrix.ts as the admin and bot
// screens' tests read it, so a rule change on the server fails this test until
// permissions.ts follows.
import { describe, expect, it } from "vitest";

import type { AccountKind } from "../../generated/AccountKind";
import type { AccountStatus } from "../../generated/AccountStatus";
import type { Edition } from "../../generated/Edition";
import type { GrantLevel } from "../../generated/GrantLevel";
import { LINKS_BEDROCK } from "../../test/accounts";
import { checkGrantTable } from "../../test/authzMatrix";
import { me } from "../../test/fixtures";
import { accountActions, manages } from "./permissions";

/** A Java account of Microsoft's in `status`, which the viewer sees at `level`. */
function microsoft(level: GrantLevel, status: AccountStatus = "active") {
  return {
    kind: "microsoft" as AccountKind,
    edition: "java" as Edition,
    status,
    level,
    leavable: false,
  };
}

/** What a viewer without anything of their own may do with `account`. */
function actions(account: Parameters<typeof accountActions>[0]) {
  return accountActions(account, me());
}

describe("account permissions", () => {
  it("offers sharing exactly where the server lets the viewer manage and give grants", () => {
    checkGrantTable("### ManageGrants", (level) => actions(microsoft(level)).access);
    checkGrantTable("### ManageGrants", (level) => actions(microsoft(level)).share);
    for (const level of ["view", "control", "manage"]) {
      checkGrantTable(`### Grant ${level} to another user`, manages);
    }
  });

  it("offers linking again and deleting exactly where the server allows them", () => {
    checkGrantTable("### RelinkAccount", (level) => actions(microsoft(level)).linkAgain);
    checkGrantTable("### DeleteAccount", (level) => actions(microsoft(level)).delete);
  });

  it("offers linking again only for a Microsoft account that isn't waiting for approval", () => {
    const again = (kind: AccountKind, status: AccountStatus) =>
      actions({ ...microsoft("manage", status), kind }).linkAgain;

    expect(again("microsoft", "active")).toBe(true);
    expect(again("microsoft", "reauth_required")).toBe(true);
    expect(again("microsoft", "refused")).toBe(true);
    expect(again("microsoft", "pending")).toBe(false);
    expect(again("offline", "active")).toBe(false);
    expect(again("microsoft", "brand_new" as AccountStatus)).toBe(false);
  });

  it("offers a Bedrock account to nobody new, and linking it again only to who may link one", () => {
    const bedrock = { ...microsoft("manage"), edition: "bedrock" as Edition };

    for (const user of [LINKS_BEDROCK, me("owner"), me("member"), undefined]) {
      expect(accountActions(bedrock, user)).toEqual({
        access: true,
        share: false,
        linkAgain: user === LINKS_BEDROCK,
        delete: true,
        leave: false,
      });
    }
    expect(accountActions({ ...bedrock, level: "control" }, LINKS_BEDROCK).linkAgain).toBe(false);
  });

  it("treats an edition it doesn't know as today's accounts, for the server to decide", () => {
    const unknown = { ...microsoft("manage"), edition: "console" as Edition };

    expect(actions(unknown)).toEqual(actions(microsoft("manage")));
  });

  it("offers leaving exactly as the server says, whatever the level (U83)", () => {
    // The server's own test walks the matrix's `### LeaveAccount` (`leavable_follows_every_cell_
    // of_the_matrix`, R172); here the app must only pass its answer on.
    for (const level of ["view", "control", "manage"] as const) {
      expect(actions({ ...microsoft(level), leavable: true }).leave).toBe(true);
      expect(actions({ ...microsoft(level), leavable: false }).leave).toBe(false);
    }
  });

  it("gives an unknown level nothing", () => {
    const unknown = "owner" as GrantLevel;

    expect(manages(unknown)).toBe(false);
    expect(actions(microsoft(unknown))).toEqual({
      access: false,
      share: false,
      linkAgain: false,
      delete: false,
      leave: false,
    });
  });
});
