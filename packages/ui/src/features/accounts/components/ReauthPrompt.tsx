// The re-auth prompt (Plan.md P9.8): an account that Microsoft no longer accepts
// (`reauth_required`), or that Minecraft's side refused (`refused`, with its reason), comes
// back only by linking it again. A Manage holder gets "Link again"; anyone else is asked to
// turn to whoever manages it. On a card the prompt is short; the account's screen says what
// to do (the user's choices U11 and U12 at group F's plan review). A Bedrock account's manager who
// may not link one is told that instead (ADR-0074).
import { Link } from "@tanstack/react-router";
import { useMe } from "../../../api/queries";
import { Alert, AlertDescription } from "../../../components/ui/alert";
import { Button } from "../../../components/ui/button";
import type { AccountResponse } from "../../../generated/AccountResponse";
import { accountActions, bedrockOutOfReach, manages } from "../permissions";
import {
  ASK_MANAGER,
  bedrockRefused,
  LINK_IT_AGAIN,
  NO_LONGER_ACCEPTED,
  stepAfter,
  stoppedText,
} from "../texts";

/** The prompt for `account`, if it needs one. */
export function ReauthPrompt({
  account,
  place,
}: {
  account: AccountResponse;
  place: "card" | "screen";
}) {
  const { data: user } = useMe();
  const canLinkAgain = accountActions(account, user).linkAgain;
  if (account.status !== "reauth_required" && account.status !== "refused") {
    return null;
  }
  const lead =
    account.status === "refused"
      ? account.reason === undefined
        ? "Refused."
        : stoppedText(account.reason, account.name)
      : NO_LONGER_ACCEPTED;
  const next = canLinkAgain
    ? place === "card"
      ? undefined
      : stepAfter(account.reason, LINK_IT_AGAIN)
    : manages(account.level) && bedrockOutOfReach(account, user)
      ? user && bedrockRefused(user.role)
      : ASK_MANAGER;
  return (
    <Alert>
      <AlertDescription className="flex flex-col gap-2 text-foreground">
        <p>{next === undefined ? lead : `${lead} ${next}`}</p>
        {canLinkAgain ? (
          <Button asChild size="sm" variant="outline" className="self-start">
            <Link to="/accounts/$id/link-again" params={{ id: account.id }}>
              Link again
            </Link>
          </Button>
        ) : null}
      </AlertDescription>
    </Alert>
  );
}
