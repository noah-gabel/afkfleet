// Linking an account (D6): how it's handled, Microsoft's code, and the ends that can come to. How it's handled
// is read once, and stands under Accounts from then on; what's about the one bot is said at its own step. Who
// else can use the bot, and who approves it, isn't the same for a Member, an Admin and the Owner.
import { CopyIcon, ExternalLinkIcon, ShieldAlertIcon } from "lucide-react";
import { useState } from "react";
import { copyText } from "../frame/copy";
import { useAppWindow } from "../frame/window";
import { timeOfDay } from "../shared/format";
import { Sheet } from "../shared/Sheet";
import { StepHead } from "../shared/StepHead";
import { Button } from "../shared/ui";
import { FLEET } from "../shared/world/invitation";
import { approversOf, type LinkEnd, type Role } from "../shared/world/setup";
import type { World } from "../shared/world/types";
import { useWorld } from "../shared/world/world";

const CODE = "DEMO-2468";
/** How long Microsoft's code counts, in the clock's seconds. */
const COUNTS_FOR = 15 * 60;
/** How many accounts a Member may link, unless the fleet's host says else. */
const FOR_A_MEMBER = 3;

const HOST = FLEET.replace("https://", "");

/** Who approves the person's accounts: `sam or alex`. */
export const approversLine = (world: World): string => approversOf(world).join(" or ");

const OTHERS: Readonly<Record<Role, string>> = {
  Member:
    "The fleet's owner and its admins can start it, stop it, send commands and play as it, as you can.",
  Admin: "The fleet's owner can start it, stop it, send commands and play as it, as you can.",
  Owner: "Nobody but you, until you share it.",
};

/** What becomes of a linked account, each with what it's about. True of any server a bot may play on. */
function sentencesFor(world: World): readonly (readonly [string, string])[] {
  const role = world.setup?.role ?? "Member";
  return [
    [
      "The account",
      "A bot plays on a Minecraft account that owns Minecraft: Java Edition. Use your second account, not the one you play on. What happens if you join the bot's server with it yourself depends on that server, so it's said where you choose one.",
    ],
    [
      "Signing in",
      "You do that on Microsoft's own page, so afkfleet never sees your password. That page names another app, not afkfleet. Don't be startled: it's the right one.",
    ],
    [
      "What the server keeps",
      `The server ${HOST} keeps the sign-in, so the bot can come back by itself. With it the server can sign in to Minecraft as that account. It can't read your mail or change your password.`,
    ],
    ["Who can use the bot", OTHERS[role]],
    [
      "Taking it away",
      "Remove the account under Accounts here, and at Microsoft too. Accounts says how.",
    ],
    ...(role === "Owner"
      ? []
      : [
          [
            "Approval",
            `${approversLine(world)} approves the account before the bot can start. You can set everything up meanwhile.`,
          ] as const,
        ]),
  ];
}

/** What the page and the button under Accounts are both called. */
export const HANDLED = "How your account is handled";

/** All of it, wherever it's read. */
export function Handled() {
  const { world } = useWorld();
  return (
    <dl data-name="account-handled" className="flex flex-col gap-2.5">
      {sentencesFor(world).map(([about, sentence]) => (
        <div key={about}>
          <dt className="inline font-semibold">{about}: </dt>
          <dd className="inline">{sentence}</dd>
        </div>
      ))}
    </dl>
  );
}

/** Before the first account is linked: the one time it's put in somebody's way. */
export function BeforeLinking() {
  return (
    <>
      <StepHead key="before" title={HANDLED} line="You read this once. It stays under Accounts." />
      <Handled />
    </>
  );
}

/** Under the accounts, whether there are any or not: the same again, whenever somebody wants to know. */
export function HowHandled() {
  const [open, setOpen] = useState(false);
  return (
    <>
      <Button
        data-name="how-handled"
        variant="outline"
        className="self-start"
        onClick={() => setOpen(true)}
      >
        {HANDLED}
      </Button>
      {open ? (
        <Sheet
          name="handled-sheet"
          title={HANDLED}
          onClose={() => setOpen(false)}
          footer={
            <Button variant="outline" className="flex-1" onClick={() => setOpen(false)}>
              Done
            </Button>
          }
        >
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

/** Microsoft's code. The page goes on by itself once the account is signed in there. */
export function MicrosoftCode() {
  const { world } = useWorld();
  const { note } = useAppWindow();
  const [copied, setCopied] = useState(false);
  const wrong = world.setup?.notThese.at(-1);
  const since = world.setup?.codeSince ?? world.clock;
  return (
    <>
      <StepHead
        key="code"
        title="Sign in at Microsoft"
        line="Enter Microsoft's code on Microsoft's page, and sign in with the account the bot plays on."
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
      <p data-name="right-browser">
        {wrong === undefined
          ? `Is your browser signed in with the account the bot plays on? If it's another one: ${OUT_FIRST}`
          : `Last time it was ${wrong}, and your browser is still signed in with that one: ${OUT_FIRST}`}
      </p>
      <p data-name="another-app">
        Microsoft's page names another app, not afkfleet. Don't be startled: it's the right one.
      </p>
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

/** Whether another code can lead on after `end`. */
export const canTryAgain = (end: LinkEnd): boolean => end !== "too-many";

/** Why no account was linked, and what to do. */
export function LinkEnded({ end }: { end: LinkEnd }) {
  const { world } = useWorld();
  const [title, line] = endOfLink(end, approversLine(world));
  return (
    <div data-name="link-ended">
      <StepHead key={end} title={title} line={line} />
    </div>
  );
}

function endOfLink(end: LinkEnd, approvers: string): readonly [string, string] {
  switch (end) {
    case "declined":
      return [
        "It was declined at Microsoft",
        "Nothing was linked, and the server keeps nothing. If you pressed the wrong button there, get a new code.",
      ];
    case "expired":
      return ["Microsoft's code ran out", "Nothing was linked. A code counts for 15 minutes."];
    case "taken":
      return [
        "This Minecraft account is linked already",
        `Somebody else in this fleet has linked it, and it can be linked only once. Ask them to share its bot with you, or use another account. If your browser is still signed in with this one: ${OUT_FIRST}`,
      ];
    case "no-java":
      return [
        "This account has no Minecraft: Java Edition",
        `A bot needs it, and Bedrock Edition isn't enough. If you signed in with the wrong account: ${OUT_FIRST}`,
      ];
    case "too-many":
      return [
        "You can't link another account",
        `A Member can link ${FOR_A_MEMBER} accounts here. Remove one under Accounts, or ask ${approvers} for more.`,
      ];
  }
}
