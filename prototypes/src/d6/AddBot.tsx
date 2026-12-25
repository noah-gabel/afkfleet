// "Add a bot" (D6): one sheet that takes a bot from nothing to running, for the first one and every later
// one. Where it is stands in the fake world and not in the sheet: closed at any step, it goes on from there,
// also after a day's wait for an admin. The guide of option A is made of these same steps.
import { CopyIcon, ExternalLinkIcon, ShieldAlertIcon } from "lucide-react";
import { useCallback, useRef, useState } from "react";
import { jobInfo } from "../d3/a/declared";
import { SetUpJob } from "../d3/a/SetUpJob";
import { Field, INPUT } from "../d3/shared/fields";
import { setupOf } from "../d3/shared/useSetup";
import { copyText } from "../frame/copy";
import { useAppWindow } from "../frame/window";
import { ServerMark } from "../shared/icons";
import { Sheet } from "../shared/Sheet";
import { StepHead } from "../shared/StepHead";
import { Button, cx } from "../shared/ui";
import { SERVERS, serverNameOf } from "../shared/world/jobs";
import type { Bot } from "../shared/world/types";
import { useWorld } from "../shared/world/world";

const CODE = "DEMO-2468";

/** What a person should know before they link an account, the last one only where it's so. */
export const SENTENCES = [
  "A bot plays on a Minecraft account. While it's online, nobody else can play on that account. If you log in yourself, the bot steps aside and waits until you tell it to go on.",
  "You sign in on Microsoft's own page. afkfleet never sees your password.",
  "This fleet's server keeps the sign-in, so the bot can come back by itself. You can take it away here at any time, and at Microsoft.",
] as const;
export const APPROVED_FIRST = "An admin approves the account before the bot can start.";

export type AddStep = "before" | "code" | "approval" | "server" | "job" | "start";

/** The steps for this person: only a Member's account waits for an admin. */
export function useAddSteps(): readonly AddStep[] {
  const { world } = useWorld();
  return world.setup?.role === "Member"
    ? ["before", "code", "approval", "server", "job", "start"]
    : ["before", "code", "server", "job", "start"];
}

export function AddBot({
  bot: given,
  inGuide = false,
  onClose,
  onStarted,
}: {
  /** One that's on its way already; null for a new one. */
  bot: string | null;
  /** Its steps are the guide's pages, which count for themselves. */
  inGuide?: boolean;
  onClose: () => void;
  onStarted: (bot: string) => void;
}) {
  const { world, act } = useWorld();
  const steps = useAddSteps();
  const [asked, setAsked] = useState(false);
  /** The person saw it wait: then it says that it's approved, and doesn't jump on by itself (D2-8). */
  const [waited, setWaited] = useState(false);
  const { setup } = world;
  const name = given ?? (asked ? (setup?.linked ?? null) : null);
  const bot = world.bots.find((one) => one.name === name);
  const wants = name === null ? undefined : setup?.wants[name];
  const code = useCallback(
    (shown: boolean) => {
      setAsked(shown);
      act({ type: "setup", step: { do: "code", shown } });
    },
    [act],
  );
  const step: AddStep =
    name === null ? (asked ? "code" : "before") : waited ? "approval" : (wants ?? "start");
  if (step === "approval" && !waited) {
    setWaited(true);
  }
  const mark = `Step ${steps.indexOf(step) + 1} of ${steps.length}`;
  const frame = { name: "add-bot-sheet", mark, onClose };

  if (step === "before" || (step !== "code" && bot === undefined)) {
    return (
      <Sheet
        key="open"
        {...frame}
        title="Add a bot"
        footer={
          <Button data-name="get-code" className="flex-1" onClick={() => code(true)}>
            Get a code
          </Button>
        }
      >
        <StepHead key="before" title="Before you link an account" />
        <ul data-name="before-linking" className="flex flex-col gap-3">
          {[...SENTENCES, ...(setup?.role === "Member" ? [APPROVED_FIRST] : [])].map((one) => (
            <li key={one} className="flex gap-2.5">
              <span aria-hidden="true" className="mt-2 size-1.5 shrink-0 rounded-full bg-primary" />
              <span>{one}</span>
            </li>
          ))}
        </ul>
      </Sheet>
    );
  }
  if (step === "code" || bot === undefined) {
    // It shows a secret, so it's a sheet of its own that's gone at once (D2-7).
    return (
      <Sheet
        key="code"
        {...frame}
        title="Add a bot"
        secret
        onClose={() => {
          code(false);
          onClose();
        }}
        footer={
          <Button variant="outline" onClick={() => code(false)}>
            Back
          </Button>
        }
      >
        <Code />
      </Sheet>
    );
  }
  if (step === "approval") {
    const isApproved = wants !== "approval";
    return (
      <Sheet
        key="open"
        {...frame}
        title="Add a bot"
        footer={
          isApproved ? (
            <Button data-name="go-on" className="flex-1" onClick={() => setWaited(false)}>
              Say where it plays
            </Button>
          ) : (
            <Button data-name="close-waiting" className="flex-1" onClick={onClose}>
              {inGuide ? "Look around meanwhile" : "Close, and go on later"}
            </Button>
          )
        }
      >
        <Approval bot={bot} isApproved={isApproved} inGuide={inGuide} />
      </Sheet>
    );
  }
  if (step === "server") {
    return (
      <Sheet key="open" {...frame} title="Add a bot">
        <Server bot={bot} />
      </Sheet>
    );
  }
  if (step === "job") {
    return (
      <SetUpJob
        key="open"
        bot={bot}
        edit={false}
        first={{
          mark,
          onBack: () => act({ type: "setup", step: { do: "step-back", bot: bot.name } }),
          onDone: () => act({ type: "setup", step: { do: "has-job", bot: bot.name } }),
        }}
        onClose={onClose}
      />
    );
  }
  return (
    <Sheet
      key="open"
      {...frame}
      title="Add a bot"
      footer={
        <>
          <Button
            variant="outline"
            onClick={() => act({ type: "setup", step: { do: "step-back", bot: bot.name } })}
          >
            Back
          </Button>
          <Button
            data-name="start-it"
            className="flex-1"
            onClick={() => {
              act({ type: "start", bot: bot.name });
              onStarted(bot.name);
            }}
          >
            Start {bot.name}
          </Button>
        </>
      }
    >
      <StepHead key="start" title={`${bot.name} is ready`} line="All of it can be changed later." />
      <dl data-name="ready-summary" className="flex flex-col gap-2 surface-quiet p-3">
        <Summary name="Plays on" value={serverNameOf(bot)} />
        <Summary name="Its job" value={jobInfo(setupOf(bot, "a").job).name} />
      </dl>
    </Sheet>
  );
}

function Summary({ name, value }: { name: string; value: string }) {
  return (
    <div className="flex items-baseline justify-between gap-3">
      <dt className="text-muted-foreground">{name}</dt>
      <dd className="min-w-0 truncate font-semibold">{value}</dd>
    </div>
  );
}

/** Microsoft's code. The page goes on by itself once the account is signed in there. */
function Code() {
  const { note } = useAppWindow();
  const [copied, setCopied] = useState(false);
  return (
    <>
      <StepHead
        key="code"
        title="Sign in at Microsoft"
        line="Enter this code on Microsoft's page and sign in with the account the bot plays on."
      />
      <div
        data-name="microsoft-code"
        className="flex items-center justify-between gap-2 surface-quiet p-3"
      >
        <span className="font-mono text-xl font-semibold tracking-widest">{CODE}</span>
        <Button
          variant="outline"
          size="sm"
          onClick={() => void copyText(CODE).then((worked) => setCopied(worked))}
        >
          <CopyIcon aria-hidden />
          {copied ? "Copied" : "Copy"}
        </Button>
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
          <span className="font-semibold">Never enter a code someone sent you.</span> Only this one,
          which you asked for here yourself.
        </span>
      </p>
      <p role="status" className="text-muted-foreground">
        Waiting for Microsoft… This goes on by itself once you've signed in.
      </p>
    </>
  );
}

function Approval({
  bot,
  isApproved,
  inGuide,
}: {
  bot: Bot;
  isApproved: boolean;
  inGuide: boolean;
}) {
  return isApproved ? (
    <StepHead
      key="approved"
      title={`An admin approved ${bot.name}`}
      line="Two steps are left: where it plays, and what it does."
    />
  ) : (
    <>
      <StepHead
        key="waiting"
        title={`${bot.name} waits for an admin`}
        line="You're signed in. An admin approves the account before the bot can start. That can take minutes, or a day."
      />
      <p>
        {inGuide
          ? "The setup goes on here once that's done. You can close afkfleet until then."
          : `${bot.name} is in the list of your bots from now on, marked “Waiting for an admin”. You can close this, and afkfleet too: it goes on from here.`}
      </p>
    </>
  );
}

const HOST =
  /^(?=.{1,253}(?::|$))[a-z0-9](?:[a-z0-9-]*[a-z0-9])?(?:\.[a-z0-9](?:[a-z0-9-]*[a-z0-9])?)+(?::\d{1,5})?$/i;

/** What's wrong with `typed` as a Minecraft server's address; null if nothing is. */
function wrongAddress(typed: string): string | null {
  return /^[a-z]+:\/\//i.test(typed)
    ? "Only the address itself, without https:// in front."
    : !HOST.test(typed)
      ? "An address like play.example.com, or play.example.com:25570."
      : null;
}

/** Where it plays: the server a preset ships for, or any other by its address. */
function Server({ bot }: { bot: Bot }) {
  const { act } = useWorld();
  const [other, setOther] = useState(bot.server !== "hugo");
  const [typed, setTyped] = useState(
    bot.server === "hugo"
      ? ""
      : (SERVERS.find(({ id }) => id === bot.server)?.address ?? bot.address ?? ""),
  );
  const [wrong, setWrong] = useState<string | null>(null);
  const field = useRef<HTMLInputElement>(null);
  const take = () => {
    const address = typed.trim().toLowerCase();
    const problem = wrongAddress(address);
    setWrong(problem);
    field.current?.focus();
    if (problem === null) {
      const known = SERVERS.find((server) => server.address === address);
      act({
        type: "setup",
        step: {
          do: "plays-on",
          bot: bot.name,
          server: known?.id ?? "other",
          address: known === undefined ? address : null,
        },
      });
    }
  };
  return (
    <>
      <StepHead
        key="server"
        title={`Where does ${bot.name} play?`}
        line="Each bot has its own server. You can change it later."
      />
      <div className="flex flex-col gap-2">
        <button
          type="button"
          data-name="plays-on-hugo"
          onClick={() =>
            act({
              type: "setup",
              step: { do: "plays-on", bot: bot.name, server: "hugo", address: null },
            })
          }
          className="flex w-full items-center gap-3 surface-choice p-3 text-left"
        >
          <ServerMark id="hugo" />
          <span className="flex min-w-0 flex-1 flex-col gap-0.5">
            <span className="font-semibold">HugoSMP</span>
            <span className="text-note text-muted-foreground">Everything is set up for it</span>
          </span>
        </button>
        <button
          type="button"
          data-name="plays-elsewhere"
          aria-expanded={other}
          onClick={() => setOther(!other)}
          className="flex w-full items-center gap-3 surface-choice p-3 text-left"
        >
          <ServerMark id="other" />
          <span className="flex min-w-0 flex-1 flex-col gap-0.5">
            <span className="font-semibold">Another server</span>
            <span className="text-note text-muted-foreground">
              Works too. Selling, payouts and the auction need a preset, which you can make later
            </span>
          </span>
        </button>
      </div>
      {other ? (
        <form
          className="flex flex-col gap-2"
          onSubmit={(event) => {
            event.preventDefault();
            take();
          }}
        >
          <Field
            name="server-address"
            label="Its address"
            hint="As you type it in Minecraft."
            problem={wrong}
          >
            {({ id, describedBy, invalid }) => (
              <input
                ref={field}
                id={id}
                type="text"
                spellCheck={false}
                autoComplete="off"
                placeholder="play.example.com"
                aria-describedby={describedBy}
                aria-invalid={invalid}
                value={typed}
                onChange={(event) => {
                  setTyped(event.target.value);
                  setWrong(null);
                }}
                className={cx(INPUT, "w-full font-mono")}
              />
            )}
          </Field>
          <Button data-name="take-address" onClick={take}>
            Next
          </Button>
        </form>
      ) : null}
    </>
  );
}
