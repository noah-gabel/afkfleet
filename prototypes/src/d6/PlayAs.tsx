// "Play as this bot" (D6): the button turns into how far the person's own game is, in its place, with
// Cancel beside it. Under the head of the bot's page stands what to do meanwhile, what went wrong, or that
// they're playing: that's a stub, since the takeover's own screens are another topic. The bot goes on with
// its job until a game has really arrived.
import { GamepadIcon, TriangleAlertIcon } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useAppWindow } from "../frame/window";
import { Become } from "../shared/motion/Become";
import { Button, Panel } from "../shared/ui";
import { BOTS_VERSION } from "../shared/world/jobs";
import { failureOf, isAwaited } from "../shared/world/setup";
import type { Bot } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { Meanwhile, phaseWords } from "./Waiting";
import { endWords } from "./words";
import { YourMinecraft } from "./YourMinecraft";

export function PlayAs({ bot }: { bot: Bot }) {
  const { world, act } = useWorld();
  const { note } = useAppWindow();
  const [asking, setAsking] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  const game = world.setup?.game ?? null;
  const known = world.setup?.minecraft ?? null;
  const isTaken = bot.state === "taken";
  // The game that arrived closed the sheet for good: handing the bot back doesn't open it again.
  useEffect(() => {
    if (isTaken) {
      setAsking(false);
    }
  }, [isTaken]);
  if (isTaken) {
    return null;
  }
  const mine = game?.bot === bot.name ? game : null;
  // While it's set up in the sheet, the sheet says how far it is.
  const awaited = !asking && mine !== null && isAwaited(mine) ? mine : null;
  const press = () => {
    if (awaited !== null) {
      return;
    }
    const isJoining = bot.state === "starting" || bot.state === "reconnecting";
    if (isJoining && known === null && game === null) {
      // It needs no bot, and takes longer than joining does.
      setAsking(true);
    } else if (bot.state !== "online") {
      note(
        isJoining
          ? `${bot.name} is just joining. You can play as it in a moment.`
          : `${bot.name} isn't online. You can play as it once it is.`,
      );
    } else if (game?.state === "playing") {
      note(`You're playing as ${game.bot}. Hand it back first.`);
    } else if (game !== null && isAwaited(game)) {
      note(
        `Your Minecraft is on its way${game.bot === null ? "" : ` to ${game.bot}`}. Cancel that first.`,
      );
    } else if (known === null) {
      setAsking(true);
    } else {
      act({ type: "setup", step: { do: "play", bot: bot.name, launcher: known.launcher } });
    }
  };
  return (
    <>
      <Button
        ref={button}
        data-name="play-as"
        variant="outline"
        aria-disabled={awaited !== null}
        className={awaited === null ? undefined : "text-muted-foreground"}
        onClick={press}
      >
        <Become as={awaited === null ? "play" : awaited.state} back={awaited === null}>
          {awaited === null ? (
            <>
              <GamepadIcon aria-hidden />
              Play as this bot
            </>
          ) : (
            phaseWords(awaited)
          )}
        </Become>
      </Button>
      {awaited === null ? null : (
        <Button
          data-name="cancel-waiting"
          variant="outline"
          onClick={() => {
            act({ type: "setup", step: { do: "play-over" } });
            button.current?.focus({ preventScroll: true });
          }}
        >
          Cancel
        </Button>
      )}
      {asking ? <YourMinecraft bot={bot.name} onClose={() => setAsking(false)} /> : null}
    </>
  );
}

export function Game({ bot }: { bot: Bot }) {
  const { world, act } = useWorld();
  const [changing, setChanging] = useState(false);
  const game = world.setup?.game ?? null;
  const mine = game?.bot === bot.name ? game : null;
  const failure = mine === null ? null : failureOf(mine);
  return (
    <>
      {mine?.state === "playing" ? <Playing bot={bot} /> : null}
      {mine !== null && isAwaited(mine) ? (
        <Panel name="on-its-way" title="Your Minecraft is on its way">
          <Meanwhile game={mine} />
          <p className="mt-2 text-muted-foreground">
            {bot.name} goes on with its job until your game has arrived.
          </p>
        </Panel>
      ) : null}
      {mine !== null && failure !== null ? (
        <Failed
          bot={bot}
          {...endWords(mine.launcher, failure)}
          onAgain={() =>
            act({ type: "setup", step: { do: "play", bot: bot.name, launcher: mine.launcher } })
          }
          onChange={() => {
            act({ type: "setup", step: { do: "play-over" } });
            setChanging(true);
          }}
        />
      ) : null}
      {changing ? <YourMinecraft bot={bot.name} onClose={() => setChanging(false)} /> : null}
    </>
  );
}

/** The person is in the game as `bot`. What the app shows meanwhile isn't this topic's. */
function Playing({ bot }: { bot: Bot }) {
  const { act } = useWorld();
  return (
    <Panel name="playing" title={`You're playing as ${bot.name}`}>
      <div className="flex flex-col items-start gap-3">
        <p>
          Minecraft {BOTS_VERSION} reached afkfleet. The bot's job waits until you hand {bot.name}{" "}
          back; closing the game does that too.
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

/** No game arrived: why, what to try, and the ways on. */
function Failed({
  bot,
  what,
  tries,
  onAgain,
  onChange,
}: {
  bot: Bot;
  what: string;
  tries: string;
  onAgain: () => void;
  onChange: () => void;
}) {
  const { act } = useWorld();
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
        <Button data-name="try-again" size="sm" onClick={onAgain}>
          Try again
        </Button>
        <Button data-name="change-minecraft" variant="outline" size="sm" onClick={onChange}>
          Change your Minecraft
        </Button>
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
