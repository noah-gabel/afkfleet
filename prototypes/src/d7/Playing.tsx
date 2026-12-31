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
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { SpotHere, useHasSpotHere } from "../d3/a/SpotHere";
import { useSwitches, useTold } from "../d4/told";
import { Failed, usePlay } from "../d6/PlayAs";
import { Meanwhile } from "../d6/Waiting";
import { launchersAt } from "../d6/words";
import { Confirm } from "../d9/Confirm";
import { useRoom } from "../frame/page";
import { usePc } from "../frame/pc";
import { useManages } from "../frame/rights";
import { usePlayingWay, useViewSwitches } from "../frame/view";
import { NOT_HERE, useAppWindow } from "../frame/window";
import { Become } from "../shared/motion/Become";
import { useShell } from "../shared/shell";
import { Button, cx } from "../shared/ui";
import { cannotPut, cannotTake, isLost } from "../shared/world/facts";
import { botsVersion } from "../shared/world/jobs";
import { failureOf, isAwaited, isDirect } from "../shared/world/setup";
import type { Bot } from "../shared/world/types";
import { GAME_NAME, isNotYet, NOT_PLAYED, PLAYED, type Play } from "../shared/world/viewing";
import { useWorld } from "../shared/world/world";
import { useTooSoon } from "./useTooSoon";
import {
  CHAT_NOTICE,
  IF_YOU_DIE,
  lasted,
  NOTICE_GAMES,
  ONLY_CHESTS,
  type Reader,
  type Result,
  resultOf,
  staysWhere,
  WHO_YOU_ARE,
  walksBack,
} from "./words";

const TOOL = "Sweet berries";

/** What's asked under the page's head after a press in it, where one answer needs the page's width. */
export interface Asking {
  /** Who's about to be sent out of the game, once "Take it back" was pressed. */
  asked: string | null;
  ask: (by: string | null) => void;
  /** What begins a game as a Bedrock bot, once it's known that it takes Java Edition (tuning panel). */
  java: { play: () => void } | null;
  askJava: (java: { play: () => void } | null) => void;
}
export const AskContext = createContext<Asking>({
  asked: null,
  ask: () => {},
  java: null,
  askJava: () => {},
});

/** Whether `bot` is the person's now, or about to be: their game is on its way to it. */
export function useIsTheirGame(bot: Bot): boolean {
  const game = useWorld().world.setup?.game ?? null;
  return isPlayedByMe(bot) || (game?.bot === bot.name && isAwaited(game));
}

/** What had the focus went by itself, with what stood there: `ref`'s part follows it, and takes it on. */
function useFollows<T extends HTMLElement>() {
  const ref = useRef<T>(null);
  useEffect(() => {
    if (document.activeElement === document.body) {
      ref.current?.focus({ preventScroll: true });
    }
  }, []);
  return ref;
}

/** Whether the picture has the button, in place of the page's head (option A), and whether it's filled. */
export const OnPictureContext = createContext<{
  has: boolean;
  isFilled: boolean;
  onFilled: (is: boolean) => void;
}>({ has: false, isFilled: false, onFilled: () => {} });
export function useIsOnPicture(): boolean {
  const [room] = useRoom();
  return useContext(OnPictureContext).has && room === "view";
}
/** From this height of the app on the words fit on the picture in the page, and leave some of it to be seen. */
const TALL = 840;
/**
 * Whether it also has what's said about a game: once it fills the window, and on the page of a high one. In a
 * lower one the words would cover all of the picture, and stand over it in the page as in the other options.
 */
export function useSaysOnPicture(): boolean {
  const { layer } = useAppWindow();
  const { isFilled } = useContext(OnPictureContext);
  const [isTall, setTall] = useState(false);
  useLayoutEffect(() => {
    if (layer === null) {
      return;
    }
    const look = () => setTall(layer.clientHeight >= TALL);
    look();
    const watch = new ResizeObserver(look);
    watch.observe(layer);
    return () => watch.disconnect();
  }, [layer]);
  return useIsOnPicture() && (isFilled || isTall);
}

export const isPlayedByMe = (bot: Bot) => bot.state === "taken" && bot.playedBy === undefined;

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

/** The button, wherever it stands: over the picture in option A, in the page's head in the others. */
export function PlayButton({ bot }: { bot: Bot }) {
  const { world, act } = useWorld();
  const { awaited, press: play, sheet } = usePlay(bot);
  const { java, bedrock, free } = useViewSwitches();
  const { has } = usePc();
  const press = usePress(bot, play);
  const latest = useRef(press);
  latest.current = press;
  const { asked, ask, java: asksJava, askJava } = useContext(AskContext);
  const joining = world.view?.joining ?? null;
  const mine = isPlayedByMe(bot);
  const theirs = bot.state === "taken" && !mine;
  const is = mine
    ? "back"
    : theirs
      ? "take"
      : awaited === null
        ? "play"
        : joining === null
          ? awaited.state
          : "joining";
  const isTooSoon = useTooSoon(mine ? "back" : theirs ? "take" : "play");
  const isPointless =
    (java === "hides" && has === "nothing") || (free === "hides" && bot.noRoom === true);
  if (isPointless && is === "play") {
    // No Java Edition on this PC, or no place for the bot: a press could only say so.
    return null;
  }
  return (
    <span className="flex flex-col items-stretch gap-0.5">
      <span className="flex flex-wrap justify-end gap-2">
        <Button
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
              if (bot.edition === "bedrock" && bedrock === "asks") {
                askJava(asksJava === null ? { play: () => latest.current() } : null);
              } else {
                press();
              }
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
            ) : joining !== null ? (
              // Shorter than the notice says it: a wide button would make the page's head higher.
              `Waiting for the ${joining.what}…`
            ) : awaited.state === "starting" ? (
              "Starting your launcher…"
            ) : (
              "Waiting for your Minecraft…"
            )}
          </Become>
        </Button>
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

/** Asked before the first press does anything: nobody would guess that a Bedrock bot takes the other game. */
function JavaToo({ bot, onYes, onNo }: { bot: Bot; onYes: () => void; onNo: () => void }) {
  return (
    <Confirm name="java-too" yes="Play" onYes={onYes} onNo={onNo}>
      {bot.name} plays on Bedrock, but you play as it with Minecraft: Java Edition, which you need
      on this PC.
    </Confirm>
  );
}

/**
 * "Give it back" beside what's said of the game, where the picture that has the button lies under the window's
 * edge meanwhile (option A, in a small window). It comes by itself, where "Cancel" may just have been.
 */
function GiveBack() {
  const { world, act } = useWorld();
  const button = useFollows<HTMLButtonElement>();
  const isTooSoon = useTooSoon("back", true);
  return (
    <Button
      ref={button}
      data-name="give-back"
      disabled={isLost(world)}
      onClick={() => {
        if (!isTooSoon()) {
          act({ type: "view", step: { do: "give-back" } });
        }
      }}
    >
      <Undo2Icon aria-hidden />
      Give it back
    </Button>
  );
}

/** In the page's head: nothing while the picture has the button. */
export function HeadPlay({ bot }: { bot: Bot }) {
  const { view } = useWorld().world;
  const isOnPicture = useIsOnPicture();
  // Such a bot has no picture that could have the button.
  return isNotYet(bot, view) ? (
    <NotYet className="max-w-52 self-center" />
  ) : isOnPicture ? null : (
    <PlayButton bot={bot} />
  );
}

/** Where the button stands on a bot that can be played as. */
function NotYet({ className }: { className?: string }) {
  return (
    <p data-name="play-not-yet" className={cx("text-note text-muted-foreground", className)}>
      {NOT_PLAYED}.
    </p>
  );
}

/** The same on its card. Its row is there whatever the bot does, so no card changes its height by itself. */
export function CardPlay({ bot }: { bot: Bot }) {
  const { world, act } = useWorld();
  const { openBot } = useShell();
  const manages = useManages()(bot);
  const { awaited, failed, press: play, sheet } = usePlay(bot, () => openBot(bot.name));
  const press = usePress(bot, play);
  const { bedrock } = useViewSwitches();
  const [sure, setSure] = useState(false);
  const mine = isPlayedByMe(bot);
  const begin = () => {
    setSure(false);
    if (press()) {
      openBot(bot.name);
    }
  };
  const theirs = bot.state === "taken" && !mine;
  const isOut = isNotYet(bot, world.view);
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
      {isOut ? (
        // Whoever has less than Manage has no button here either.
        manages ? (
          <NotYet />
        ) : null
      ) : mine ? (
        button(
          "give-back",
          "Give it back",
          () => {
            act({ type: "view", step: { do: "give-back" } });
            // What came of it is said on its page.
            openBot(bot.name);
          },
          `Give ${bot.name} back`,
        )
      ) : !manages ? null : theirs ? (
        button("take-back", "Take it back", () => setSure(!sure), `Take ${bot.name} back`)
      ) : awaited !== null || failed ? (
        button(
          "see-game",
          awaited !== null ? "Your Minecraft is on its way" : "Your Minecraft didn't arrive",
          () => openBot(bot.name),
        )
      ) : bot.state === "online" ? (
        button(
          "play-as",
          <>
            <GamepadIcon aria-hidden />
            Play as this bot
          </>,
          bot.edition === "bedrock" && bedrock === "asks" ? () => setSure(!sure) : begin,
          `Play as ${bot.name}`,
        )
      ) : null}
      {theirs && sure ? (
        <TakeBack bot={bot} by={bot.playedBy ?? null} onDone={() => setSure(false)} />
      ) : sure && bot.state === "online" ? (
        <JavaToo bot={bot} onYes={begin} onNo={() => setSure(false)} />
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
      its job goes on {bot.turns?.plan.post === undefined ? "there" : "if that's its spot"}.
    </Confirm>
  );
}

/** Who reads what's said of a game. */
function useReader(bot: Bot): Reader {
  const { world } = useWorld();
  const { worlds } = useViewSwitches();
  return {
    me: world.me,
    clock: world.clock,
    manages: useManages()(bot),
    isNamed: worlds === "named",
  };
}

/** What came of the last game, for whoever played it; null where there's nothing to say. */
export function useResult(bot: Bot): Result | null {
  const { view } = useWorld().world;
  const reader = useReader(bot);
  return view === null || bot.name !== PLAYED || isPlayedByMe(bot)
    ? null
    : resultOf(bot, view, reader);
}

/** Whether something is said about the person's own game, or asked about somebody else's. */
function useSaid(bot: Bot) {
  const { world } = useWorld();
  const { asked, ask, java, askJava } = useContext(AskContext);
  const result = useResult(bot);
  const { view, setup } = world;
  const game = setup?.game?.bot === bot.name ? setup.game : null;
  return {
    game,
    failure: game === null ? null : failureOf(game),
    awaited: game !== null && isAwaited(game) ? game : null,
    play: isPlayedByMe(bot) && view !== null ? view.play : null,
    result,
    asked,
    ask,
    java,
    askJava,
  };
}

/** The bot's page is one calm screen while the person plays, and until they've read what came of it. */
export function useIsScreen(bot: Bot): boolean {
  const way = usePlayingWay();
  const { own } = useViewSwitches();
  const { play, result } = useSaid(bot);
  return way === "screen" && own === "as-set" && (play !== null || result !== null);
}

/** Under the page's head; nothing while the picture says it (option A, in a large window). */
export function Game({ bot }: { bot: Bot }) {
  const { view } = useWorld().world;
  return useSaysOnPicture() || isNotYet(bot, view) ? null : <GameWords bot={bot} />;
}

/** All that's said about a game, in one place that's as high all the time. */
export function GameWords({ bot, onPicture = false }: { bot: Bot; onPicture?: boolean }) {
  const { world, act } = useWorld();
  const { after, notice } = useViewSwitches();
  const { failure, awaited, game, play, result, asked, ask, java, askJava } = useSaid(bot);
  const hasButton = !useIsOnPicture() || onPicture;
  const place = cx(
    "relative surface-card",
    onPicture
      ? "pointer-events-auto max-h-full overflow-y-auto p-3"
      : cx("pad-card", (result === null || !result.isOwn) && highOf(bot)),
  );
  if (asked !== null) {
    return <TakeBack bot={bot} by={asked} onDone={() => ask(null)} />;
  }
  if (java !== null && awaited === null && bot.state === "online") {
    return (
      <JavaToo
        bot={bot}
        onYes={() => {
          askJava(null);
          java.play();
        }}
        onNo={() => askJava(null)}
      />
    );
  }
  const { joining = null, joins = 0 } = world.view ?? {};
  const leaves = after === "walks" ? walksBack(bot) : staysWhere(bot);
  // While they play, this game counts already.
  const saysChat = notice === "always" || joins < NOTICE_GAMES + (play === null ? 0 : 1);
  if (awaited !== null) {
    const launcher = launchersAt(botsVersion(world))[awaited.launcher];
    return (
      <Words
        name="on-its-way"
        title={joining === null ? "Your Minecraft is on its way" : waitsFor(joining.what)}
        aside={
          <span className="flex items-center gap-3 text-note text-muted-foreground">
            {joining !== null ? null : (
              <span>
                <span className="font-mono">{lasted(world.clock - awaited.since)}</span>, and at
                3:00 afkfleet stops waiting
              </span>
            )}
            <Cancel bot={bot} />
          </span>
        }
        className={place}
      >
        {joining !== null ? (
          <p data-name="waits-for-the-job">
            Your Minecraft is there. A {joining.what} is never cut short: your game joins right
            after it.
          </p>
        ) : isDirect(awaited.launcher) ? (
          <p>
            Your launcher, {launcher.short}, starts the game, which takes a minute. If it shows a
            welcome first, press Continue.
          </p>
        ) : (
          <Meanwhile game={awaited} />
        )}
        <p data-name="who-you-are">
          {WHO_YOU_ARE(bot.name)} {IF_YOU_DIE(bot.name)}
        </p>
        {bot.edition === "bedrock" ? <p data-name="only-chests">{ONLY_CHESTS}</p> : null}
        <p className="text-muted-foreground">
          {saysChat ? <span data-name="chat-notice">{CHAT_NOTICE} </span> : null}
          Its job goes on until you're in. {leaves}
        </p>
      </Words>
    );
  }
  if (game !== null && failure !== null) {
    return (
      // As high as what was said until then: it comes by itself, and must move nothing.
      <Follows className={cx("grid outline-none", !onPicture && highOf(bot))}>
        <Failed
          bot={bot}
          game={game}
          failure={failure}
          onChange={() => act({ type: "setup", step: { do: "play-over" } })}
        />
      </Follows>
    );
  }
  if (play?.isLost === true) {
    // How it stands with their game isn't known here any more: only what will come of it.
    return (
      <Words name="playing" title={`You were playing as ${bot.name}`} className={place}>
        <Trouble bot={bot} play={play} />
      </Words>
    );
  }
  if (play !== null) {
    return (
      <Words
        name="playing"
        title={`You're playing as ${bot.name}`}
        aside={hasButton ? null : <GiveBack />}
        className={place}
      >
        <p data-name="play-lasts">
          For <span className="font-mono font-semibold">{lasted(world.clock - play.since)}</span>{" "}
          now. {didBefore(play.doing)}, and its job waits until you give it back.
        </p>
        <JoinedAs />
        <Trouble bot={bot} play={play} />
        {isInTrouble(play) ? null : (
          <p className="text-muted-foreground">
            {saysChat ? <span data-name="chat-notice">{CHAT_NOTICE} </span> : null}
            {leaves} Closing your game gives it back too.
          </p>
        )}
        {bot.edition === "bedrock" && !isInTrouble(play) ? (
          <p data-name="only-chests">{ONLY_CHESTS}</p>
        ) : null}
      </Words>
    );
  }
  return result === null ? null : <Over bot={bot} result={result} className={place} />;
}

function Follows({ className, children }: { className: string; children: ReactNode }) {
  const box = useFollows<HTMLDivElement>();
  return (
    <div ref={box} data-name="follows" tabIndex={-1} className={className}>
      {children}
    </div>
  );
}

/** Not beside the button, where it would make the page's head higher by itself. */
function Cancel({ bot }: { bot: Bot }) {
  const { cancel } = usePlay(bot);
  const button = useFollows<HTMLButtonElement>();
  return (
    <Button
      ref={button}
      data-name="cancel-waiting"
      variant="outline"
      size="sm"
      onClick={() => {
        const app = button.current?.closest('[data-slot="app-window"]');
        cancel();
        // On the picture it's only there again once this is drawn.
        requestAnimationFrame(() =>
          app?.querySelector<HTMLElement>('[data-name="play-as"]')?.focus({ preventScroll: true }),
        );
      }}
    >
      Cancel
    </Button>
  );
}

/**
 * As high as what's said before the game joins, which takes a line more on Bedrock: what's said while they play,
 * and what ends it without them, come by themselves and must move nothing.
 */
const highOf = ({ edition }: Bot): string => (edition === "bedrock" ? "min-h-49" : "min-h-43");

const waitsFor = (what: "sale" | "payout") => `Waiting for the ${what} to finish…`;

/** What the bot did until the person came: `It was selling`. */
export const didBefore = (doing: string): string =>
  doing === "" || doing === "The job" ? "It was at its job" : `It was ${doing.toLowerCase()}`;

/** Who joined: the app knows the name, and the person knows whether that's theirs. */
export function JoinedAs() {
  const { act } = useWorld();
  return (
    <div data-name="joined-as" className="flex flex-wrap items-center gap-x-3 gap-y-1">
      <p>
        Your Minecraft joined as <span className="font-mono font-semibold">{GAME_NAME}</span>.
      </p>
      <Button
        data-name="not-mine"
        variant="outline"
        size="sm"
        onClick={() => act({ type: "view", step: { do: "not-mine" } })}
      >
        That wasn't me
      </Button>
    </div>
  );
}

const isInTrouble = (play: Play): boolean => play.isDead || play.stalledAt !== null;

/** What isn't well while they play, in the same words in both ways. */
export function Trouble({ bot, play }: { bot: Bot; play: Play }) {
  return play.isLost ? (
    <p data-name="play-lost" role="status" className="font-semibold">
      Your fleet's server can't be reached. {bot.name}'s machine, the computer that keeps it online,
      gives {bot.name} back by itself. What came of it is said here once the server is back.
    </p>
  ) : play.stalledAt !== null ? (
    <p data-name="play-stalled" role="status" className="font-semibold">
      Your game's connection has stalled. If it doesn't come back in a few seconds, {bot.name} is
      given back by itself.
    </p>
  ) : play.isDead ? (
    <p data-name="play-dead" role="status" className="font-semibold">
      {bot.name} is dead. Respawn in your game. If you leave now, it comes back to life by itself,
      where the server puts everybody.
    </p>
  ) : null;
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
      <div className="mb-1 flex min-h-7 flex-wrap items-center justify-between gap-x-3">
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
  result: Result;
  className?: string;
  /** On the screen of its own, where the way back to the page is a button with its words. */
  onScreen?: boolean;
}) {
  const { act } = useWorld();
  const { press: play, sheet } = usePlay(bot);
  const hasSpot = useHasSpotHere(bot);
  const { ended, server, what, todo, payout, isWell, offersAgain, offersMove } = result;
  const box = useFollows<HTMLElement>();
  const read = () => {
    act({ type: "view", step: { do: "read" } });
    const app = box.current?.closest('[data-slot="app-window"]');
    requestAnimationFrame(() => {
      if (document.activeElement === document.body) {
        app
          ?.querySelector<HTMLElement>('[data-name="play-as"], h1[tabindex]')
          ?.focus({ preventScroll: true });
      }
    });
  };
  const lines = [ended, server, what].filter((one) => one !== null).length;
  // Beside the button it takes no line of its own from the picture under it (800×600).
  const isBeside = todo !== null && offersAgain;
  return (
    <section
      ref={box}
      tabIndex={-1}
      data-name="game-over"
      data-after={result.after}
      data-how={result.how}
      data-key="game"
      aria-label={`What came of playing as ${bot.name}`}
      className={cx("outline-none", className)}
    >
      <div className="flex items-start gap-2">
        {isWell ? null : (
          <TriangleAlertIcon aria-hidden className="mt-0.5 size-4 shrink-0 text-warning" />
        )}
        <div role="status" className="flex min-w-0 flex-1 flex-col gap-0.5">
          {ended === null ? null : (
            <p data-name="how-it-ended" className={cx(what === null && "font-semibold")}>
              {ended}
            </p>
          )}
          {server === null ? null : (
            <p>
              <span data-name="server-said" className="server-name inline-block px-1.5 leading-5">
                “{server}”
              </span>
            </p>
          )}
          {what === null ? null : (
            <p data-name="where-it-is" className="font-semibold">
              {what}
            </p>
          )}
          {payout === null ? null : <p data-name="payout-waits">{payout}</p>}
          {todo === null || isBeside ? null : (
            <p data-name="what-to-do" className="text-muted-foreground">
              {todo}
            </p>
          )}
          {lines === 0 ? <p>{bot.name} is free again.</p> : null}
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
      {offersMove || offersAgain || hasSpot || onScreen ? (
        <div className={cx("mt-2.5 flex flex-wrap items-center gap-2", !isWell && "pl-6")}>
          {offersMove ? <MoveBerries bot={bot} /> : null}
          {offersAgain ? (
            <Button
              data-name="play-again"
              variant={offersMove ? "outline" : "default"}
              size="sm"
              onClick={() => {
                play();
              }}
            >
              Play again
            </Button>
          ) : null}
          {isBeside ? (
            <p
              data-name="what-to-do"
              className="min-w-0 flex-1 basis-56 text-note text-muted-foreground"
            >
              {todo}
            </p>
          ) : null}
          <SpotHere bot={bot} />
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
      ) : null}
      {sheet}
    </section>
  );
}

/** What the job lacks in its first slot is in the bot's own bag: the app puts it there itself (D4-5). */
function MoveBerries({ bot }: { bot: Bot }) {
  const { world, act } = useWorld();
  const { busy } = useSwitches();
  const { move, said } = useTold(bot);
  const from = bot.slots.findIndex((slot, at) => at > 0 && slot?.name === TOOL);
  if (from < 0) {
    return null;
  }
  const why = cannotTake(world, bot, from) ?? cannotPut(world, bot, from, 0);
  return (
    <>
      <Button
        data-name="move-berries"
        size="sm"
        aria-disabled={why !== null || move !== null}
        disabled={isLost(world)}
        onClick={() => {
          if (why === null && move === null) {
            act({ type: "move-item", bot: bot.name, from, to: 0, rule: busy });
          }
        }}
      >
        {move === null ? "Move berries there" : "Moving them…"}
      </Button>
      {why === null && said === null ? null : (
        <span className="text-note text-muted-foreground">{said?.text ?? why}</span>
      )}
    </>
  );
}
