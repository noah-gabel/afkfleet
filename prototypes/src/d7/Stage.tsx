// What stands around every option's picture: the box it's drawn in, "Fill the window", what's said over it or
// in its place, and what it leaves out behind a "?". What comes and goes by itself lies over the picture, so
// nothing in the page moves for it (D2-8).
import { CircleHelpIcon, Maximize2Icon, Minimize2Icon, XIcon } from "lucide-react";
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
import { leaves, useAppWindow } from "../frame/window";
import { stateOf } from "../shared/bot/state";
import { BotTile } from "../shared/icons";
import { useShell } from "../shared/shell";
import { Button, cx, StatusLine } from "../shared/ui";
import { isLost } from "../shared/world/facts";
import type { Bot } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import type { Stream } from "./stream";
import { leftOut } from "./words";

/** The room below Manage: no picture, and who can give the right. */
export function NoView({ stream }: { stream: Stream }) {
  return (
    <section data-name="live-view" aria-label="Live view" className="surface-card pad-card">
      <p data-name="view-needs" className="text-muted-foreground">
        {stream.words?.says} {stream.words?.helps}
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
  const [isFilled, setFilled] = useState(false);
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
      className={cx(
        "pointer-events-auto inline-flex h-8 shrink-0 items-center gap-1.5 rounded-md bg-stage-panel px-2.5 text-note font-semibold whitespace-nowrap motion-fade control-size hover:bg-stage-head aria-disabled:cursor-default aria-disabled:text-game-fg/60 aria-disabled:hover:bg-stage-panel [&_svg]:size-4",
        className,
      )}
      {...props}
    />
  );
}

/** The two that every picture has at its upper right: what it leaves out, and the whole window for it. */
export function Tools({ bot, fill, kind }: { bot: Bot; fill: Fill; kind: "picture" | "map" }) {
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
        <OnView
          ref={opener}
          data-name="view-about"
          aria-label="What this view leaves out"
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
          aria-label="What this view leaves out"
          className="pointer-events-auto flex min-h-0 w-96 max-w-full items-start gap-1 overflow-y-auto surface-float py-2.5 pr-1.5 pl-3 text-note"
        >
          <div className="flex min-w-0 flex-1 flex-col gap-1.5">
            {leftOut(bot, kind).map((line) => (
              <p key={line}>{line}</p>
            ))}
          </div>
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

/** How the picture is doing, at its upper left: a quiet mark while all is well, and in words what isn't. */
export function Lines({ stream, children }: { stream: Stream; children?: ReactNode }) {
  const isOn = stream.refusal === null && stream.starting === null;
  return (
    <div
      data-name="view-lines"
      // Nothing is live where this PC can't draw it: then that sentence stands alone in the same box.
      className="pointer-events-none absolute top-2 left-2 z-10 flex max-w-[calc(100%-12.5rem)] flex-col items-start gap-1 text-note leading-5 in-[:has(>[data-name=view-cannot])]:hidden"
    >
      {!isOn ? null : stream.isBehind ? (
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
      {children}
    </div>
  );
}
const LINE = "inline-flex items-center gap-1.5 rounded-md bg-stage-panel px-2 py-0.5";

/** What a drawn picture says about how it's drawn: less of it on a slow PC, and plain colours. */
export function HowDrawn({ stream, inside = false }: { stream: Stream; inside?: boolean }) {
  const { openPlace } = useShell();
  if (stream.refusal !== null || stream.starting !== null || stream.isUndrawable) {
    return null;
  }
  // What the picture leaves out opens over these lines, and half a line can't be read.
  const line = inside
    ? "rounded-md bg-stage-panel px-2 py-0.5 in-[:has([data-name=view-leaves-out])]:invisible"
    : "text-muted-foreground";
  return (
    <>
      {stream.isSlow ? (
        <p data-name="view-slow" className={line}>
          This PC draws slowly, so the view shows less: 16 blocks around, a few pictures a second.
        </p>
      ) : null}
      {stream.hasTextures ? null : (
        <p data-name="view-plain" className={line}>
          In plain colours, without your Minecraft's textures.{" "}
          <button
            type="button"
            data-name="to-this-pc"
            onClick={() => openPlace("profile")}
            className="pointer-events-auto font-semibold underline underline-offset-2"
          >
            Set them up in This PC
          </button>
        </p>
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
  again?: (() => void) | null;
}) {
  return (
    <div
      data-name={name}
      role="status"
      className="pointer-events-none absolute inset-0 z-10 flex flex-col items-center justify-center gap-2 bg-view-off px-3 py-11 text-center"
    >
      <div className="max-w-md rounded-md bg-stage-panel px-3 py-1.5 text-balance">
        <p className="font-semibold">{says}</p>
        {helps === undefined ? null : <p>{helps}</p>}
      </div>
      {again == null ? null : (
        <OnView data-name="view-again" onClick={again}>
          Try again
        </OnView>
      )}
    </div>
  );
}
