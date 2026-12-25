// "Your Minecraft" (D6): which launcher, what that one needs, and the test. It's the same sheet wherever
// it's asked: from the first run, from Profile, or from the first "Play as this bot", where the first game
// that arrives takes the bot's place straight away.
import { CheckIcon } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { usePc } from "../frame/pc";
import { Sheet } from "../shared/Sheet";
import { StepHead } from "../shared/StepHead";
import { Button, ChoiceCard } from "../shared/ui";
import { BOTS_VERSION } from "../shared/world/jobs";
import {
  failureOf,
  type GameRun,
  type Instance,
  isAwaited,
  isDirect,
  type LauncherId,
  LOCAL_ADDRESS,
} from "../shared/world/setup";
import { useWorld } from "../shared/world/world";
import { InstanceChoice, waysOf } from "./Instance";
import { CopyValue, ServerEntry } from "./ServerEntry";
import { Meanwhile, phaseWords } from "./Waiting";
import { endWords, FOUND, LAUNCHERS } from "./words";

type Step = "which" | "needs" | "test";
const STEPS: readonly Step[] = ["which", "needs", "test"];

export function YourMinecraft({
  bot = null,
  testing = false,
  onClose,
}: {
  /** Whose place the first game takes; null where it's only set up. */
  bot?: string | null;
  /** It's set up already, and the test has begun. */
  testing?: boolean;
  onClose: () => void;
}) {
  const { world, act } = useWorld();
  const { has, way } = usePc();
  const found = FOUND[has];
  const saved = world.setup?.minecraft ?? null;
  const game = world.setup?.game ?? null;
  const mine = game?.bot === bot ? game : null;
  const [only, ...others] = found;
  const [launcher, setLauncher] = useState<LauncherId | null>(
    saved?.launcher ?? (others.length === 0 ? (only ?? null) : null),
  );
  const [instance, setInstance] = useState<Instance | null>(saved?.instance ?? null);
  const [step, setStep] = useState<Step>(testing ? "test" : "which");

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
      saved?.launcher === launcher && JSON.stringify(saved.instance) === JSON.stringify(instance);
    if (!isSame) {
      act({
        type: "setup",
        step: { do: "minecraft", is: { launcher, instance, workedAt: null } },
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
        <p data-name="found-launchers" className="text-muted-foreground">
          {found.length === 0
            ? "afkfleet found no launcher on this PC. That doesn't mean there's none: some leave no trace."
            : found.length === 1
              ? "Found on this PC:"
              : "Found on this PC, the easiest first:"}
        </p>
        <div className="flex flex-col gap-2">
          {found.map((one) => (
            <ChoiceCard
              key={one}
              title={LAUNCHERS[one].name}
              about={LAUNCHERS[one].line}
              chosen={launcher === one}
              onChoose={() => take(one)}
            />
          ))}
          <ChoiceCard
            title="Mine isn't listed"
            about={`Any Minecraft ${BOTS_VERSION} works. ${LAUNCHERS.other.line}`}
            chosen={launcher === "other"}
            onChoose={() => take("other")}
          />
        </div>
      </Sheet>
    );
  }

  const { needs } = LAUNCHERS[launcher];
  const wantsInstance = needs === "instance" || needs === "profile";

  if (step === "needs") {
    return (
      <Sheet
        {...frame}
        footer={
          <>
            <Button variant="outline" onClick={back}>
              Back
            </Button>
            <Button
              data-name="next"
              className="flex-1"
              disabled={wantsInstance && instance === null}
              onClick={toTest}
            >
              {wantsInstance && instance === null
                ? waysOf(launcher, way) === "shortcut"
                  ? "Drop the shortcut first"
                  : waysOf(launcher, way) === "name"
                    ? "Type its name first"
                    : "Drop a shortcut or type a name"
                : "Next"}
            </Button>
          </>
        }
      >
        <Needs
          launcher={launcher}
          instance={instance}
          onInstance={setInstance}
          onProgram={() => take("prism")}
        />
      </Sheet>
    );
  }

  const awaited = mine !== null && isAwaited(mine) ? mine : null;
  const worked = mine?.state === "works";
  const failed = mine !== null && failureOf(mine) !== null;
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
        ) : (
          <>
            <Button variant="outline" onClick={back}>
              Back
            </Button>
            <Button key="test" data-name="test-it" className="flex-1" onClick={play}>
              {failed ? "Try again" : bot === null ? "Test it" : `Play as ${bot}`}
            </Button>
          </>
        )
      }
    >
      {mine === null || mine.state === "playing" ? (
        <BeforeTest launcher={launcher} bot={bot} onSkip={close} />
      ) : (
        <Test
          game={mine}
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
  onProgram,
}: {
  launcher: LauncherId;
  instance: Instance | null;
  onInstance: (instance: Instance | null) => void;
  /** The person showed the app Prism's program, which it hadn't found. */
  onProgram: () => void;
}) {
  const { way } = usePc();
  const { name, short, needs, also } = LAUNCHERS[launcher];
  if (needs === "entry") {
    return (
      <>
        <StepHead
          key={`needs ${launcher}`}
          title="Add a server in Minecraft"
          line={
            launcher === "official"
              ? `The ${name} can't be told where to go, so the game remembers it. You do this once.`
              : "The game remembers where to go. You do this once."
          }
        />
        <ServerEntry />
        {launcher === "other" ? (
          <div className="flex flex-col items-start gap-2 rule-t pt-3">
            <p className="text-muted-foreground">
              Is it Prism without an installer? Show afkfleet its program, and it starts with one
              click.
            </p>
            <Button data-name="choose-program" variant="outline" size="sm" onClick={onProgram}>
              Choose its program
            </Button>
          </div>
        ) : null}
      </>
    );
  }
  const ways = waysOf(launcher, way);
  return (
    <>
      <StepHead
        key={`needs ${launcher}`}
        title={
          needs === "version"
            ? `Choose ${BOTS_VERSION} in ${short}`
            : needs === "profile"
              ? "Which profile?"
              : "Which instance?"
        }
        {...(needs === "version"
          ? {}
          : {
              line: `One with ${BOTS_VERSION}, the version the bots play on. afkfleet never opens a launcher's folder, so it can't look by itself.`,
            })}
      />
      {ways === null ? null : (
        <InstanceChoice launcher={launcher} way={ways} instance={instance} onChange={onInstance} />
      )}
      {also === undefined ? null : <p>{also}</p>}
      {launcher === "atlauncher" ? (
        <CopyValue name="entry-address" label="Server Address" value={LOCAL_ADDRESS} />
      ) : null}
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
  const { short } = LAUNCHERS[launcher];
  const how = isDirect(launcher)
    ? `afkfleet starts ${short}, and your Minecraft goes to ${LOCAL_ADDRESS} by itself.`
    : "You start the game, and afkfleet waits until it arrives.";
  return bot === null ? (
    <>
      <StepHead key="before" title="Test it" line={`${how} It needs no bot.`} />
      <div className="flex flex-col items-start gap-2 surface-quiet p-3">
        <p>
          It's saved already. Without the test you only see it work, or not, when you want to play.
        </p>
        <Button data-name="skip-test" variant="outline" size="sm" onClick={onSkip}>
          Skip the test
        </Button>
      </div>
    </>
  ) : (
    <StepHead
      key="before"
      title={`Play as ${bot}`}
      line={`${how} The first one that arrives is you as ${bot}. Until then ${bot} goes on with its job.`}
    />
  );
}

/** The third step while the game is on its way, and what came of it. */
function Test({ game, onByHand }: { game: GameRun; onByHand: () => void }) {
  if (isAwaited(game)) {
    return (
      <>
        <StepHead key="waiting" title={phaseWords(game)} />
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
            title={`It works. Minecraft ${BOTS_VERSION} reached afkfleet.`}
            line="The game shows this line and goes back to its menu:"
          />
        </div>
        <p data-name="game-line" className="surface-quiet p-3 font-mono text-note">
          afkfleet: this works. You can close Minecraft or leave it open.
        </p>
      </>
    );
  }
  const { what, tries } = endWords(game.launcher, failure);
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
