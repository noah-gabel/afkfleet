// "Play as this bot" (D6): the button turns into how far the person's own game is, in its place, with
// Cancel beside it. Under the head of the bot's page stands what to do meanwhile, what went wrong, or who's
// playing: that's a stub, since the takeover's own screens are another topic. The bot goes on with its job
// until a game has really arrived. A bot's card has the same button, and says who has the bot. Whoever plays can
// type any command, so it takes Manage (D6-3), and everybody with Manage can take a bot back (D6-4). Stop takes
// Control as ever, and says first whose game it ends (D6-27).
import { GamepadIcon, TriangleAlertIcon } from "lucide-react";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { Confirm } from "../d9/Confirm";
import { useManages } from "../frame/rights";
import { useAppWindow } from "../frame/window";
import { Become } from "../shared/motion/Become";
import { useShell } from "../shared/shell";
import { Button, Panel } from "../shared/ui";
import { isLost } from "../shared/world/facts";
import { botsVersion } from "../shared/world/jobs";
import {
  failureOf,
  type GameRun,
  gameNameOf,
  isAwaited,
  isDirect,
  isOutdated,
} from "../shared/world/setup";
import type { Bot } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { Meanwhile, phaseWords } from "./Waiting";
import { endWords, isVersion, otherVersionWords } from "./words";
import { type MinecraftStep, YourMinecraft } from "./YourMinecraft";

/** What a press on the button does, wherever it stands: it begins, asks first, or says why it can't. */
export function usePlay(bot: Bot, onArrived?: () => void) {
  const { world, act } = useWorld();
  const { note } = useAppWindow();
  const [asking, setAsking] = useState<MinecraftStep | null>(null);
  const { setup } = world;
  const game = setup?.game ?? null;
  const known = setup?.minecraft ?? null;
  const isTaken = bot.state === "taken";
  const arrived = useRef(onArrived);
  arrived.current = onArrived;
  // The game that arrived closed the sheet for good: handing the bot back doesn't open it again.
  useEffect(() => {
    if (isTaken && asking !== null) {
      setAsking(null);
      arrived.current?.();
    }
  }, [isTaken, asking]);
  const mine = game?.bot === bot.name ? game : null;
  /** Whether the game was started: then there's something to see on the bot's page. */
  const press = (): boolean => {
    const isJoining = bot.state === "starting" || bot.state === "reconnecting";
    // It needs no bot, and takes longer than joining does.
    const first: MinecraftStep | null =
      known === null ? "which" : setup !== null && isOutdated(setup) ? "needs" : null;
    if (isJoining && first !== null && game === null) {
      setAsking(first);
    } else if (bot.state !== "online") {
      note(
        isJoining
          ? `${bot.name} is just joining. You can play as it in a moment.`
          : bot.noRoom === true
            ? `${bot.name} waits for a free place in the fleet. You can play as it once it has one.`
            : `${bot.name} isn't online. You can play as it once it is.`,
      );
    } else if (game?.state === "playing") {
      note(`You're playing as ${game.bot}. Hand it back first.`);
    } else if (game !== null && isAwaited(game)) {
      note(
        `Your Minecraft is on its way${game.bot === null ? "" : ` to ${game.bot}`}. Cancel that first.`,
      );
    } else if (first !== null || known === null) {
      setAsking(first ?? "which");
    } else {
      act({ type: "setup", step: { do: "play", bot: bot.name, launcher: known.launcher } });
      return true;
    }
    return false;
  };
  return {
    /** The game on its way to this bot. While it's set up in the sheet, the sheet says how far it is. */
    awaited: asking === null && mine !== null && isAwaited(mine) ? mine : null,
    failed: asking === null && mine !== null && failureOf(mine) !== null,
    press,
    cancel: () => act({ type: "setup", step: { do: "play-over" } }),
    sheet:
      asking === null ? null : (
        <YourMinecraft bot={bot.name} at={asking} onClose={() => setAsking(null)} />
      ),
  };
}

export function PlayAs({ bot }: { bot: Bot }) {
  const { world } = useWorld();
  const { awaited, press, cancel, sheet } = usePlay(bot);
  const button = useRef<HTMLButtonElement>(null);
  if (bot.state === "taken") {
    return null;
  }
  return (
    <>
      <Button
        ref={button}
        data-name="play-as"
        variant="outline"
        aria-disabled={awaited !== null}
        disabled={isLost(world)}
        className={awaited === null ? undefined : "text-muted-foreground"}
        onClick={() => {
          if (awaited === null) {
            press();
          }
        }}
      >
        <Become as={awaited === null ? "play" : awaited.state} back={awaited === null}>
          {awaited === null ? (
            <>
              <GamepadIcon aria-hidden />
              Play as this bot
            </>
          ) : (
            phaseWords(awaited, botsVersion(world))
          )}
        </Become>
      </Button>
      {awaited === null ? null : (
        <Button
          data-name="cancel-waiting"
          variant="outline"
          onClick={() => {
            cancel();
            button.current?.focus({ preventScroll: true });
          }}
        >
          Cancel
        </Button>
      )}
      {sheet}
    </>
  );
}

/**
 * The same on its card. Its row is there whatever the bot does, so no card changes its height by itself. A
 * game that's on its way, and what came of it, is on the bot's page.
 */
export function CardPlay({ bot }: { bot: Bot }) {
  const { world, act } = useWorld();
  const { openBot } = useShell();
  const manages = useManages()(bot);
  // Who arrived, and what happens now, is on the bot's page.
  const { awaited, failed, press, sheet } = usePlay(bot, () => openBot(bot.name));
  const [sure, setSure] = useState(false);
  const isMine = bot.state === "taken" && bot.playedBy === undefined;
  const isTheirs = bot.state === "taken" && bot.playedBy !== undefined;
  const button = (
    name: string,
    label: ReactNode,
    onClick: () => void,
    said?: string,
  ): ReactNode => (
    <Button
      key={name}
      data-name={name}
      variant="outline"
      size="sm"
      className="relative"
      aria-label={said}
      disabled={isLost(world)}
      onClick={onClick}
    >
      {label}
    </Button>
  );
  return (
    <div data-name="card-play" className="flex min-h-7 flex-wrap items-center gap-2">
      {isMine
        ? button(
            "hand-back",
            "Hand it back",
            () => act({ type: "setup", step: { do: "hand-back" } }),
            `Hand ${bot.name} back`,
          )
        : isTheirs
          ? manages
            ? button("take-back", "Take it back", () => setSure(!sure), `Take ${bot.name} back`)
            : null
          : !manages
            ? null
            : awaited !== null || failed
              ? button(
                  "see-game",
                  awaited !== null
                    ? "Your Minecraft is on its way"
                    : "Your Minecraft didn't arrive",
                  () => openBot(bot.name),
                )
              : bot.state === "online"
                ? button(
                    "play-as",
                    <>
                      <GamepadIcon aria-hidden />
                      Play as this bot
                    </>,
                    () => {
                      if (press()) {
                        openBot(bot.name);
                      }
                    },
                    `Play as ${bot.name}`,
                  )
                : null}
      {isTheirs && sure ? <TakeBack bot={bot} onDone={() => setSure(false)} /> : null}
      {sheet}
    </div>
  );
}

/** Whoever plays is in the middle of something, so it's said before it's done. */
function TakeBack({ bot, onDone }: { bot: Bot; onDone: () => void }) {
  const { act } = useWorld();
  return (
    <Confirm
      name="take-back-confirm"
      yes="Take it back"
      onYes={() => {
        act({ type: "setup", step: { do: "take-back", bot: bot.name } });
        onDone();
      }}
      onNo={onDone}
    >
      This ends {bot.playedBy ?? "their"}'s game at once, and {bot.name} goes on with its job.
    </Confirm>
  );
}

/** What Stop does while somebody plays as `bot`: said first, and then it's stopped, with its job (D6-27). */
export function EndsGame({ bot, onDone }: { bot: Bot; onDone: () => void }) {
  const { act } = useWorld();
  return (
    <Confirm
      name="ends-game"
      yes="Stop it"
      onYes={() => {
        act({ type: "stop", bot: bot.name });
        onDone();
      }}
      onNo={onDone}
    >
      This ends {bot.playedBy === undefined ? "your" : `${bot.playedBy}'s`} game.
    </Confirm>
  );
}

export function Game({ bot }: { bot: Bot }) {
  const { world, act } = useWorld();
  const [changing, setChanging] = useState<MinecraftStep | null>(null);
  const game = world.setup?.game ?? null;
  const mine = game?.bot === bot.name ? game : null;
  const failure = mine === null ? null : failureOf(mine);
  const change = (at: MinecraftStep) => {
    act({ type: "setup", step: { do: "play-over" } });
    setChanging(at);
  };
  return (
    <>
      {mine?.state === "playing" ? <Playing bot={bot} /> : null}
      {bot.playedBy === undefined ? null : <SomebodyPlays bot={bot} by={bot.playedBy} />}
      {mine !== null && isAwaited(mine) ? (
        <Panel name="on-its-way" title="Your Minecraft is on its way">
          <Meanwhile game={mine} />
          <p className="mt-2 text-muted-foreground">
            {bot.name} goes on with its job until your game has arrived.
          </p>
        </Panel>
      ) : null}
      {mine !== null && failure !== null ? (
        <Failed bot={bot} game={mine} failure={failure} onChange={change} />
      ) : null}
      {changing === null ? null : (
        <YourMinecraft bot={bot.name} at={changing} onClose={() => setChanging(null)} />
      )}
    </>
  );
}

/** The person is in the game as `bot`. What the app shows meanwhile isn't this topic's. */
function Playing({ bot }: { bot: Bot }) {
  const { world, act } = useWorld();
  return (
    <Panel name="playing" title={`You're playing as ${bot.name}`}>
      <div className="flex flex-col items-start gap-3">
        <p>
          Your Minecraft arrived as {gameNameOf(world)}. You're playing as {bot.name}. Its job waits
          until you hand it back; closing the game does that too.
        </p>
        <p className="text-muted-foreground">
          What you see here while you play is another topic (D7), so this prototype ends here.
        </p>
        <Button
          data-name="hand-back"
          onClick={() => act({ type: "setup", step: { do: "hand-back" } })}
        >
          Hand it back
        </Button>
      </div>
    </Panel>
  );
}

/** Somebody else has it: everybody who sees the bot sees who, and whoever manages it can end that. */
function SomebodyPlays({ bot, by }: { bot: Bot; by: string }) {
  const [sure, setSure] = useState(false);
  const manages = useManages()(bot);
  return (
    <Panel name="somebody-plays" title={`${by} is playing as ${bot.name}`}>
      <div className="flex flex-col items-start gap-3">
        <p>
          Its job waits until {by} hands it back.{" "}
          {bot.sharedBy === null
            ? "It's your account, so you can take it back at any time."
            : manages
              ? `The account is ${bot.sharedBy}'s, and you manage it, so you can take it back at any time.`
              : `The account is ${bot.sharedBy}'s. Its owner and the fleet's admins can take it back.`}
        </p>
        {manages ? (
          <Button data-name="take-back" aria-expanded={sure} onClick={() => setSure(!sure)}>
            Take it back
          </Button>
        ) : null}
        {sure ? <TakeBack bot={bot} onDone={() => setSure(false)} /> : null}
      </div>
    </Panel>
  );
}

/** No game arrived: why, what to try, and the ways on. */
export function Failed({
  bot,
  game,
  failure,
  onChange,
}: {
  bot: Bot;
  game: GameRun;
  failure: NonNullable<ReturnType<typeof failureOf>>;
  onChange: (at: MinecraftStep) => void;
}) {
  const { world, act } = useWorld();
  const version = botsVersion(world);
  const { what, tries } = endWords(game, failure, {
    version,
    instance: world.setup?.minecraft?.instance ?? null,
  });
  const wrongVersion = isVersion(failure);
  const byHand = !isDirect(game.launcher);
  return (
    <div
      data-name="play-failed"
      data-key="play-failed"
      role="status"
      className="relative flex flex-wrap items-start gap-2 surface-alert"
    >
      <TriangleAlertIcon aria-hidden className="mt-0.5 size-4 shrink-0 text-warning" />
      <div className="flex min-w-0 flex-1 basis-56 flex-col gap-0.5">
        <p className="font-semibold">{what}</p>
        <p>{tries}</p>
        <p className="text-muted-foreground">{bot.name} went on with its job all the time.</p>
      </div>
      <div className="flex flex-wrap gap-2">
        {wrongVersion ? (
          <Button data-name="other-version" size="sm" onClick={() => onChange("needs")}>
            {otherVersionWords(game.launcher, version)}
          </Button>
        ) : null}
        {failure === "nothing" ? (
          <Button
            data-name="keep-waiting"
            variant={byHand ? "default" : "outline"}
            size="sm"
            onClick={() => act({ type: "setup", step: { do: "keep-waiting" } })}
          >
            Keep waiting
          </Button>
        ) : null}
        {failure === "nothing" && byHand ? null : (
          <Button
            data-name="try-again"
            variant={wrongVersion ? "outline" : "default"}
            size="sm"
            onClick={() =>
              act({ type: "setup", step: { do: "play", bot: bot.name, launcher: game.launcher } })
            }
          >
            Try again
          </Button>
        )}
        {wrongVersion ? null : (
          <Button
            data-name="change-minecraft"
            variant="outline"
            size="sm"
            onClick={() => onChange("which")}
          >
            Change your Minecraft
          </Button>
        )}
        <Button
          data-name="leave-it"
          variant="outline"
          size="sm"
          onClick={() => act({ type: "setup", step: { do: "play-over" } })}
        >
          Close
        </Button>
      </div>
    </div>
  );
}
