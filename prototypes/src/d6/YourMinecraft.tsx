// "Your Minecraft" (D6): which launcher, what that one needs, and the test. It's the same sheet wherever
// it's asked: from the first run, from Profile, or from the first "Play as this bot", where the first game
// that arrives takes the bot's place straight away. Once the bots move to another version, what was set up
// for the old one is asked for again.
import { CheckIcon } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { usePc } from "../frame/pc";
import { Sheet } from "../shared/Sheet";
import { StepHead } from "../shared/StepHead";
import { Button, ChoiceCard } from "../shared/ui";
import { botsVersion } from "../shared/world/jobs";
import {
  failureOf,
  type GameRun,
  gameNameOf,
  type Instance,
  isAwaited,
  isDirect,
  isOutdated,
  type LauncherId,
  LOCAL_ADDRESS,
} from "../shared/world/setup";
import { useWorld } from "../shared/world/world";
import { Connection } from "./Connection";
import { InstanceChoice, isTold, useInstances } from "./Instance";
import { CopyValue, EntryValues, FailedToConnect, OpenLauncher, ServerEntry } from "./ServerEntry";
import { Meanwhile, phaseWords } from "./Waiting";
import { endWords, FOUND, isVersion, launchersAt, minecraftLine, otherVersionWords } from "./words";

export type MinecraftStep = "which" | "needs" | "test";
const STEPS: readonly MinecraftStep[] = ["which", "needs", "test"];

/** The two that may lie anywhere on a PC, with nothing that says so: the person shows the program. */
const PROGRAMS: readonly LauncherId[] = ["prism", "multimc"];

export function YourMinecraft({
  bot = null,
  at = "which",
  onClose,
}: {
  /** Whose place the first game takes; null where it's only set up. */
  bot?: string | null;
  /** Where it begins: `needs` to choose another instance, `test` where it's set up already. */
  at?: MinecraftStep;
  onClose: () => void;
}) {
  const { world, act } = useWorld();
  const { has } = usePc();
  const version = botsVersion(world);
  const launchers = launchersAt(version);
  const found = FOUND[has];
  const { setup } = world;
  const saved = setup?.minecraft ?? null;
  const isOld = setup !== null && isOutdated(setup);
  const game = setup?.game ?? null;
  const mine = game?.bot === bot ? game : null;
  const [only, ...others] = found;
  const [launcher, setLauncher] = useState<LauncherId | null>(
    saved?.launcher ?? (others.length === 0 ? (only ?? null) : null),
  );
  const [instance, setInstance] = useState<Instance | null>(
    isOld ? null : (saved?.instance ?? null),
  );
  const [step, setStep] = useState<MinecraftStep>(saved === null ? "which" : at);
  const names = useInstances(launcher);

  // It has arrived for the bot: the rest is on the bot's page.
  const isPlaying = bot !== null && mine?.state === "playing";
  useEffect(() => {
    if (isPlaying) {
      onClose();
    }
  }, [isPlaying, onClose]);

  /** Nobody waits for the game any more, whatever came of it. */
  const forget = useCallback(() => act({ type: "setup", step: { do: "play-over" } }), [act]);
  const close = () => {
    if (mine !== null && mine.state !== "playing") {
      forget();
    }
    onClose();
  };
  const take = (next: LauncherId) => {
    if (next !== launcher) {
      setLauncher(next);
      setInstance(null);
    }
  };
  const play = () => {
    if (launcher !== null) {
      act({ type: "setup", step: { do: "play", bot, launcher } });
    }
  };
  const toTest = () => {
    if (launcher === null) {
      return;
    }
    const isSame =
      saved?.launcher === launcher &&
      saved.version === version &&
      JSON.stringify(saved.instance) === JSON.stringify(instance);
    if (!isSame) {
      act({
        type: "setup",
        step: { do: "minecraft", is: { launcher, instance, version, workedAt: null } },
      });
    }
    setStep("test");
  };
  const back = () => {
    forget();
    setStep(step === "test" ? "needs" : "which");
  };

  const mark = `Step ${STEPS.indexOf(step) + 1} of ${STEPS.length}`;
  const frame = { name: "your-minecraft", title: "Your Minecraft", mark, onClose: close };

  if (step === "which" || launcher === null) {
    /** A program the person showed: the prototype takes the one this made-up PC has. */
    const shownProgram =
      launcher !== null && PROGRAMS.includes(launcher) && !found.includes(launcher)
        ? launcher
        : null;
    return (
      <Sheet
        {...frame}
        footer={
          <Button
            data-name="next"
            className="flex-1"
            disabled={launcher === null}
            onClick={() => setStep("needs")}
          >
            {launcher === null ? "Choose one" : "Next"}
          </Button>
        }
      >
        <StepHead
          key="which"
          title="Which Minecraft do you use?"
          line={
            bot === null
              ? "To play as a bot yourself, your own Minecraft joins it through this PC. That's set up once."
              : `To play as ${bot}, your own Minecraft joins it through this PC. That's set up once.`
          }
        />
        <p data-name="own-account-stays">
          Whichever account your launcher is signed in with, you'll play as {bot ?? "your bot"}.
        </p>
        <div className="flex flex-col gap-2">
          <p data-name="found-launchers" className="text-muted-foreground">
            {found.length === 0
              ? "afkfleet found no launcher on this PC. That doesn't mean there's none: some leave no trace."
              : found.length === 1
                ? "Found on this PC:"
                : "Found on this PC, the easiest first:"}
          </p>
          {found.map((one) => (
            <ChoiceCard
              key={one}
              title={launchers[one].name}
              about={launchers[one].line}
              chosen={launcher === one}
              onChoose={() => take(one)}
            />
          ))}
          {/* What follows wasn't found: it stands under a line of its own. */}
          {found.length === 0 ? null : (
            <p data-name="not-found-launchers" className="text-muted-foreground">
              Yours isn't there?
            </p>
          )}
          {found.includes("prism") ? null : (
            <ChoiceCard
              title={
                shownProgram === null
                  ? "MultiMC, or Prism without an installer"
                  : launchers[shownProgram].name
              }
              about={
                shownProgram === null
                  ? "Show afkfleet its program once. Here: just press"
                  : `The program you showed afkfleet. ${launchers[shownProgram].line}`
              }
              chosen={shownProgram !== null}
              onChoose={() => take(has === "multimc" ? "multimc" : "prism")}
            />
          )}
          <ChoiceCard
            title="Mine isn't listed"
            about={`Any Minecraft ${version} works. ${launchers.other.line}`}
            chosen={launcher === "other"}
            onChoose={() => take("other")}
          />
        </div>
      </Sheet>
    );
  }

  const { needs } = launchers[launcher];
  const isReady = (needs !== "instance" && needs !== "profile") || isTold(instance);
  const isPicked = names !== null && names.length > 0 && instance?.by !== "name";

  if (step === "needs") {
    return (
      <Sheet
        {...frame}
        footer={
          <>
            <Button variant="outline" onClick={back}>
              Back
            </Button>
            <Button data-name="next" className="flex-1" disabled={!isReady} onClick={toTest}>
              {isReady ? "Next" : isPicked ? "Choose one" : "Type its name first"}
            </Button>
          </>
        }
      >
        {isOld && saved !== null ? (
          <p data-name="old-version" className="surface-alert">
            <span className="font-semibold">The bots play on Minecraft {version} now.</span>{" "}
            {minecraftLine(saved)} was set up for {saved.version}.
          </p>
        ) : null}
        <Needs
          launcher={launcher}
          instance={instance}
          onInstance={setInstance}
          isAgain={isOld && saved?.launcher === launcher}
        />
      </Sheet>
    );
  }

  const awaited = mine !== null && isAwaited(mine) ? mine : null;
  const worked = mine?.state === "works";
  const failure = mine === null ? null : failureOf(mine);
  const again = (
    <Button
      key="test"
      data-name="test-it"
      className="flex-1"
      variant={failure !== null && isVersion(failure) ? "outline" : "default"}
      onClick={play}
    >
      {failure !== null ? "Try again" : bot === null ? "Test it" : `Play as ${bot}`}
    </Button>
  );
  const keepWaiting = (isMain: boolean) => (
    <Button
      key="keep"
      data-name="keep-waiting"
      className="flex-1"
      variant={isMain ? "default" : "outline"}
      onClick={() => act({ type: "setup", step: { do: "keep-waiting" } })}
    >
      Keep waiting
    </Button>
  );
  return (
    <Sheet
      {...frame}
      footer={
        awaited !== null ? (
          <Button
            key="cancel"
            data-name="cancel-waiting"
            variant="outline"
            className="flex-1"
            onClick={forget}
          >
            Cancel
          </Button>
        ) : worked ? (
          <Button key="done" data-name="done" className="flex-1" onClick={close}>
            Done
          </Button>
        ) : failure !== null && isVersion(failure) ? (
          <>
            {again}
            <Button
              key="other"
              data-name="other-version"
              className="flex-1"
              onClick={() => {
                setInstance(null);
                back();
              }}
            >
              {otherVersionWords(launcher, version)}
            </Button>
          </>
        ) : (
          <>
            <Button variant="outline" onClick={back}>
              Back
            </Button>
            {failure !== "nothing" ? (
              again
            ) : isDirect(launcher) ? (
              <>
                {keepWaiting(false)}
                {again}
              </>
            ) : (
              // The person starts the game themselves: there's nothing the app could do again.
              keepWaiting(true)
            )}
          </>
        )
      }
    >
      <Connection game={mine} />
      {mine === null || mine.state === "playing" ? (
        <BeforeTest launcher={launcher} bot={bot} onSkip={close} />
      ) : (
        <Test
          game={mine}
          instance={instance}
          onByHand={() => {
            forget();
            take("other");
            setStep("needs");
          }}
        />
      )}
    </Sheet>
  );
}

/** The second step: what the launcher `launcher` needs once. */
function Needs({
  launcher,
  instance,
  onInstance,
  isAgain,
}: {
  launcher: LauncherId;
  instance: Instance | null;
  onInstance: (instance: Instance | null) => void;
  /** It was done for an older version: what they know by now is left out. */
  isAgain: boolean;
}) {
  const { world } = useWorld();
  const version = botsVersion(world);
  const { short, needs, also, what, none } = launchersAt(version)[launcher];
  if (needs === "entry") {
    return (
      <ServerEntry
        key={`needs ${launcher}`}
        launcher={launcher}
        version={version}
        isAgain={isAgain}
      />
    );
  }
  return (
    <>
      <StepHead
        key={`needs ${launcher}`}
        title={
          needs === "version"
            ? `Choose ${version} in ${short}`
            : needs === "profile"
              ? "Which profile?"
              : "Which instance?"
        }
        {...(what === undefined
          ? {}
          : {
              line: `${isAgain ? "" : `${what} `}It has to be one with ${version}, the version the bots play on.`,
            })}
      />
      {/* What's done in the launcher comes before the choice, which "Next" waits for: under it, it could lie
          below the window's edge while "Next" is lit already. */}
      {also === undefined ? null : (
        <div data-name="in-the-launcher" data-todo className="flex flex-col gap-2">
          <p>{also}</p>
          {launcher === "atlauncher" ? (
            <CopyValue name="entry-address" label="Server Address" value={LOCAL_ADDRESS} />
          ) : null}
        </div>
      )}
      <InstanceChoice launcher={launcher} instance={instance} onChange={onInstance} />
      {none === undefined ? null : (
        <p data-name="no-instance" className="text-muted-foreground">
          {none}
        </p>
      )}
    </>
  );
}

/** The third step before anything is started. */
function BeforeTest({
  launcher,
  bot,
  onSkip,
}: {
  launcher: LauncherId;
  bot: string | null;
  onSkip: () => void;
}) {
  const { world } = useWorld();
  const version = botsVersion(world);
  const { short } = launchersAt(version)[launcher];
  const direct = isDirect(launcher);
  const how = direct
    ? `afkfleet starts ${short}, and your Minecraft goes to ${LOCAL_ADDRESS} by itself.`
    : "Press the button below first. Then you start the game, and afkfleet waits until it arrives.";
  return (
    <>
      <StepHead
        key="before"
        title={bot === null ? "Test it" : `Play as ${bot}`}
        line={
          bot === null
            ? `${how} It needs no bot.`
            : `${how} The first one that arrives is you as ${bot}. Until then ${bot} goes on with its job.`
        }
      />
      {direct ? null : <EntryValues />}
      <div className="empty:hidden">
        <OpenLauncher launcher={launcher} version={version} />
      </div>
      {bot === null ? (
        <div className="flex flex-wrap items-center gap-x-3 gap-y-2 surface-quiet p-3">
          <p className="min-w-0 flex-1 basis-48">
            It's saved already. Without the test you only see it work, or not, when you want to
            play.
          </p>
          <Button data-name="skip-test" variant="outline" size="sm" onClick={onSkip}>
            Skip the test
          </Button>
        </div>
      ) : null}
    </>
  );
}

/** The third step while the game is on its way, and what came of it. */
function Test({
  game,
  instance,
  onByHand,
}: {
  game: GameRun;
  instance: Instance | null;
  onByHand: () => void;
}) {
  const { world } = useWorld();
  const version = botsVersion(world);
  if (isAwaited(game)) {
    return (
      <>
        <StepHead key="waiting" title={phaseWords(game, version)} />
        <Meanwhile game={game} />
      </>
    );
  }
  const failure = failureOf(game);
  if (failure === null) {
    return (
      <>
        <div data-name="it-works" className="flex items-start gap-2">
          <CheckIcon aria-hidden className="mt-1 size-4 shrink-0 text-success" />
          <StepHead
            key="works"
            title={`It works. Your Minecraft arrived as ${gameNameOf(world)}.`}
            line="The game now shows its own page “Failed to connect to the server”, with afkfleet's line on it. That's right: the test had no bot to go to."
          />
        </div>
        <FailedToConnect line="afkfleet: this works. You can close Minecraft or leave it open." />
      </>
    );
  }
  const { what, tries } = endWords(game, failure, { version, instance });
  return (
    <>
      <div data-name="test-failed" className="flex flex-col gap-3">
        <StepHead key={failure} title={what} line={tries} />
      </div>
      {failure === "nothing" && isDirect(game.launcher) ? (
        <div className="flex flex-col items-start gap-2 rule-t pt-3">
          <p className="text-muted-foreground">
            It also works by hand: you add a server in Minecraft once, and pick it there.
          </p>
          <Button data-name="by-hand" variant="outline" size="sm" onClick={onByHand}>
            Do it by hand
          </Button>
        </div>
      ) : null}
    </>
  );
}
