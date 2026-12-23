// The Minecraft accounts: each one's edition, its state and who else may use its bot.
import { PlusIcon } from "lucide-react";
import { useState } from "react";
import { NOT_HERE, useAppWindow } from "../../frame/window";
import { useAddLabel } from "../activity";
import { BotTile } from "../icons";
import { useShell } from "../shell";
import { Button, EditionMark, Empty, Rows, ScreenHead, StatusLine, type Tone } from "../ui";
import type { Account, AccountState } from "../world/types";
import { useWorld } from "../world/world";
import { SignInAgain } from "./LinkAccount";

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
};

/** Who may use the account's bot, in one line. */
function sharing(account: Account): string {
  if (account.sharedBy !== null) {
    return `Shared by ${account.sharedBy}, you may control it`;
  }
  return account.sharedWith.length === 0
    ? "Only you"
    : `Shared with ${account.sharedWith.map((one) => `${one.who}, who may ${one.may}`).join("; ")}`;
}

export function Accounts() {
  const { world } = useWorld();
  const { openLink, openBot } = useShell();
  const { note } = useAppWindow();
  const addBot = useAddLabel();
  const [signingIn, setSigningIn] = useState<string | null>(null);
  return (
    <div data-name="accounts" className="flex flex-col gap-3">
      <ScreenHead title="Accounts">
        {world.accounts.length === 0 ? null : (
          <Button onClick={openLink}>
            <PlusIcon aria-hidden />
            {addBot}
          </Button>
        )}
      </ScreenHead>
      {world.accounts.length === 0 ? (
        <Empty title="No account yet" action={<Button onClick={openLink}>{addBot}</Button>}>
          Every bot plays with a Minecraft account of its own. Link one, and its bot appears.
        </Empty>
      ) : (
        <Rows>
          {world.accounts.map((account) => {
            const { word, tone, about } = STATE[account.state];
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
                    <StatusLine tone={tone}>{word}</StatusLine>
                  </div>
                  <span className="text-note text-muted-foreground">
                    {about ?? sharing(account)}
                  </span>
                </div>
                <div className="flex gap-1.5">
                  {account.state === "sign-in" ? (
                    <Button size="sm" onClick={() => setSigningIn(account.name)}>
                      Sign in again
                    </Button>
                  ) : null}
                  {account.state === "approval" || account.sharedBy !== null ? null : (
                    <Button
                      variant="outline"
                      size="sm"
                      aria-label={`Share ${account.name}`}
                      onClick={() => note(`Sharing: ${NOT_HERE.toLowerCase()}`)}
                    >
                      Share
                    </Button>
                  )}
                  {account.state === "approval" ? null : (
                    <Button
                      variant="outline"
                      size="sm"
                      aria-label={`Open ${account.name}'s bot`}
                      onClick={() => openBot(account.name)}
                    >
                      Its bot
                    </Button>
                  )}
                </div>
              </li>
            );
          })}
        </Rows>
      )}
      {signingIn === null ? null : (
        <SignInAgain account={signingIn} onClose={() => setSigningIn(null)} />
      )}
    </div>
  );
}
