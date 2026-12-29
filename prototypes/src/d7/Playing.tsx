// Playing as a bot, as every option has it: the one button that begins it, says how far it is and gives the bot
// back, and one place for what's said meanwhile. That place opens with the person's own press, keeps its height
// from "Waiting for your Minecraft…" to what came of it, and closes when they've read it, so a game that
// arrives or ends moves nothing (D2-8). When somebody else plays, no such place opens: the words that are there
// anyway change.
import { GamepadIcon, TriangleAlertIcon, Undo2Icon, XIcon } from "lucide-react";
import {
  createContext,
  type ReactNode,
  useContext,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { useSpotHere } from "../d3/a/useSpotHere";
import { Failed, usePlay } from "../d6/PlayAs";
import { Meanwhile, phaseWords } from "../d6/Waiting";
import { Confirm } from "../d9/Confirm";
import { useRoom } from "../frame/page";
import { useManages } from "../frame/rights";
import { usePlayingWay, useViewSwitches } from "../frame/view";
import { NOT_HERE, useAppWindow } from "../frame/window";
import { Become } from "../shared/motion/Become";
import { useShell } from "../shared/shell";
import { Button, cx } from "../shared/ui";
import { isLost } from "../shared/world/facts";
import { botsVersion } from "../shared/world/jobs";
import { failureOf, isAwaited, isDirect } from "../shared/world/setup";
import type { Bot } from "../shared/world/types";
import { PLAYED } from "../shared/world/viewing";
import { useWorld } from "../shared/world/world";
import { CHAT_NOTICE, lasted, resultOf, staysWhere, walksBack } from "./words";

/** On a bot's page: who's about to be sent out of the game, once "Take it back" was pressed. */
export const AskContext = createContext<{
  asked: string | null;
  ask: (by: string | null) => void;
}>({ asked: null, ask: () => {} });

/** Whether the picture has the button and what's said, in place of the page's head (option A). */
export const OnPictureContext = createContext(false);
export function useIsOnPicture(): boolean {
  const [room] = useRoom();
  return useContext(OnPictureContext) && room === "view";
}

const isMine = (bot: Bot) => bot.state === "taken" && bot.playedBy === undefined;

/** Only one bot of the made-up fleet can really be played here. */
function usePress(bot: Bot, press: () => boolean): () => boolean {
  const { note } = useAppWindow();
  return () => {
    if (bot.name !== PLAYED) {
      note(`${NOT_HERE} Play as ${PLAYED} instead.`);
      return false;
    }
    return press();
  };
}

/**
 * For so long after the button has become another one, in real milliseconds, a press on it does nothing: it
 * was meant for the button that stood there, which can go by itself when a game ends.
 */
const TOO_SOON = 700;
function useTooSoon(is: string): () => boolean {
  const last = useRef({ is, at: Number.NEGATIVE_INFINITY });
  useLayoutEffect(() => {
    if (last.current.is !== is) {
      last.current = { is, at: performance.now() };
    }
  }, [is]);
  return () => performance.now() - last.current.at < TOO_SOON;
}

/** The button, wherever it stands: over the picture in option A, in the page's head in the others. */
export function PlayButton({ bot }: { bot: Bot }) {
  const { world, act } = useWorld();
  const { awaited, press: play, cancel, sheet } = usePlay(bot);
  const press = usePress(bot, play);
  const { asked, ask } = useContext(AskContext);
  const button = useRef<HTMLButtonElement>(null);
  const mine = isMine(bot);
  const theirs = bot.state === "taken" && !mine;
  const is = mine ? "back" : theirs ? "take" : awaited === null ? "play" : awaited.state;
  const isTooSoon = useTooSoon(mine ? "back" : theirs ? "take" : "play");
  return (
    <span className="flex flex-col items-stretch gap-0.5">
      <span className="flex flex-wrap justify-end gap-2">
        <Button
          ref={button}
          data-name={mine ? "give-back" : theirs ? "take-back" : "play-as"}
          variant={mine ? "default" : "outline"}
          aria-disabled={awaited !== null}
          aria-expanded={theirs ? asked !== null : undefined}
          disabled={isLost(world)}
          className={awaited === null ? undefined : "text-muted-foreground"}
          onClick={() => {
            if (isTooSoon()) {
              return;
            }
            if (mine) {
              act({ type: "view", step: { do: "give-back" } });
            } else if (theirs) {
              ask(asked === null ? (bot.playedBy ?? null) : null);
            } else if (awaited === null) {
              press();
            }
          }}
        >
          <Become as={is} back={is === "play"}>
            {mine ? (
              <>
                <Undo2Icon aria-hidden />
                Give it back
              </>
            ) : theirs ? (
              "Take it back"
            ) : awaited === null ? (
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
      </span>
      {/* It's no Bedrock game that's needed, and nobody would guess that (T-7). Its place stays while somebody
          plays: Stop beside it must not move under a hand. */}
      {bot.edition === "bedrock" ? (
        <span
          data-name="play-with-java"
          className={cx(
            "self-end text-note text-muted-foreground",
            (mine || theirs) && "invisible",
          )}
        >
          with Minecraft: Java Edition
        </span>
      ) : null}
      {sheet}
    </span>
  );
}

/** In the page's head: nothing while the picture has the button. */
export function HeadPlay({ bot }: { bot: Bot }) {
  return useIsOnPicture() ? null : <PlayButton bot={bot} />;
}

/** The same on its card. Its row is there whatever the bot does, so no card changes its height by itself. */
export function CardPlay({ bot }: { bot: Bot }) {
  const { world, act } = useWorld();
  const { openBot } = useShell();
  const manages = useManages()(bot);
  const { awaited, failed, press: play, sheet } = usePlay(bot, () => openBot(bot.name));
  const press = usePress(bot, play);
  const [sure, setSure] = useState(false);
  const mine = isMine(bot);
  const theirs = bot.state === "taken" && !mine;
  const button = (name: string, label: ReactNode, onClick: () => void, said?: string) => (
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
      {mine
        ? button(
            "give-back",
            "Give it back",
            () => {
              act({ type: "view", step: { do: "give-back" } });
              // What came of it is said on its page.
              openBot(bot.name);
            },
            `Give ${bot.name} back`,
          )
        : !manages
          ? null
          : theirs
            ? button("take-back", "Take it back", () => setSure(!sure), `Take ${bot.name} back`)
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
      {theirs && sure ? (
        <TakeBack bot={bot} by={bot.playedBy ?? null} onDone={() => setSure(false)} />
      ) : null}
      {sheet}
    </div>
  );
}

/** Whoever plays is in the middle of something, so it's said before it's done. */
function TakeBack({ bot, by, onDone }: { bot: Bot; by: string | null; onDone: () => void }) {
  const { act } = useWorld();
  return bot.state !== "taken" ? (
    <div
      data-name="given-already"
      className="flex items-center justify-between gap-3 surface-quiet p-3"
    >
      <p>
        {by ?? "Somebody"} has given {bot.name} back meanwhile.
      </p>
      <Button size="sm" variant="outline" onClick={onDone}>
        Close
      </Button>
    </div>
  ) : (
    <Confirm
      name="take-back-confirm"
      yes="Take it back"
      onYes={() => {
        act({ type: "view", step: { do: "take-back" } });
        onDone();
      }}
      onNo={onDone}
    >
      This ends {by ?? "their"}'s game at once. {bot.name} stays where {by ?? "they"} left it, and
      its job goes on if that's its spot.
    </Confirm>
  );
}

/** Whether something is said about the person's own game, or asked about somebody else's. */
function useSaid(bot: Bot) {
  const { world } = useWorld();
  const { asked, ask } = useContext(AskContext);
  const { view, setup } = world;
  const game = setup?.game?.bot === bot.name ? setup.game : null;
  // What came of it is told to who played, not to somebody else the bar shows the page to.
  const result =
    view !== null && bot.name === PLAYED && bot.sharedBy === null ? resultOf(bot, view) : null;
  return {
    game,
    failure: game === null ? null : failureOf(game),
    awaited: game !== null && isAwaited(game) ? game : null,
    play: isMine(bot) && view !== null ? view.play : null,
    result: isMine(bot) ? null : result,
    asked,
    ask,
  };
}

/** The bot's page is one calm screen while the person plays, and until they've read what came of it. */
export function useIsScreen(bot: Bot): boolean {
  const way = usePlayingWay();
  const { play, result } = useSaid(bot);
  return way === "screen" && (play !== null || result !== null);
}

/** Under the page's head; nothing while the picture says it (option A). */
export function Game({ bot }: { bot: Bot }) {
  return useIsOnPicture() ? null : <GameWords bot={bot} />;
}

/** All that's said about a game, in one place that's as high all the time. */
export function GameWords({ bot, onPicture = false }: { bot: Bot; onPicture?: boolean }) {
  const { world, act } = useWorld();
  const { after } = useViewSwitches();
  const { failure, awaited, game, play, result, asked, ask } = useSaid(bot);
  const place = cx(
    "relative surface-card",
    onPicture ? "pointer-events-auto max-h-full overflow-y-auto p-3" : "min-h-33 pad-card",
  );
  if (asked !== null) {
    return <TakeBack bot={bot} by={asked} onDone={() => ask(null)} />;
  }
  const leaves = after === "walks" ? walksBack(bot) : staysWhere(bot);
  if (awaited !== null) {
    return (
      <Words
        name="on-its-way"
        title="Your Minecraft is on its way"
        aside={
          <span className="text-note text-muted-foreground">
            <span className="font-mono">{lasted(world.clock - awaited.since)}</span> of 3:00
          </span>
        }
        className={place}
      >
        {isDirect(awaited.launcher) ? (
          <p>The game takes a minute to start. If it shows a welcome first, press Continue.</p>
        ) : (
          <Meanwhile game={awaited} />
        )}
        <p data-name="chat-notice">{CHAT_NOTICE}</p>
        <p className="text-muted-foreground">Its job goes on until you're in. {leaves}</p>
      </Words>
    );
  }
  if (game !== null && failure !== null) {
    return (
      // As high as what was said until then: it comes by itself, and must move nothing.
      <div className={cx("grid", !onPicture && "min-h-33")}>
        <Failed
          bot={bot}
          game={game}
          failure={failure}
          onChange={() => act({ type: "setup", step: { do: "play-over" } })}
        />
      </div>
    );
  }
  if (play !== null) {
    return (
      <Words name="playing" title={`You're playing as ${bot.name}`} className={place}>
        <PlayNow bot={bot} play={play} since={world.clock - play.since} />
        <p data-name="chat-notice">{CHAT_NOTICE}</p>
        {play.isDead || play.stalledAt !== null ? null : (
          <p className="text-muted-foreground">{leaves} Closing your game gives it back too.</p>
        )}
      </Words>
    );
  }
  return result === null ? null : <Over bot={bot} result={result} className={place} />;
}

type Play = NonNullable<NonNullable<ReturnType<typeof useWorld>["world"]["view"]>["play"]>;

/** How long they've played, and what the bot did before. */
export function PlayNow({ bot, play, since }: { bot: Bot; play: Play; since: number }) {
  return (
    <>
      <p data-name="play-lasts">
        For <span className="font-mono font-semibold">{lasted(since)}</span> now.{" "}
        {play.doing === "" || play.doing === "The job"
          ? "Its job waits"
          : `It was ${play.doing.toLowerCase()}, and its job waits`}{" "}
        until you give it back.
      </p>
      {play.isDead ? (
        <p data-name="play-dead" role="status" className="font-semibold">
          {bot.name} is dead. Respawn in your game, or leave: then it comes back to life by itself.
        </p>
      ) : null}
      {play.stalledAt === null ? null : (
        <p data-name="play-stalled" role="status" className="font-semibold">
          Your game's connection has stalled. {bot.name} is given back in a few seconds.
        </p>
      )}
    </>
  );
}

function Words({
  name,
  title,
  aside,
  className,
  children,
}: {
  name: string;
  title: string;
  /** What changes all the time, which isn't read out. */
  aside?: ReactNode;
  className: string;
  children: ReactNode;
}) {
  return (
    <section data-name={name} data-key="game" aria-label={title} className={className}>
      <div className="mb-1 flex items-baseline justify-between gap-3">
        <h2 className="type-section">{title}</h2>
        {aside}
      </div>
      <div role="status" className="flex flex-col items-start gap-1">
        {children}
      </div>
    </section>
  );
}

/** What came of it, until it's read. */
export function Over({
  bot,
  result,
  className,
  onScreen = false,
}: {
  bot: Bot;
  result: NonNullable<ReturnType<typeof resultOf>>;
  className?: string;
  /** On the screen of its own, where the way back to the page is a button with its words. */
  onScreen?: boolean;
}) {
  const { act } = useWorld();
  const { press: play, sheet } = usePlay(bot);
  const setSpot = useSpotHere(bot);
  const { how, what, isWell, offersAgain, offersHere } = result;
  const read = () => act({ type: "view", step: { do: "read" } });
  return (
    <section
      data-name="game-over"
      data-after={result.after}
      data-key="game"
      aria-label={`What came of playing as ${bot.name}`}
      className={className}
    >
      <div className="flex items-start gap-2">
        {isWell ? null : (
          <TriangleAlertIcon aria-hidden className="mt-0.5 size-4 shrink-0 text-warning" />
        )}
        <div role="status" className="flex min-w-0 flex-1 flex-col gap-0.5">
          {how === null ? null : <p data-name="how-it-ended">{how}</p>}
          <p data-name="where-it-is" className="font-semibold">
            {what}
          </p>
        </div>
        {onScreen ? null : (
          <Button
            data-name="read-it"
            variant="ghost"
            size="icon-sm"
            aria-label="Close what came of your game"
            onClick={read}
          >
            <XIcon aria-hidden />
          </Button>
        )}
      </div>
      <div
        className={cx("mt-2.5 flex flex-wrap items-center gap-2 empty:hidden", !isWell && "pl-6")}
      >
        {offersAgain ? (
          <Button
            data-name="play-again"
            size="sm"
            onClick={() => {
              play();
            }}
          >
            Play again
          </Button>
        ) : null}
        {offersHere && setSpot !== null ? (
          <Button
            data-name="use-here"
            variant="outline"
            size="sm"
            onClick={() => {
              setSpot();
              act({ type: "view", step: { do: "new-spot" } });
            }}
          >
            Use where it stands now
          </Button>
        ) : null}
        {offersHere ? (
          <span className="min-w-0 flex-1 basis-40 text-note text-muted-foreground">
            That's its spot from then on, and its job goes on there.
          </span>
        ) : null}
        {onScreen ? (
          <Button
            data-name="read-it"
            variant={offersAgain ? "outline" : "default"}
            size="sm"
            onClick={read}
          >
            Back to its page
          </Button>
        ) : null}
      </div>
      {sheet}
    </section>
  );
}
