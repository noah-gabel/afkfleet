// Linking an account (D6): how it's handled, Microsoft's code, and the ends that can come to. How it's handled
// is a page of the guide, and stands under Accounts from then on; what's about the one bot is said at its own
// step. Who else can use the bot, and who approves it, isn't the same for a Member, an Admin and the Owner.
import { CircleHelpIcon, CopyIcon, ExternalLinkIcon, ShieldAlertIcon } from "lucide-react";
import { useState } from "react";
import { copyText } from "../frame/copy";
import { useAppWindow } from "../frame/window";
import { timeOfDay } from "../shared/format";
import { Sheet } from "../shared/Sheet";
import { StepHead } from "../shared/StepHead";
import { Button } from "../shared/ui";
import { approversOf, FEW_TRIES, type LinkEnd, type Role, triesLeft } from "../shared/world/setup";
import type { Edition, World } from "../shared/world/types";
import { useWorld } from "../shared/world/world";

const CODE = "DEMO-2468";
/** What Microsoft's page calls the app that signs in, by the edition: afkfleet has no name of its own there. */
export const APP_AT_MICROSOFT: Readonly<Record<Edition, string>> = {
  java: "Minecraft for Nintendo",
  bedrock: "Minecraft for Android",
};
/** How long Microsoft's code counts, in the clock's seconds. */
const COUNTS_FOR = 15 * 60;

/** The fleet's host, wherever it's said where an account is kept. */
const hostOf = ({ setup }: World): string => setup?.fleet ?? "";

/** Who approves the person's accounts: `sam or alex`. */
export const approversLine = (world: World): string => approversOf(world).join(" or ");

const OTHERS: Readonly<Record<Role, string>> = {
  Member:
    "The fleet's owner and its admins can start it, stop it, send commands and play as it, as you can. They can also share it, send it to another server and remove it.",
  Admin:
    "The fleet's owner can start it, stop it, send commands and play as it, as you can. They can also share it, send it to another server and remove it.",
  Owner: "Nobody but you, until you share it.",
};

/** What a refusal does to what the server keeps, where somebody has to approve the account. */
const IF_REFUSED: Readonly<Record<Role, string>> = {
  Member: ", and deletes it if an admin refuses the account",
  Admin: ", and deletes it if the owner refuses the account",
  Owner: "",
};

/**
 * What becomes of a linked account, each with what it's about. True of any server a bot may play on. All of it is
 * seen at once in the small window: a longer sentence here needs a shorter one beside it.
 */
function sentencesFor(world: World): readonly (readonly [string, string])[] {
  const role = world.setup?.role ?? "Member";
  return [
    [
      "The account",
      "A bot plays on an account that owns Minecraft: Java Edition. While the bot is online, you can't play on that account yourself, or the bot steps aside for you: that depends on the server. Stop the bot first, or use “Play as this bot”. What happens if you join anyway is said where you choose the server.",
    ],
    ["Signing in", "At Microsoft. afkfleet never sees your password."],
    [
      "What the server keeps",
      `${hostOf(world)} keeps the sign-in from the moment of linking${IF_REFUSED[role]}. With it the server brings the bot back: it can sign in to Minecraft as that account, not read your mail or change your password.`,
    ],
    ["Who can use the bot", OTHERS[role]],
    ["Chat", "Private messages to that account can be read by everyone who may see the bot."],
    ["Taking it away", "Under Accounts, and at Microsoft: you're told how once it's gone here."],
    ...(role === "Owner"
      ? []
      : [["Approval", `${approversLine(world)} approves it before the bot can start.`] as const]),
  ];
}

/** What the page and the button under Accounts are both called. */
export const HANDLED = "How your account is handled";

/** All of it, wherever it's read. */
export function Handled() {
  const { world } = useWorld();
  return (
    <dl data-name="account-handled" className="flex flex-col gap-1.5">
      {sentencesFor(world).map(([about, sentence]) => (
        <div key={about}>
          <dt className="inline font-semibold">{about}: </dt>
          <dd className="inline">{sentence}</dd>
        </div>
      ))}
    </dl>
  );
}

/** The "?" beside the accounts' title: the same again, whenever somebody wants to know. */
export function HowHandled() {
  const [open, setOpen] = useState(false);
  return (
    <>
      <Button
        data-name="how-handled"
        variant="ghost"
        size="icon"
        aria-label={HANDLED}
        onClick={() => setOpen(true)}
        className="text-muted-foreground"
      >
        <CircleHelpIcon aria-hidden />
      </Button>
      {open ? (
        <Sheet name="handled-sheet" title={HANDLED} wide onClose={() => setOpen(false)}>
          <Handled />
        </Sheet>
      ) : null}
    </>
  );
}

/** Follows a colon. */
const OUT_FIRST = "sign out there first, or open the page in a private window.";

/** At the foot of the code's sheet, where it's seen in a small window too. */
export const WaitsForMicrosoft = () => (
  <p role="status" className="min-w-0 flex-1 text-note text-muted-foreground">
    Waiting for Microsoft… It goes on by itself once you've signed in.
  </p>
);

/** How many tries are left after the one with this code (D6-31); null while there are enough. */
function triesWords(left: number): string | null {
  return left > FEW_TRIES
    ? null
    : left === 0
      ? "This is your last try today."
      : left === 1
        ? "1 more try today."
        : `${left} more tries today.`;
}

/** Microsoft's code. The page goes on by itself once the account is signed in there. */
export function MicrosoftCode({
  again,
}: {
  /** The account that's signed in again with it; without one it's a new one. */
  again?: string;
}) {
  const { world } = useWorld();
  const { note } = useAppWindow();
  const [copied, setCopied] = useState(false);
  const wrong = world.setup?.notThese.at(-1);
  const since = world.setup?.codeSince ?? world.clock;
  const tries = triesWords(triesLeft(world));
  const edition =
    world.accounts.find(({ name }) => name === again)?.edition ?? world.bedrock?.linking ?? "java";
  return (
    <>
      <StepHead
        key="code"
        title="Sign in at Microsoft"
        line={
          again === undefined
            ? `Enter Microsoft's code on Microsoft's page, and sign in with the account the bot plays on. It's linked at ${hostOf(world)}.`
            : `Enter Microsoft's code on Microsoft's page, and sign in with ${again}'s account. The password stays with Microsoft.`
        }
      />
      <div
        data-name="microsoft-code"
        className="flex items-center justify-between gap-2 surface-quiet p-3"
      >
        <span className="flex flex-col gap-0.5">
          <span className="text-note text-muted-foreground">
            Microsoft's code, until {timeOfDay(since + COUNTS_FOR)}
          </span>
          <span className="font-mono text-xl font-semibold tracking-widest">{CODE}</span>
          {tries === null ? null : (
            <span data-name="tries-left" className="text-note font-semibold">
              {tries}
            </span>
          )}
        </span>
        <Button
          variant="outline"
          size="sm"
          onClick={() => void copyText(CODE).then((worked) => setCopied(worked))}
        >
          <CopyIcon aria-hidden />
          {copied ? "Copied" : "Copy"}
        </Button>
      </div>
      {/* Short, so that the warning under the button is seen whole in a small window too. */}
      <div className="flex flex-col gap-1.5">
        <p data-name="right-browser">
          {wrong === undefined
            ? `Is your browser signed in with the account the bot plays on? If it's another one: ${OUT_FIRST}`
            : `Last time it was ${wrong}, and your browser is still signed in with that one: ${OUT_FIRST}`}
        </p>
        <p data-name="another-app">
          Microsoft's page says <span className="font-semibold">“{APP_AT_MICROSOFT[edition]}”</span>{" "}
          and not afkfleet. That's expected.
        </p>
      </div>
      <Button
        data-name="open-microsoft"
        onClick={() =>
          note("It would open Microsoft's page in your browser. The prototype doesn't.")
        }
      >
        <ExternalLinkIcon aria-hidden />
        Open Microsoft's page
      </Button>
      <p data-name="own-code-only" className="flex gap-2 surface-alert">
        <ShieldAlertIcon aria-hidden className="mt-0.5 size-4 shrink-0 text-warning" />
        <span>
          <span className="font-semibold">Only enter a code you started yourself here.</span> Never
          enter a code someone sent you, it would hand them your Minecraft account.
        </span>
      </p>
    </>
  );
}

/** Why no account was linked, and what to do. `onAccounts`: to the ones the person has. */
export function LinkEnded({ end, onAccounts }: { end: LinkEnd; onAccounts: () => void }) {
  const { world } = useWorld();
  const [title, line] = endOfLink(end, triesLeft(world) > 0);
  return (
    <div data-name="link-ended" className="flex flex-col items-start gap-3">
      <StepHead key={end} title={title} line={line} />
      {end === "yours" ? (
        <Button data-name="open-accounts" variant="outline" size="sm" onClick={onAccounts}>
          Open Accounts
        </Button>
      ) : null}
    </div>
  );
}

/** `canGo`: there's another code to be had today. */
function endOfLink(end: LinkEnd, canGo: boolean): readonly [string, string] {
  switch (end) {
    case "declined":
      return [
        "It was declined at Microsoft",
        `Nothing was linked, and the server keeps nothing.${canGo ? " If you pressed the wrong button there, get a new code." : ""}`,
      ];
    case "expired":
      return ["Microsoft's code ran out", "Nothing was linked. A code counts for 15 minutes."];
    case "taken":
      return [
        "This account is already linked in this fleet",
        `It can be linked only once, so use another one. If your browser is still signed in with this one: ${OUT_FIRST}`,
      ];
    case "yours":
      return [
        "This account is already linked in this fleet",
        `It's yours: you find it under Accounts. To link another one while your browser is signed in with this one: ${OUT_FIRST}`,
      ];
    case "no-xbox":
      return [
        "This Microsoft account has no Xbox profile",
        `So it can't play Bedrock, and nothing was linked. If you signed in with the wrong account: ${OUT_FIRST}`,
      ];
    case "banned":
      return [
        "Xbox has banned this account",
        `It can't play online, so nothing was linked. If you signed in with the wrong account: ${OUT_FIRST}`,
      ];
    case "age":
      return [
        "Microsoft wants to know how old you are",
        "Confirm your age on Microsoft's page for that account. Then link it again.",
      ];
    case "child":
      return [
        "This is a child's account",
        "Somebody grown up in its Microsoft family has to allow it to play online. Then link it again.",
      ];
    case "country":
      return [
        "Xbox isn't there in this account's country",
        "So it can't play online, and nothing was linked.",
      ];
    case "no-answer":
      return [
        "Microsoft doesn't answer right now",
        "Nothing was linked. That's usually over in a few minutes, so try again then.",
      ];
    case "another":
      return [
        "You signed in with another account",
        `Nothing has changed here. Your browser is signed in with that one: ${OUT_FIRST}`,
      ];
    case "no-java":
      return [
        "This account has no Minecraft: Java Edition",
        `A bot needs it, and Bedrock Edition isn't enough. If you signed in with the wrong account: ${OUT_FIRST}`,
      ];
  }
}
