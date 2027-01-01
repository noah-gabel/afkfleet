// What stands around every option's picture: the box it's drawn in, "Fill the window", what's said over it or
// in its place, what it leaves out behind a "?", and under it who's near and how it's drawn. What comes and goes
// by itself lies over the picture or has its place kept, so nothing in the page moves for it (D2-8).
import {
  ArrowDownIcon,
  CircleHelpIcon,
  Maximize2Icon,
  Minimize2Icon,
  MinusIcon,
  PlusIcon,
  XIcon,
} from "lucide-react";
import {
  type ComponentProps,
  type ReactNode,
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { createPortal } from "react-dom";
import { useViewSwitches } from "../frame/view";
import { leaves, useAppWindow, useIsCompact } from "../frame/window";
import { stateOf } from "../shared/bot/state";
import { BotTile } from "../shared/icons";
import { useShell } from "../shared/shell";
import { Button, cx, StatusLine } from "../shared/ui";
import { isLost } from "../shared/world/facts";
import type { Bot } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { type Near, type Scene, whoIsNear } from "./land/beings";
import type { Again, Stream } from "./stream";
import { leftOut } from "./words";

/** The room without a picture: below Manage it says who can give the right, and on Bedrock that there's none yet. */
export function NoView({ stream }: { stream: Stream }) {
  return (
    <section data-name="live-view" aria-label="Live view" className="surface-card pad-card">
      <p
        data-name={stream.refusal === "needs" ? "view-needs" : "view-not-yet"}
        className="text-muted-foreground"
      >
        {stream.words?.says}
        {stream.words?.helps === undefined ? null : ` ${stream.words.helps}`}
      </p>
    </section>
  );
}

export interface Fill {
  isFilled: boolean;
  /** While the person's own game is on there's nothing to fill the window with; the picture's place says why. */
  isOff: boolean;
  toggle: () => void;
}

/**
 * The room's inside, which can take the whole window and goes back into the room. It's one element that's
 * moved: the picture in it goes on, and isn't asked for again.
 */
export function Fills({ bot, children }: { bot: Bot; children: (fill: Fill) => ReactNode }) {
  const { layer, hold } = useAppWindow();
  const slot = useRef<HTMLDivElement>(null);
  const [host] = useState(() => {
    const element = document.createElement("div");
    element.className = "absolute inset-0 flex flex-col";
    return element;
  });
  const isCompact = useIsCompact();
  const { opens } = useViewSwitches();
  const [isFilled, setFilled] = useState(opens === "filled" && isCompact);
  const isMine = bot.state === "taken" && bot.playedBy === undefined;
  // The person's own game has begun: there's nothing here to look at any more.
  if (isMine && isFilled) {
    setFilled(false);
  }
  const toggle = useCallback(() => setFilled((now) => !now), []);
  useLayoutEffect(() => {
    const focused = host.contains(document.activeElement) ? document.activeElement : null;
    const to = isFilled ? layer : slot.current;
    to?.append(host);
    host.classList.toggle("pointer-events-auto", isFilled);
    host.classList.toggle("bg-background", isFilled);
    // Moving it took the focus away. The room is let go of a moment later than this.
    const frame = requestAnimationFrame(() => {
      if (focused instanceof HTMLElement && document.activeElement === document.body) {
        focused.focus({ preventScroll: true });
      }
    });
    return () => cancelAnimationFrame(frame);
  }, [host, layer, isFilled]);
  useLayoutEffect(() => (isFilled ? hold() : undefined), [isFilled, hold]);
  useLayoutEffect(() => () => host.remove(), [host]);
  useEffect(() => {
    if (!isFilled) {
      return;
    }
    const onKey = (event: KeyboardEvent) => {
      // A sheet over it closes first, and takes the key.
      if (event.key === "Escape" && !event.defaultPrevented) {
        event.preventDefault();
        setFilled(false);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [isFilled]);
  return (
    <section
      data-name="live-view"
      aria-label="Live view"
      className="relative flex min-h-0 flex-1 flex-col"
    >
      <div ref={slot} className="relative min-h-0 flex-1" />
      {createPortal(
        <>
          {isFilled ? <FilledBar bot={bot} /> : null}
          <div
            data-name={isFilled ? "filled-view" : "view-in-room"}
            className={cx("relative min-h-0 flex-1", isFilled && "mx-2 mb-2")}
          >
            {children({ isFilled, isOff: isMine, toggle })}
          </div>
        </>,
        host,
      )}
    </section>
  );
}

/** Whose view it is, and how that bot is, where its page is covered. */
function FilledBar({ bot }: { bot: Bot }) {
  const { world } = useWorld();
  const { word, tone } = stateOf(bot, isLost(world));
  return (
    <div data-name="filled-bar" className="flex h-11 shrink-0 items-center gap-2.5 px-3">
      <BotTile name={bot.name} colour={bot.tile} size="sm" />
      <span className="font-mono font-semibold">{bot.name}</span>
      <StatusLine tone={tone}>{word}</StatusLine>
    </div>
  );
}

/**
 * What stands on the picture itself: as in the dark, in both themes, each part on a ground of its own. Two
 * elements, since the dark theme's own colours would win over the picture's on the same one.
 */
export function OnIt({ className, children }: { className?: string; children: ReactNode }) {
  return (
    <div className="dark contents">
      <div className={cx("surface-stage", className ?? "contents")}>{children}</div>
    </div>
  );
}

/** The box a picture or a map is drawn in. `over`: the app's own panels, which keep the page's theme. */
export function Box({
  name,
  className,
  over,
  children,
}: {
  name: string;
  className?: string;
  over?: ReactNode;
  children: ReactNode;
}) {
  return (
    <div
      data-name={name}
      className={cx("isolate overflow-hidden rounded-xl bg-view-off", className)}
    >
      <OnIt>{children}</OnIt>
      {over}
    </div>
  );
}

/** A button that lies over a picture. */
export function OnView({ className, ...props }: Omit<ComponentProps<"button">, "type">) {
  return (
    <button
      type="button"
      data-covers
      className={cx(
        "pointer-events-auto inline-flex h-8 shrink-0 items-center gap-1.5 rounded-md bg-stage-panel px-2.5 text-note font-semibold whitespace-nowrap motion-fade control-size hover:bg-stage-head aria-disabled:cursor-default aria-disabled:text-game-fg/60 aria-disabled:hover:bg-stage-panel [&_svg]:size-4",
        className,
      )}
      {...props}
    />
  );
}

/** Nearer and further away, on a map. */
export function Zooms({ zoom }: { zoom: (nearer: number) => void }) {
  return (
    <div className="flex gap-1.5">
      <OnView
        data-name="zoom-out"
        aria-label="Further away"
        className="px-2!"
        onClick={() => zoom(-1)}
      >
        <MinusIcon aria-hidden />
      </OnView>
      <OnView data-name="zoom-in" aria-label="Nearer" className="px-2!" onClick={() => zoom(1)}>
        <PlusIcon aria-hidden />
      </OnView>
    </div>
  );
}

/**
 * What every picture has at its upper right: what it leaves out, the whole window for it, and what's an option's
 * own.
 */
export function Tools({
  bot,
  fill,
  kind,
  showsHidden,
  legend,
  children,
}: {
  bot: Bot;
  fill: Fill;
  kind: "picture" | "map" | "both";
  showsHidden: boolean;
  /** What the signs on it mean, over what it leaves out. */
  legend?: ReactNode;
  children?: ReactNode;
}) {
  const about =
    kind === "both"
      ? "What these pictures show, and what they leave out"
      : kind === "map"
        ? "What this map shows, and what it leaves out"
        : "What this view leaves out";
  const [isOpen, setOpen] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const opener = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (!isOpen) {
      return;
    }
    const close = (event: Event) => {
      if (leaves(event, box.current)) {
        setOpen(false);
      }
    };
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        // Only this: the window stays filled.
        event.preventDefault();
        event.stopPropagation();
        setOpen(false);
        opener.current?.focus({ preventScroll: true });
      }
    };
    document.addEventListener("pointerdown", close);
    document.addEventListener("keydown", onKey, true);
    return () => {
      document.removeEventListener("pointerdown", close);
      document.removeEventListener("keydown", onKey, true);
    };
  }, [isOpen]);
  return (
    <div
      ref={box}
      className="pointer-events-none absolute inset-x-2 top-2 bottom-2 z-20 flex flex-col items-end gap-1.5"
    >
      <OnIt className="flex gap-1.5">
        {children}
        <OnView
          ref={opener}
          data-name="view-about"
          aria-label={about}
          aria-expanded={isOpen}
          className="px-2!"
          onClick={() => setOpen(!isOpen)}
        >
          <CircleHelpIcon aria-hidden />
        </OnView>
        <OnView
          data-name="fill-window"
          aria-pressed={fill.isFilled}
          aria-disabled={fill.isOff}
          onClick={fill.isOff ? undefined : fill.toggle}
        >
          {fill.isFilled ? <Minimize2Icon aria-hidden /> : <Maximize2Icon aria-hidden />}
          {fill.isFilled ? "Back to the page" : "Fill the window"}
        </OnView>
      </OnIt>
      {isOpen ? (
        <section
          data-name="view-leaves-out"
          aria-label={about}
          className="pointer-events-auto flex min-h-0 w-104 max-w-full items-start gap-1 surface-float py-2 pr-1.5 pl-3 text-note"
        >
          <Reads>
            {legend}
            {leftOut(bot, kind, showsHidden).map((line) => (
              <p key={line}>{line}</p>
            ))}
          </Reads>
          <Button
            data-name="close-about"
            variant="ghost"
            size="icon-sm"
            aria-label="Close"
            onClick={() => {
              setOpen(false);
              opener.current?.focus({ preventScroll: true });
            }}
          >
            <XIcon aria-hidden />
          </Button>
        </section>
      ) : null}
    </div>
  );
}

/** A text that may be longer than its place: then it scrolls, and a sign says that there's more. */
function Reads({ children }: { children: ReactNode }) {
  const box = useRef<HTMLDivElement>(null);
  const [is, setIs] = useState({ long: false, more: false });
  const look = useCallback(() => {
    const { current } = box;
    if (current !== null) {
      const { scrollHeight, clientHeight, scrollTop } = current;
      const long = scrollHeight > clientHeight + 1;
      const more = long && scrollTop + clientHeight < scrollHeight - 4;
      setIs((now) => (now.long === long && now.more === more ? now : { long, more }));
    }
  }, []);
  useLayoutEffect(() => {
    const { current } = box;
    if (current === null) {
      return;
    }
    look();
    const watch = new ResizeObserver(look);
    watch.observe(current);
    return () => watch.disconnect();
  }, [look]);
  return (
    <div className="relative flex max-h-full min-h-0 min-w-0 flex-1 flex-col self-stretch">
      <div
        ref={box}
        onScroll={look}
        tabIndex={is.long ? 0 : undefined}
        data-name="view-about-text"
        className={cx("flex min-h-0 flex-col gap-1.5 overflow-y-auto", is.long && "pb-5")}
      >
        {children}
      </div>
      {is.more ? (
        <p
          data-name="more-below"
          aria-hidden
          className="pointer-events-none absolute inset-x-0 bottom-0 flex items-center gap-1 bg-popover pt-0.5 font-semibold"
        >
          <ArrowDownIcon className="size-3.5" />
          There's more below
        </p>
      ) : null}
    </div>
  );
}

/**
 * How the picture is doing, at its upper left: a quiet mark while all is well, and in words what isn't.
 * `beside`: how much of its upper edge the buttons take.
 */
export function Lines({
  stream,
  beside = "max-w-[calc(100%-12.5rem)]",
}: {
  stream: Stream;
  beside?: string;
}) {
  const isOn = stream.refusal === null && stream.starting === null;
  return (
    <div
      data-name="view-lines"
      data-covers
      // Nothing is live where this PC can't draw it, or draws it once more: then that sentence stands alone in
      // the same box.
      className={cx(
        "pointer-events-none absolute top-2 left-2 z-10 flex flex-col items-start gap-1 text-note leading-5 in-[:has(>:is([data-name=view-cannot],[data-name=view-starting]))]:hidden",
        beside,
      )}
    >
      {!isOn ? null : stream.silentFor !== null ? (
        <p role="status" data-name="view-silent" className={cx(LINE, "font-semibold")}>
          <span aria-hidden className="size-2 shrink-0 rounded-full border-2 border-current" />
          Nothing came for {stream.silentFor} seconds
        </p>
      ) : stream.isBehind ? (
        <p role="status" data-name="view-behind" className={cx(LINE, "font-semibold")}>
          <span aria-hidden className="size-2 shrink-0 rounded-full border-2 border-current" />
          The view is a few seconds behind.
        </p>
      ) : (
        <p data-name="view-live" className={LINE}>
          <span aria-hidden className="size-2 shrink-0 rounded-full bg-success" />
          Live
        </p>
      )}
    </div>
  );
}
const LINE = "inline-flex items-center gap-1 rounded-md bg-stage-panel px-2 py-0.5";

/** Nobody has touched the view for a while. It's asked over the picture, and goes on until it's answered. */
export function Asks({ stream }: { stream: Stream }) {
  return stream.asks === null ? null : (
    <div className="pointer-events-none absolute inset-x-2 bottom-12 z-20 flex justify-center">
      <div
        data-name="still-watching"
        data-covers
        role="status"
        className="pointer-events-auto flex items-center gap-3 surface-float px-3 py-2"
      >
        <p className="font-semibold">Are you still watching?</p>
        <Button data-name="still-watching-yes" size="sm" onClick={stream.asks}>
          Yes
        </Button>
      </div>
    </div>
  );
}

/** The most that are named in one line, where there's room for them. */
const MOST = 4;

/**
 * Who's near the bot, in one line: as many as fit into it whole, and how many more there are. It's measured
 * before anything is painted, since the server chooses how long the names are.
 */
function WhoIsNear({ name, scene, reach }: { name: string; scene: Scene; reach: number }) {
  const line = useRef<HTMLParagraphElement>(null);
  const [width, setWidth] = useState(0);
  const [fits, setFits] = useState({ what: "", many: MOST });
  // Whatever could need another number: the words themselves, and the room for them.
  const what = JSON.stringify([width, whoIsNear(scene, reach, MOST)]);
  const many = fits.what === what ? fits.many : MOST;
  const { near, more, isEmpty } = whoIsNear(scene, reach, many);
  useLayoutEffect(() => {
    const { current } = line;
    if (current === null) {
      return;
    }
    const watch = new ResizeObserver(() => setWidth(current.clientWidth));
    watch.observe(current);
    return () => watch.disconnect();
  }, []);
  useLayoutEffect(() => {
    const { current } = line;
    if (current !== null && near.length > 1 && current.scrollWidth > current.clientWidth) {
      setFits({ what, many: near.length - 1 });
    }
  }, [what, near.length]);
  return (
    <p
      ref={line}
      data-name="who-is-near"
      className="flex min-h-5 min-w-0 items-baseline gap-x-4 overflow-hidden"
    >
      {isEmpty ? (
        <span className="shrink-0">
          {name} sees nobody within {reach} blocks.
        </span>
      ) : null}
      {near.map((one) => (
        <Somebody key={one.id} one={one} isAlone={near.length === 1} />
      ))}
      {more === 0 ? null : <span className="shrink-0">and {more} more</span>}
    </p>
  );
}

/** Somebody near the bot. What the server calls them looks unlike every other word. */
function Somebody({ one: { name, what, where }, isAlone }: { one: Near; isAlone: boolean }) {
  return (
    <span
      data-name="near-one"
      className={cx("inline-flex items-baseline", isAlone ? "min-w-0" : "shrink-0")}
    >
      {name === null ? (
        // In one piece, so that nothing reads a gap before the comma.
        <span className="shrink-0 first-letter:uppercase">
          {what}, {where}
        </span>
      ) : (
        <>
          {what === "" ? null : (
            <span className="shrink-0 first-letter:uppercase">{what}&nbsp;</span>
          )}
          <span className="min-w-0 truncate server-name px-1 leading-4">{name}</span>
          <span className="shrink-0">, {where}</span>
        </>
      )}
    </span>
  );
}

/**
 * Under every picture, in two lines whose place is kept: who's near the bot, in words, and how the picture is
 * drawn. It's there as well where nothing can be drawn.
 */
export function Under({
  bot,
  stream,
  isOnlyMap = false,
}: {
  bot: Bot;
  stream: Stream;
  /** This PC can't draw what the bot sees, so the map has the room (D7-1). */
  isOnlyMap?: boolean;
}) {
  const scene = stream.refusal === null && stream.starting === null ? stream.scene() : null;
  return (
    <div
      data-name="under-view"
      // Where the page scrolls it ends here: the last link's outline needs these four pixels.
      className="flex shrink-0 flex-col pb-1 text-note leading-5 whitespace-nowrap"
    >
      {scene === null ? (
        <p data-name="who-is-near" className="min-h-5" />
      ) : (
        <WhoIsNear name={bot.name} scene={scene} reach={stream.asked * 16} />
      )}
      <p data-name="how-drawn" className="flex min-h-5 min-w-0 gap-x-4 text-muted-foreground">
        {isOnlyMap && scene !== null ? (
          <span data-name="view-only-map">
            This PC can't draw what {bot.name} sees, so the map has the whole room.
          </span>
        ) : (
          <HowDrawn stream={stream} />
        )}
      </p>
    </div>
  );
}

/** What a drawn picture says about how it's drawn: less of it on a slow PC, and plain colours. */
function HowDrawn({ stream }: { stream: Stream }) {
  const { openPlace } = useShell();
  if (stream.refusal !== null || stream.starting !== null || stream.isUndrawable) {
    return null;
  }
  const both = stream.isSlow && !stream.hasTextures;
  return (
    <>
      {stream.isSlow ? (
        <span data-name="view-slow">This PC draws slowly, so the view reaches only 16 blocks.</span>
      ) : null}
      {stream.hasTextures ? null : (
        <span data-name="view-plain">
          In plain colours{both ? "." : ", without your Minecraft's textures."}{" "}
          <button
            type="button"
            data-name="to-this-pc"
            onClick={() => openPlace("profile")}
            className="font-semibold text-foreground underline underline-offset-2"
          >
            Set {both ? "your textures" : "them"} up in This PC
          </button>
        </span>
      )}
    </>
  );
}

/** What stands in the picture's place, on a still ground: why there's none, and what helps. */
export function Says({
  name,
  says,
  helps,
  again,
}: {
  name: string;
  says: string;
  helps?: string | undefined;
  again?: Again | null;
}) {
  return (
    <div
      data-name={name}
      role="status"
      className="pointer-events-none absolute inset-0 z-10 flex flex-col items-center justify-center gap-2 bg-view-off px-3 pt-11 pb-2 text-center"
    >
      <div className="max-w-md rounded-md bg-stage-panel px-3 py-1.5 text-balance">
        <p className="font-semibold">{says}</p>
        {helps === undefined ? null : <p>{helps}</p>}
      </div>
      {again == null ? null : (
        <OnView data-name="view-again" onClick={again.press}>
          {again.says}
        </OnView>
      )}
    </div>
  );
}
