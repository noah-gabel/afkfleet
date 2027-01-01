// The Minecraft accounts: a list of who they are and how they stand. Everything else is in an account's own
// window (AccountSheet), and how an account is handled behind the "?" beside the title.
import { ChevronRightIcon, PlusIcon } from "lucide-react";
import { useState } from "react";
import { useActivity } from "../activity";
import { BotTile } from "../icons";
import { useShell } from "../shell";
import { Button, EditionMark, Empty, Rows, ScreenTitle, StatusLine, type Tone } from "../ui";
import type { Account, AccountState } from "../world/types";
import { useWorld } from "../world/world";
import { AccountSheet } from "./AccountSheet";

const STATE: Record<AccountState, { word: string; tone: Tone }> = {
  linked: { word: "Signed in", tone: "success" },
  "sign-in": { word: "Sign in again", tone: "warning" },
  approval: { word: "Waiting for approval", tone: "info" },
  refused: { word: "Refused", tone: "destructive" },
};

export function Accounts() {
  const { world } = useWorld();
  const { openLink } = useShell();
  const { setup } = useActivity();
  // As it was when it was opened: a window stays for what's left to do after its account is gone.
  const [open, setOpen] = useState<Account | null>(null);
  const account = world.accounts.find(({ name }) => name === open?.name) ?? open;
  const isEmpty = world.accounts.length === 0;
  return (
    <div data-name="accounts" className="flex flex-col gap-3">
      <div data-name="screen-title" className="flex min-h-8 flex-wrap items-center gap-2">
        <ScreenTitle>Accounts</ScreenTitle>
        <setup.HowHandled />
        {isEmpty ? null : (
          <Button variant="outline" className="ml-auto" onClick={openLink}>
            <PlusIcon aria-hidden />
            Add a bot
          </Button>
        )}
      </div>
      {isEmpty ? (
        <Empty title="No account yet" action={<Button onClick={openLink}>Add a bot</Button>}>
          Every bot plays with a Minecraft account of its own. Add a bot, and its account is linked
          on the way.
        </Empty>
      ) : (
        <Rows>
          {world.accounts.map((one) => {
            const { word, tone } = STATE[one.state];
            return (
              <li data-name="account-row" key={one.name} data-key={one.name}>
                <button
                  type="button"
                  data-name="open-account"
                  aria-label={`Open ${one.name}`}
                  onClick={() => setOpen(one)}
                  className="flex min-h-14 w-full items-center gap-3 px-3 py-2 text-left -outline-offset-2 hover:bg-accent"
                >
                  <BotTile name={one.name} colour={one.tile} />
                  <span className="flex min-w-0 flex-1 flex-wrap items-center gap-x-2 gap-y-1">
                    <span className="truncate font-mono font-semibold">{one.name}</span>
                    <EditionMark edition={one.edition} />
                  </span>
                  <StatusLine tone={tone} bare>
                    {word}
                  </StatusLine>
                  <ChevronRightIcon aria-hidden className="size-4 shrink-0 text-muted-foreground" />
                </button>
              </li>
            );
          })}
        </Rows>
      )}
      {account === null ? null : (
        <AccountSheet key={account.name} account={account} onClose={() => setOpen(null)} />
      )}
    </div>
  );
}
