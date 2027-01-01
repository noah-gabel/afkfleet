// "Add a bot" (D6): one sheet that takes a bot from nothing to running, for the first one and every later
// one, in one sitting: an account that needs an admin's word is set up and started all the same, and its bot
// begins by itself after that. Where it is stands in the fake world and not in the sheet, so closed at any
// step it goes on from there. It begins at Microsoft's code, since the guide has said how an account is
// handled, and for whoever may not link another one, or not today, with that instead (D6-23, D6-31).
import { useCallback, useLayoutEffect, useRef, useState } from "react";
import { jobInfo } from "../d3/a/declared";
import { SetUpJob } from "../d3/a/SetUpJob";
import { Field, INPUT } from "../d3/shared/fields";
import { setupOf } from "../d3/shared/useSetup";
import { RulesNote } from "../d9/Account";
import { Confirm } from "../d9/Confirm";
import { useActivity } from "../shared/activity";
import { BotTile, ServerMark } from "../shared/icons";
import { Sheet } from "../shared/Sheet";
import { StepHead } from "../shared/StepHead";
import { useShell } from "../shared/shell";
import { Button, cx } from "../shared/ui";
import { SERVERS, serverNameOf } from "../shared/world/jobs";
import { isAtLimit, isPending, triesLeft } from "../shared/world/setup";
import type { Bot } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { AtLimit, NO_TRIES, NoTries } from "./Limit";
import { approversLine, LinkEnded, MicrosoftCode, WaitsForMicrosoft } from "./Linking";
import { WasRefused } from "./NotYet";
import { askThem, GOES_ON, startsLater } from "./words";

export type AddStep = "code" | "server" | "job" | "start";

/** The same for everybody and every bot: an admin's approval is no step, since nothing waits for it. */
const STEPS: readonly AddStep[] = ["code", "server", "job", "start"];

export function AddBot({
  bot: given,
  onClose,
  onStarted,
}: {
  /** One that's on its way already; null for a new one. */
  bot: string | null;
  onClose: () => void;
  onStarted: (bot: string) => void;
}) {
  const { world, act } = useWorld();
  const { openPlace } = useShell();
  const { bedrock } = useActivity();
  const hasTries = triesLeft(world) > 0;
  /** They can't add one, as it stood when they asked: linking the last one they may changes nothing here. */
  const [isFull, setFull] = useState(given === null && isAtLimit(world));
  /** They asked for a code, and there are none left today. */
  const [isOut, setOut] = useState(given === null && !hasTries);
  const [asked, setAsked] = useState(false);
  /** The one it began with was removed here: from then on it's about a new one. */
  const [dropped, setDropped] = useState(false);
  const { setup } = world;
  const name = (dropped ? null : given) ?? (asked ? (setup?.linked ?? null) : null);
  const bot = world.bots.find((one) => one.name === name);
  const wants = name === null ? undefined : setup?.wants[name];
  const code = useCallback(
    (shown: boolean) => {
      setAsked(shown);
      act({ type: "setup", step: { do: "code", shown } });
    },
    [act],
  );
  /** Asks for a code, if there's still one to be had today. */
  const askCode = () => (hasTries ? code(true) : setOut(true));
  // It begins at the code, which is asked for before anything is painted.
  const begins = useRef(given === null && !isFull && !isOut);
  useLayoutEffect(() => {
    if (begins.current) {
      begins.current = false;
      code(true);
    }
  }, [code]);
  /** Out of here: the code is the first step. */
  const leave = () => {
    code(false);
    onClose();
  };
  /** The account goes, and Microsoft's code for another one comes. */
  const another = (gone: string, wrong: boolean) => {
    act({ type: "setup", step: { do: "remove", bot: gone, wrong } });
    setDropped(true);
    askCode();
  };
  const step: AddStep = bot === undefined ? "code" : (wants ?? "start");
  const mark = `Step ${STEPS.indexOf(step) + 1} of ${STEPS.length}`;
  const plain = { name: "add-bot-sheet", title: "Add a bot", onClose };
  const frame = { ...plain, mark };

  if (isFull) {
    return (
      <AtLimit
        onClose={onClose}
        onGoOn={() => {
          setFull(false);
          askCode();
        }}
      />
    );
  }
  if (isOut) {
    return <NoTries onClose={leave} />;
  }
  if (bot === undefined && !asked) {
    // For no more than a moment, before the code is asked for.
    return null;
  }
  if (step === "code" || bot === undefined) {
    const end = setup?.linkEnd ?? null;
    if (end !== null) {
      return (
        <Sheet
          key="open"
          {...frame}
          footer={
            <>
              <Button
                data-name="code-back"
                variant="outline"
                className={hasTries ? undefined : "flex-1"}
                onClick={leave}
              >
                Close
              </Button>
              {hasTries ? (
                <Button data-name="get-code" className="flex-1" onClick={askCode}>
                  Get a new code
                </Button>
              ) : null}
            </>
          }
        >
          <LinkEnded
            end={end}
            onAccounts={() => {
              leave();
              openPlace("accounts");
            }}
          />
          {hasTries ? null : (
            <p data-name="no-tries-line" className="font-semibold">
              {NO_TRIES}
            </p>
          )}
        </Sheet>
      );
    }
    // It shows a secret, so it's a sheet of its own that's gone at once (D2-7).
    return (
      <Sheet
        key="code"
        {...frame}
        secret
        onClose={leave}
        footer={
          <>
            <Button data-name="code-back" variant="outline" onClick={leave}>
              Cancel
            </Button>
            <WaitsForMicrosoft />
          </>
        }
      >
        <MicrosoftCode />
        <bedrock.AtCode />
      </Sheet>
    );
  }
  if (bot.state === "refused") {
    return (
      <Sheet key="open" {...plain}>
        <StepHead key="refused" title={`${bot.name} was refused`} />
        <WasRefused bot={bot} onAgain={() => another(bot.name, false)} />
      </Sheet>
    );
  }
  if (step === "server") {
    return (
      <Sheet key="open" {...frame}>
        <SignedInAs bot={bot} hasTries={hasTries} onWrong={() => another(bot.name, true)} />
        <bedrock.Signed bot={bot} />
        {bot.edition === "bedrock" ? <bedrock.Server bot={bot} /> : <Server bot={bot} />}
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
  return <Ready bot={bot} frame={frame} onStarted={onStarted} />;
}

/** The last step: what it is now, and its start, which waits for an admin's word if the account does. */
function Ready({
  bot,
  frame,
  onStarted,
}: {
  bot: Bot;
  frame: { name: string; title: string; mark: string; onClose: () => void };
  onStarted: (bot: string) => void;
}) {
  const { world, act } = useWorld();
  const { bedrock } = useActivity();
  const waits = isPending(world, bot.name);
  /** Approved while it's open, its line changes and stays: nothing moves under the pointer (D2-8). */
  const [waited] = useState(waits);
  return (
    <Sheet
      key="open"
      {...frame}
      footer={
        <div className="flex flex-1 flex-col gap-2">
          <div className="flex gap-2">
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
              {waits ? "Start when approved" : `Start ${bot.name}`}
            </Button>
          </div>
          {waited ? (
            <p data-name="who-approves" role="status" className="text-note text-muted-foreground">
              {waits
                ? askThem(approversLine(world))
                : `It's approved now, so ${bot.name} starts at once.`}
            </p>
          ) : null}
        </div>
      }
    >
      <StepHead key="start" title={`${bot.name} is ready`} line="All of it can be changed later." />
      <dl data-name="ready-summary" className="flex flex-col gap-2 surface-quiet p-3">
        <Summary name="Plays on" value={serverNameOf(bot)} />
        <Summary name="Its job" value={jobInfo(setupOf(bot).job).name} />
      </dl>
      {waits ? (
        <p data-name="starts-later" className="font-semibold">
          {startsLater(bot.name)}
        </p>
      ) : null}
      {bot.edition === "bedrock" ? <bedrock.Works bot={bot} /> : null}
      <p data-name="goes-on">{GOES_ON}</p>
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

/** Whom Microsoft signed in, large: a browser takes the account it knows, and that may be another one. */
function SignedInAs({
  bot,
  hasTries,
  onWrong,
}: {
  bot: Bot;
  /** There's another code to be had today. */
  hasTries: boolean;
  onWrong: () => void;
}) {
  const [sure, setSure] = useState(false);
  const { world } = useWorld();
  const hasAccount = world.accounts.find(({ name }) => name === bot.name)?.isOffline !== true;
  return (
    <div data-name="signed-in-as" className="flex flex-wrap items-center gap-3 surface-quiet p-3">
      <BotTile name={bot.name} colour={bot.tile} />
      <span className="flex min-w-0 flex-1 flex-col">
        <span className="text-note text-muted-foreground">
          {hasAccount ? "Signed in as" : "Plays as"}
        </span>
        <span className="font-mono type-title break-all">{bot.name}</span>
      </span>
      <Button
        data-name="wrong-account"
        variant="link"
        size="sm"
        className="px-0!"
        aria-expanded={sure}
        onClick={() => setSure(!sure)}
      >
        Not this one? Remove it
      </Button>
      {sure ? (
        <Confirm
          name="wrong-account-confirm"
          yes="Remove it"
          onYes={onWrong}
          onNo={() => setSure(false)}
        >
          {bot.name} is taken out of this fleet again
          {hasTries ? ", and you get a new code." : `. ${NO_TRIES}`}
        </Confirm>
      ) : null}
    </div>
  );
}

const HOST =
  /^(?=.{1,253}(?::|$))[a-z0-9](?:[a-z0-9-]*[a-z0-9])?(?:\.[a-z0-9](?:[a-z0-9-]*[a-z0-9])?)+(?::\d{1,5})?$/i;

/** What's wrong with `typed` as a Minecraft server's address; null if nothing is. */
export function wrongAddress(typed: string): string | null {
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
            <span data-name="steps-aside" className="text-note text-muted-foreground">
              If you join there as {bot.name} yourself, the bot steps aside and waits until you tell
              it to go on
            </span>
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
      <RulesNote />
      {other ? (
        <form
          className="flex flex-col gap-2"
          onSubmit={(event) => {
            event.preventDefault();
            take();
          }}
        >
          <p data-name="steps-aside-unsure">
            If you join there as {bot.name} yourself, it isn't sure that the bot steps aside: it may
            come back and throw you out. Stop it here first.
          </p>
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
