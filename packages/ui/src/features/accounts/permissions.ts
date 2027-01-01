// The account screens' mirror of `authorize()` (Plan.md P9.8, ADR-0010, ADR-0018): only what
// the server would allow is offered. Every account write but a review needs Manage, which the
// server reports as the viewer's own `level` (their grant or their implicit Manage, whichever
// is higher), so the screens decide from it. Who may review a pending link depends on its
// owner's role, which a viewer may not see: the screens offer Approve and Refuse only for the
// links `accountsAwaitingApproval` lists. The test reads fleet-core's authorization matrix
// itself, so a rule change on the server fails it until this file follows.
//
// Leaving is the server's to say, per account (`leavable`; ADR-0020, U83): Manage may be a grant or
// what a role or ownership gives, and the level can't tell them apart, so nothing here copies
// `implicit_manage`.
//
// A Bedrock account (ADR-0074) is linked by an Admin or the Owner while the host allows it, which
// `/me` says as `may_link_bedrock`, and given to nobody new: both hold whatever the level.
import type { AccountResponse } from "../../generated/AccountResponse";
import type { GrantLevel } from "../../generated/GrantLevel";
import type { MeResponse } from "../../generated/MeResponse";

/** What a viewer may do with an account. */
export interface AccountActions {
  /** See who else has access, lower it and take it away. */
  readonly access: boolean;
  /** Give somebody access, or more of it: never for a Bedrock account. */
  readonly share: boolean;
  /** Link it again: a Microsoft account that isn't waiting for approval. */
  readonly linkAgain: boolean;
  /** Delete it. */
  readonly delete: boolean;
  /** Give up their own grant on it. */
  readonly leave: boolean;
}

/** Whether `level` is Manage; an unknown level is not. */
export function manages(level: GrantLevel): boolean {
  return level === "manage";
}

/** The statuses an account may be linked again in; never a pending one (ADR-0018, U2). */
const LINKABLE_AGAIN: ReadonlySet<string> = new Set(["active", "reauth_required", "refused"]);

/** Whether `account` is a Bedrock one, which `user` may not link: not at all, or not here. */
export function bedrockOutOfReach(
  account: Pick<AccountResponse, "edition">,
  user: Pick<MeResponse, "may_link_bedrock"> | undefined,
): boolean {
  return account.edition === "bedrock" && user?.may_link_bedrock !== true;
}

/** What `user`, whose own level is `account.level`, may do with `account`. */
export function accountActions(
  account: Pick<AccountResponse, "kind" | "edition" | "status" | "level" | "leavable">,
  user: Pick<MeResponse, "may_link_bedrock"> | undefined,
): AccountActions {
  const manage = manages(account.level);
  return {
    access: manage,
    share: manage && account.edition !== "bedrock",
    linkAgain:
      manage &&
      account.kind === "microsoft" &&
      LINKABLE_AGAIN.has(account.status) &&
      !bedrockOutOfReach(account, user),
    delete: manage,
    leave: account.leavable,
  };
}
