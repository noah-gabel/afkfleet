// The Minecraft accounts: each one's edition, its state and who else may use its bot.
import { PlusIcon } from "lucide-react";
import { useContext, useState } from "react";
import { Confirm } from "../../d9/Confirm";
import { RightContext } from "../../frame/rights";
import { useActivity } from "../activity";
import { BotTile } from "../icons";
import { useShell } from "../shell";
import { Button, EditionMark, Empty, Rows, ScreenHead, StatusLine, type Tone } from "../ui";
import { MAY } from "../world/people";
import type { Role } from "../world/setup";
import type { Account, AccountState, Right } from "../world/types";
import { useWorld } from "../world/world";
import { ShareSheet } from "./ShareSheet";
import { SignInAgain } from "./SignInAgain";

const STATE: Record<AccountState, { word: string; tone: Tone; about: string | null }> = {
  linked: { word: "Linked", tone: "success", about: null },
  "sign-in": {
    word: "Needs sign-in again",
    tone: "warning",
    about: "Its bot stays online, but can't come back after a restart.",
  },
  approval: {
    word: "Waiting for approval",
    tone: "info",
    about: "An admin has to approve it. Then it gets its bot.",
  },
  refused: {
    word: "Refused by an admin",
    tone: "warning",
    about: "Its bot can't start.",
  },
};

/** Who can use the bot of an account nobody shared: whoever is above its owner can too (D6-5). */
const ONLY: Readonly<Record<Role, string>> = {
  Member: "You, and the fleet's owner and its admins",
  Admin: "You, and the fleet's owner",
  Owner: "Only you",
};

/**
 * Who may use the account's bot, in one line; `right`: what the person has on what others shared, and `role`
 * theirs in the fleet, in D6.
 */
function sharedWords(account: Account, right: Right, role: Role | undefined): string {
  if (account.sharedBy !== null) {
    return `Shared by ${account.sharedBy}, you may ${MAY[right]}`;
  }
  return account.sharedWith.length === 0
    ? ONLY[role ?? "Owner"]
    : `Shared with ${account.sharedWith.map((one) => `${one.who}, who may ${MAY[one.may]}`).join("; ")}`;
}

export function Accounts() {
  const { world, act } = useWorld();
  const { openLink, openBot } = useShell();
  const right = useContext(RightContext);
  const { setup } = useActivity();
  const [removing, setRemoving] = useState<string | null>(null);
  const [signingIn, setSigningIn] = useState<string | null>(null);
  const [sharing, setSharing] = useState<string | null>(null);
  const shared = world.accounts.find(({ name }) => name === sharing);
  return (
    <div data-name="accounts" className="flex flex-col gap-3">
      <ScreenHead title="Accounts">
        {world.accounts.length === 0 ? null : (
          <Button variant="outline" onClick={openLink}>
            <PlusIcon aria-hidden />
            Add a bot
          </Button>
        )}
      </ScreenHead>
      {world.accounts.length === 0 ? (
        <Empty title="No account yet" action={<Button onClick={openLink}>Add a bot</Button>}>
          Every bot plays with a Minecraft account of its own. Add a bot, and its account is linked
          on the way.
        </Empty>
      ) : (
        <Rows>
          {world.accounts.map((account) => {
            const { word, tone, about } = STATE[account.state];
            const hasBot = world.bots.some(({ name }) => name === account.name);
            return (
              <li
                data-name="account-row"
                key={account.name}
                data-key={account.name}
                className="flex flex-wrap items-center gap-x-3 gap-y-2 p-3"
              >
                <BotTile name={account.name} colour={account.tile} />
                <div className="flex min-w-0 flex-1 basis-60 flex-col gap-0.5">
                  <div className="flex flex-wrap items-center gap-x-2 gap-y-1">
                    <span className="font-mono font-semibold">{account.name}</span>
                    <EditionMark edition={account.edition} />
                    {account.state === "linked" ? null : (
                      <StatusLine tone={tone}>{word}</StatusLine>
                    )}
                  </div>
                  <span className="text-note text-muted-foreground">
                    {account.state === "approval"
                      ? `An admin has to approve it.${hasBot ? " You can set its bot up meanwhile." : ""}`
                      : (about ?? sharedWords(account, right, world.setup?.role))}
                  </span>
                </div>
                <div className="flex flex-wrap gap-1.5">
                  {account.state === "sign-in" ? (
                    <Button size="sm" onClick={() => setSigningIn(account.name)}>
                      Sign in again
                    </Button>
                  ) : null}
                  {account.state === "approval" ||
                  account.state === "refused" ||
                  account.sharedBy !== null ? null : (
                    <Button
                      data-name="share-account"
                      variant="outline"
                      size="sm"
                      aria-label={`Share ${account.name}`}
                      onClick={() => setSharing(account.name)}
                    >
                      Share
                    </Button>
                  )}
                  {!hasBot ? null : (
                    <Button
                      variant="outline"
                      size="sm"
                      aria-label={`Open ${account.name}'s bot`}
                      onClick={() => openBot(account.name)}
                    >
                      Its bot
                    </Button>
                  )}
                  <Button
                    data-name={account.sharedBy === null ? "remove-account" : "leave-account"}
                    variant="outline"
                    size="sm"
                    aria-label={`${account.sharedBy === null ? "Remove" : "Leave"} ${account.name}`}
                    aria-expanded={removing === account.name}
                    onClick={() => setRemoving(removing === account.name ? null : account.name)}
                  >
                    {account.sharedBy === null ? "Remove" : "Leave"}
                  </Button>
                </div>
                {removing !== account.name ? null : account.sharedBy === null ? (
                  <setup.RemoveAccount account={account.name} onNo={() => setRemoving(null)} />
                ) : (
                  <Confirm
                    name="leave-confirm"
                    yes="Leave it"
                    onNo={() => setRemoving(null)}
                    onYes={() =>
                      act({ type: "people", step: { do: "leave", account: account.name } })
                    }
                  >
                    You won't see {account.name} any more. {account.sharedBy} can share it with you
                    again.
                  </Confirm>
                )}
              </li>
            );
          })}
        </Rows>
      )}
      {world.accounts.length === 0 ? null : <setup.AtMicrosoft />}
      <setup.HowHandled />
      {shared === undefined ? null : (
        <ShareSheet account={shared} onClose={() => setSharing(null)} />
      )}
      {signingIn === null ? null : (
        <SignInAgain account={signingIn} onClose={() => setSigningIn(null)} />
      )}
    </div>
  );
}
