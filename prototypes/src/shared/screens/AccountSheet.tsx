// One Minecraft account, in a window of its own: everything the list doesn't say. What's wrong comes first, with
// the button that puts it right; then its bot, who may use it, its sign-in, and how it goes away again.
import { ExternalLinkIcon, TriangleAlertIcon, UserPlusIcon } from "lucide-react";
import { type ReactNode, useContext, useState } from "react";
import { APP_AT_MICROSOFT } from "../../d6/Linking";
import { Confirm } from "../../d9/Confirm";
import { RightContext } from "../../frame/rights";
import { useAppWindow } from "../../frame/window";
import { stateOf } from "../bot/state";
import { Help } from "../Help";
import { BotTile } from "../icons";
import { Sheet } from "../Sheet";
import { Button, Rows, Select, StatusLine } from "../ui";
import { MAY } from "../world/people";
import type { Role } from "../world/setup";
import { approversOf } from "../world/setup";
import type { Account } from "../world/types";
import { editionName, useWorld } from "../world/world";
import { Block } from "./Block";
import { BotRow } from "./PersonSheet";
import { RIGHTS, ShareSheet } from "./ShareSheet";
import { SignInAgain } from "./SignInAgain";

/** Who else can use the bot of an account nobody shared: whoever is above its owner (D6-5). */
const ABOVE: Readonly<Record<Role, string>> = {
  Member: "The fleet's owner and its admins can use every Member's bot too.",
  Admin: "The fleet's owner can use every bot too.",
  Owner: "You run the fleet, so nobody is above you: nobody else can use it until you share it.",
};

/** Why Microsoft, Xbox or Minecraft takes the sign-in no more, in the person's words. */
const REFUSED_BY: Readonly<Record<NonNullable<Account["refusedBy"]>, string>> = {
  xbox: "Xbox has banned this account, so it can't play online.",
  game: "This account doesn't own Minecraft any more.",
  age: "Microsoft wants to know how old this account's owner is. They confirm it at Microsoft.",
};

export function AccountSheet({ account, onClose }: { account: Account; onClose: () => void }) {
  const { world, act } = useWorld();
  const { note } = useAppWindow();
  const right = useContext(RightContext);
  const [open, setOpen] = useState<"share" | "sign-in" | null>(null);
  const [asked, setAsked] = useState<"remove" | "leave" | { unshare: string } | null>(null);
  const [isGone, setGone] = useState(false);
  const { name, edition, state, sharedBy, sharedWith } = account;
  const bot = world.bots.find((one) => one.name === name);
  const isOwn = sharedBy === null;
  const manages = isOwn || bot?.byRole === true || right === "manage";
  const isWaiting = state === "approval";
  const canShare = manages && (state === "linked" || state === "sign-in");
  const role = world.setup?.role ?? "Owner";
  const signIn = () => setOpen("sign-in");
  if (isGone) {
    return <AtMicrosoftToo name={name} edition={edition} onClose={onClose} />;
  }
  return (
    <Sheet name="account-sheet" title={name} mark={editionName(edition)} onClose={onClose}>
      {state === "sign-in" ? (
        <Trouble
          title="It needs to be signed in again"
          button={
            manages ? (
              <Button data-name="sign-in-button" size="sm" onClick={signIn}>
                Sign in again
              </Button>
            ) : null
          }
        >
          {account.refusedBy === undefined
            ? "Microsoft takes its last sign-in no more. Its bot stays online, but can't come back after a restart."
            : REFUSED_BY[account.refusedBy]}
          {manages ? "" : ` Ask ${sharedBy} to do it.`}
        </Trouble>
      ) : isWaiting ? (
        <Trouble title="It waits for approval">
          {approversOf(world).join(" or ")} has to approve it.
          {bot === undefined ? " Then it gets its bot." : " You can set its bot up meanwhile."}
        </Trouble>
      ) : state === "refused" ? (
        <Trouble title={`${world.setup?.refusedBy[name] ?? "An admin"} refused it`}>
          Its bot can't start. You can remove it and add another account.
        </Trouble>
      ) : null}
      {bot === undefined ? null : (
        <Block name="account-bot" title="Its bot">
          <Rows>
            <BotRow bot={name}>
              <BotTile name={name} colour={account.tile} />
              <span className="min-w-0 flex-1 truncate font-mono font-semibold">{name}</span>
              <StatusLine tone={stateOf(bot).tone} bare>
                {stateOf(bot).word}
              </StatusLine>
            </BotRow>
          </Rows>
        </Block>
      )}
      {isWaiting || state === "refused" ? null : (
        <Block
          name="account-access"
          title="Who may use it"
          aside={
            <span className="flex items-center gap-1">
              <Help about="Who may use it">
                <p>
                  Whoever may use it sees its bot, and its whole chat with payments and private
                  messages.
                </p>
                <p>{isOwn ? ABOVE[role] : `It's ${sharedBy}'s account.`}</p>
              </Help>
              {canShare ? (
                <Button
                  data-name="share-account"
                  variant="outline"
                  size="sm"
                  onClick={() => setOpen("share")}
                >
                  <UserPlusIcon aria-hidden />
                  Share it
                </Button>
              ) : null}
            </span>
          }
        >
          <Rows>
            <li data-name="grant-row" className="flex min-h-12 items-center gap-3 px-3 py-2">
              <span className="min-w-0 flex-1 font-semibold">{sharedBy ?? "You"}</span>
              <span className="text-note text-muted-foreground">
                {isOwn ? "It's yours" : "It's theirs"}
              </span>
            </li>
            {isOwn ? null : (
              <li data-name="grant-row" className="flex min-h-12 items-center gap-3 px-3 py-2">
                <span className="min-w-0 flex-1 font-semibold">You</span>
                <span className="text-note text-muted-foreground">
                  May {MAY[bot?.byRole === true ? "manage" : right]}
                </span>
              </li>
            )}
            {sharedWith.map((one) => (
              <li
                key={one.who}
                data-key={one.who}
                data-name="grant-row"
                className="flex min-h-12 flex-wrap items-center gap-x-3 gap-y-2 px-3 py-2"
              >
                <span className="min-w-0 flex-1 font-semibold">{one.who}</span>
                <Select
                  label={`What ${one.who} may do`}
                  hideLabel
                  value={one.may}
                  onChange={({ currentTarget }) => {
                    const next = RIGHTS.find(({ value }) => value === currentTarget.value);
                    if (next !== undefined) {
                      act({
                        type: "people",
                        step: { do: "share", account: name, who: one.who, may: next.value },
                      });
                    }
                  }}
                >
                  {RIGHTS.map(({ value }) => (
                    <option key={value} value={value}>
                      May {MAY[value]}
                    </option>
                  ))}
                </Select>
                <Button
                  data-name="unshare"
                  variant="outline"
                  size="sm"
                  aria-label={`Stop sharing with ${one.who}`}
                  onClick={() => setAsked({ unshare: one.who })}
                >
                  Stop
                </Button>
                {typeof asked === "object" && asked?.unshare === one.who ? (
                  <Confirm
                    name="unshare-confirm"
                    yes="Stop sharing"
                    onNo={() => setAsked(null)}
                    onYes={() => {
                      act({
                        type: "people",
                        step: { do: "unshare", account: name, who: one.who },
                      });
                      setAsked(null);
                    }}
                  >
                    {one.who} loses {name} at once, also in the middle of a game.
                  </Confirm>
                ) : null}
              </li>
            ))}
          </Rows>
        </Block>
      )}
      {account.isOffline ? (
        <Block name="account-without" title="No Microsoft account">
          <p className="text-muted-foreground">
            It has only its name, so there's nothing to sign in. On its server anybody can join as{" "}
            {name}.
          </p>
        </Block>
      ) : (
        <Block
          name="account-sign-in"
          title="Sign-in"
          aside={
            manages && state === "linked" ? (
              <Button data-name="sign-in-button" variant="outline" size="sm" onClick={signIn}>
                Sign in again
              </Button>
            ) : null
          }
        >
          <p className="text-muted-foreground">
            {isOwn ? "You" : sharedBy} signed it in at Microsoft on{" "}
            {account.linkedOn ?? "12 December"}.{state === "sign-in" ? "" : " It renews itself."}
          </p>
        </Block>
      )}
      <div className="mt-auto flex flex-wrap gap-2 rule-t pt-3">
        {isOwn ? null : (
          <Button
            data-name="leave-account"
            variant="outline"
            size="sm"
            onClick={() => setAsked(asked === "leave" ? null : "leave")}
          >
            Leave it
          </Button>
        )}
        {manages ? (
          <Button
            data-name="remove-account"
            variant="destructive"
            size="sm"
            onClick={() => setAsked(asked === "remove" ? null : "remove")}
          >
            Remove it from this fleet
          </Button>
        ) : null}
        {asked === "leave" ? (
          <Confirm
            name="leave-confirm"
            yes="Leave it"
            onNo={() => setAsked(null)}
            onYes={() => {
              act({ type: "people", step: { do: "leave", account: name } });
              note(`You left ${name}.`);
              onClose();
            }}
          >
            You won't see {name} any more. {sharedBy} can share it with you again.
          </Confirm>
        ) : asked === "remove" ? (
          <Confirm
            name="remove-account-confirm"
            yes="Remove it"
            onNo={() => setAsked(null)}
            onYes={() => {
              setGone(!account.isOffline);
              if (account.isOffline) {
                onClose();
              }
              act({ type: "setup", step: { do: "remove", bot: name } });
            }}
          >
            {isOwn ? "" : `It's ${sharedBy}'s account. `}
            {name} and its bot go from this fleet, and the server forgets the sign-in.
          </Confirm>
        ) : null}
      </div>
      {open === "share" ? <ShareSheet account={account} onClose={() => setOpen(null)} /> : null}
      {open === "sign-in" ? <SignInAgain account={name} onClose={() => setOpen(null)} /> : null}
    </Sheet>
  );
}

/** What's wrong with the account, and what to press. */
function Trouble({
  title,
  button = null,
  children,
}: {
  title: string;
  button?: ReactNode;
  children: ReactNode;
}) {
  return (
    <div data-name="account-trouble" role="status" className="flex items-start gap-2 surface-alert">
      <TriangleAlertIcon aria-hidden className="mt-0.5 size-4 shrink-0 text-warning" />
      <div className="flex min-w-0 flex-1 flex-col items-start gap-1.5">
        <p>
          <span className="font-semibold">{title}.</span> {children}
        </p>
        {button}
      </div>
    </div>
  );
}

/** It's gone from here: the other half is at Microsoft, and only its person can do it. */
function AtMicrosoftToo({
  name,
  edition,
  onClose,
}: {
  name: string;
  edition: Account["edition"];
  onClose: () => void;
}) {
  const { note } = useAppWindow();
  return (
    <Sheet
      name="account-gone"
      title={`${name} is gone from this fleet`}
      onClose={onClose}
      footer={
        <>
          <Button
            data-name="open-microsoft"
            variant="outline"
            onClick={() =>
              note("It would open Microsoft's page in your browser. The prototype doesn't.")
            }
          >
            <ExternalLinkIcon aria-hidden />
            Open Microsoft's page
          </Button>
          <Button className="flex-1" onClick={onClose}>
            Done
          </Button>
        </>
      }
    >
      <p>The server has forgotten the sign-in. One thing is left, and only you can do it:</p>
      <ol data-name="at-microsoft" className="flex list-decimal flex-col gap-1.5 pl-5">
        <li>Sign in to that account at Microsoft.</li>
        <li>Open Privacy, then App access.</li>
        <li>
          Remove “{APP_AT_MICROSOFT[edition]}”. That's the name Microsoft shows for what afkfleet
          signed in with.
        </li>
      </ol>
    </Sheet>
  );
}
