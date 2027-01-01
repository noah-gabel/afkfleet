// The live view: what stands around a bot, twice and side by side. What the bot sees is the large
// picture at first and the map the small one; a press on the small one makes it the large one, and
// this PC keeps that choice for every bot (the user's decisions D7-1 to D7-3; ADR-0078). It asks
// nobody for anything itself: whoever holds it hands it the agent's messages and the packs of
// textures, and gets its state, typed. Every name in it is shown as plain text.

import { cn } from "cn";
import { MapIcon, MinusIcon, PlusIcon, ScanEyeIcon } from "lucide-react";
import {
  type KeyboardEvent,
  type PointerEvent,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from "react";

import { Button } from "../../components/ui/button";
import type { Scene } from "./core/protocol";
import { keepBig, keptBig } from "./kept";
import type { Spot } from "./map/canvas";
import type { Clock } from "./rest";
import { AT_FIRST, type Big, type LiveViewState } from "./state";
import {
  CLOSER,
  ENDED,
  EYES_SHORT,
  eyesHelp,
  eyesLabel,
  eyesNotice,
  FARTHER,
  goBack,
  howDrawn,
  KEEP_WATCHING,
  LIVE_VIEW,
  lookBack,
  MAP_HELP,
  MAP_LABEL,
  MAP_SHORT,
  nobodyNear,
  noticeOf,
  STILL_WATCHING,
  standsAt,
  swapTo,
  WATCH_AGAIN,
  whoIsNear,
} from "./texts";
import { View, type ViewInfo } from "./view";

export interface LiveViewProps {
  /** What the bot is called. */
  readonly bot: string;
  /**
   * Hands every message of the bot's agent to `take`, inflated and in its order, until the
   * returned function is called. Another function is another view, which begins with nothing.
   */
  readonly messages: (take: (bytes: Uint8Array) => void) => () => void;
  /**
   * The pack of textures for these block states, in this order (ADR-0077), or null where there's
   * none. A rejection is the same as none.
   */
  readonly packFor: (states: readonly string[]) => Promise<Uint8Array | null>;
  /** Anything that changes when the app was given another jar: the pack is asked for again. */
  readonly jar?: string | number | undefined;
  /** Where the bot's job is done: a frame on the map of that world. */
  readonly spot?: Spot | undefined;
  /**
   * How the view stands, whenever that changes. `needsPicture` says when to ask the agent for a
   * picture, and `isWatched` when to give the view's place on its machine back.
   */
  readonly onState?: ((state: LiveViewState) => void) | undefined;
  /**
   * Whether the app's window is minimised or hidden. Left out, the page's own visibility counts,
   * which Windows' browser may also end for a window that another one covers whole.
   */
  readonly minimised?: boolean | undefined;
  /** What tells how long nobody touched the app; the PC's own clock where it's left out. */
  readonly clock?: Clock | undefined;
  /** For the development page: whether this PC is slow, instead of finding it out. */
  readonly slow?: boolean | undefined;
  /** For the development page: what the view holds, when it's asked. */
  readonly onOpen?: ((info: () => ViewInfo) => void) | undefined;
  /**
   * For the golden files of before the form had "hidden": how many codes are marks. **To be taken
   * out with `GOLDEN_MARKS`.**
   */
  readonly marks?: number | undefined;
  readonly className?: string | undefined;
}

/** How far a drag over a pixel and a press of an arrow key turn the eyes, in degrees. */
const DRAGGED = 0.25;
const PRESSED = 10;
/** How far a press of an arrow key moves the map, in CSS pixels. */
const STEP = 40;
/** How much closer one press looks at the map, and one pixel of a wheel's turn. */
const ZOOMED = 1.5;
const TURNED = 1.0015;
/** How often the words under the pictures are written anew, in ms. */
const WORDS_EVERY = 1_000;

const KEYS: Readonly<Record<string, readonly [number, number]>> = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [0, -1],
  ArrowDown: [0, 1],
};
const ZOOMS: Readonly<Record<string, number>> = { "+": ZOOMED, "=": ZOOMED, "-": 1 / ZOOMED };

/** About two thirds for the large picture, which always stands on the left. */
const LARGE = "order-1 grow-69";
const SMALL = "order-2 grow-31";

export function LiveView({
  bot,
  messages,
  packFor,
  jar,
  spot,
  minimised,
  onState,
  clock,
  slow,
  onOpen,
  marks,
  className,
}: LiveViewProps) {
  const eyesPlace = useRef<HTMLDivElement>(null);
  const mapPlace = useRef<HTMLDivElement>(null);
  const view = useRef<View | undefined>(undefined);
  const [state, setState] = useState<LiveViewState>(() => ({ ...AT_FIRST, big: keptBig() }));
  const [away, setAway] = useState(false);
  const [scene, setScene] = useState<Scene | undefined>(undefined);
  const id = useId();

  // The view calls whatever the holder gave last, and doesn't begin anew for another function.
  const given = useRef({ packFor, onState, onOpen, clock, slow });
  useLayoutEffect(() => {
    given.current = { packFor, onState, onOpen, clock, slow };
  });

  useEffect(() => {
    const [eyes, map] = [eyesPlace.current, mapPlace.current];
    if (eyes === null || map === null) {
      return;
    }
    let newest: Scene | undefined;
    setAway(false);
    const opened = new View(
      { eyes, map },
      {
        packFor: (states) => given.current.packFor(states),
        onState: (next) => {
          setState(next);
          given.current.onState?.(next);
        },
        onScene: (now) => {
          // The first words come at once; after that they'd change faster than anyone reads them.
          if (newest === undefined || now === undefined) {
            setScene(now);
          }
          newest = now;
        },
        onAway: setAway,
      },
      { big: keptBig(), clock: given.current.clock, slow: given.current.slow, marks },
    );
    view.current = opened;
    given.current.onOpen?.(() => opened.info());
    const writing = setInterval(() => setScene(newest), WORDS_EVERY);
    const end = messages((bytes) => opened.take(bytes));
    return () => {
      end();
      clearInterval(writing);
      view.current = undefined;
      opened.close();
    };
  }, [messages, marks]);

  const askedFor = useRef(jar);
  useEffect(() => {
    if (askedFor.current !== jar) {
      askedFor.current = jar;
      view.current?.askAgain();
    }
  }, [jar]);

  // biome-ignore lint/correctness/useExhaustiveDependencies: another view has to be told as well.
  useEffect(() => {
    view.current?.mark(spot);
  }, [spot, messages, marks]);

  // biome-ignore lint/correctness/useExhaustiveDependencies: another view has to be told as well.
  useEffect(() => {
    view.current?.minimised(minimised);
  }, [minimised, messages, marks]);

  const { big, rest } = state;
  const other: Big = big === "eyes" ? "map" : "eyes";
  const both = state.eyes !== "unavailable";

  // React listens for a wheel without the right to keep the page from scrolling.
  useEffect(() => {
    const place = mapPlace.current;
    if (place === null || big !== "map") {
      return;
    }
    const onWheel = (event: WheelEvent) => {
      event.preventDefault();
      view.current?.zoom(TURNED ** -event.deltaY);
    };
    place.addEventListener("wheel", onWheel, { passive: false });
    return () => place.removeEventListener("wheel", onWheel);
  }, [big]);

  // What had the focus is gone or hidden behind a swap: the picture that's large now has it then.
  const swapped = useRef(false);
  useLayoutEffect(() => {
    if (swapped.current) {
      swapped.current = false;
      (big === "eyes" ? eyesPlace : mapPlace).current?.focus({ preventScroll: true });
    }
  }, [big]);
  const swap = () => {
    if (both) {
      swapped.current = true;
      keepBig(other);
      view.current?.show(other);
    }
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.ctrlKey || event.altKey || event.metaKey) {
      return;
    }
    const way = KEYS[event.key];
    const closer = ZOOMS[event.key];
    if (event.key === "m" || event.key === "M") {
      swap();
    } else if (way !== undefined && big === "eyes") {
      view.current?.look(way[0] * PRESSED, way[1] * PRESSED);
    } else if (way !== undefined) {
      view.current?.pan(-way[0] * STEP, -way[1] * STEP);
    } else if (closer !== undefined && big === "map") {
      view.current?.zoom(closer);
    } else if (event.key === "Home") {
      view.current?.home();
    } else {
      return;
    }
    // The page doesn't scroll as well.
    event.preventDefault();
  };
  const onPointerDown = (event: PointerEvent<HTMLDivElement>) => {
    if (event.button === 0) {
      event.currentTarget.setPointerCapture(event.pointerId);
    }
  };
  const onPointerMove = (event: PointerEvent<HTMLDivElement>) => {
    if (event.currentTarget.hasPointerCapture(event.pointerId)) {
      // The world goes with the hand, in both pictures.
      if (big === "eyes") {
        view.current?.look(-event.movementX * DRAGGED, -event.movementY * DRAGGED);
      } else {
        view.current?.pan(event.movementX, event.movementY);
      }
    }
  };

  /** One of the two places: moved by hand while it's the large one, and a button while it isn't. */
  const place = (which: Big) =>
    big === which
      ? {
          role: "application",
          tabIndex: 0,
          "aria-label": which === "eyes" ? eyesLabel(bot) : MAP_LABEL,
          "aria-describedby": `${id}-help`,
          onPointerDown,
          onPointerMove,
          className: "absolute inset-0 cursor-grab touch-none overflow-hidden rounded-lg",
        }
      : { "aria-hidden": true, className: "absolute inset-0 overflow-hidden rounded-lg" };
  const button = (
    <button
      type="button"
      aria-label={swapTo(other, bot)}
      onClick={swap}
      className="absolute inset-0 flex items-start justify-end rounded-lg border p-1.5"
    >
      <span className="flex items-center gap-1 rounded-md bg-popover px-1.5 py-0.5 text-popover-foreground text-xs">
        {other === "map" ? (
          <MapIcon aria-hidden className="size-3" />
        ) : (
          <ScanEyeIcon aria-hidden className="size-3" />
        )}
        {other === "map" ? MAP_SHORT : EYES_SHORT}
      </span>
    </button>
  );
  const notices =
    rest.kind === "none"
      ? [noticeOf(state), eyesNotice(state, bot)].filter((line) => line !== undefined)
      : [];
  /** What lies over the large picture. */
  const over = (
    <>
      <div
        role="status"
        className="pointer-events-none absolute top-3 left-3 flex max-w-[90%] flex-col items-start gap-1"
      >
        {notices.map((line) => (
          <p key={line} className="rounded-md bg-popover px-2 py-1 text-popover-foreground text-xs">
            {line}
          </p>
        ))}
      </div>
      {away && (
        <Button
          variant="secondary"
          size="sm"
          className="absolute bottom-3 left-3"
          onClick={() => view.current?.home()}
        >
          {big === "eyes" ? lookBack(bot) : goBack(bot)}
        </Button>
      )}
      {big === "map" && (
        <div className="absolute right-3 bottom-3 flex gap-1">
          <Button
            variant="secondary"
            size="icon-sm"
            aria-label={FARTHER}
            onClick={() => view.current?.zoom(1 / ZOOMED)}
          >
            <MinusIcon aria-hidden />
          </Button>
          <Button
            variant="secondary"
            size="icon-sm"
            aria-label={CLOSER}
            onClick={() => view.current?.zoom(ZOOMED)}
          >
            <PlusIcon aria-hidden />
          </Button>
        </div>
      )}
    </>
  );
  return (
    <section
      aria-label={LIVE_VIEW}
      aria-describedby={`${id}-stands ${id}-near`}
      data-slot="live-view"
      onKeyDown={onKeyDown}
      className={cn("flex aspect-2/1 w-full flex-col gap-2", className)}
    >
      <div className="relative isolate flex min-h-0 flex-1 gap-2">
        <div
          data-slot="live-view-eyes"
          hidden={!both}
          className={cn("relative min-w-0 basis-0", big === "eyes" ? LARGE : SMALL)}
        >
          <div ref={eyesPlace} {...place("eyes")} />
          {big === "eyes" ? over : button}
        </div>
        <div
          data-slot="live-view-map"
          className={cn("relative min-w-0 basis-0", big === "map" ? LARGE : SMALL)}
        >
          <div ref={mapPlace} {...place("map")} />
          {big === "map" ? over : button}
        </div>
        {(rest.kind === "asks" || rest.kind === "ended") && (
          <div className="pointer-events-none absolute inset-0 z-10 grid place-items-center">
            <div
              role="alert"
              className="pointer-events-auto flex max-w-sm flex-col items-center gap-3 rounded-lg border bg-popover p-4 text-center text-popover-foreground text-sm"
            >
              <p>{rest.kind === "asks" ? STILL_WATCHING : ENDED}</p>
              <Button size="sm" onClick={() => view.current?.goOn()}>
                {rest.kind === "asks" ? KEEP_WATCHING : WATCH_AGAIN}
              </Button>
            </div>
          </div>
        )}
      </div>
      <Near id={`${id}-near`} bot={bot} scene={scene} state={state} />
      <p
        data-slot="live-view-drawn"
        title={howDrawn(state, bot)}
        className="h-[1lh] truncate text-muted-foreground text-xs"
      >
        {howDrawn(state, bot)}
      </p>
      <p id={`${id}-help`} className="sr-only">
        {big === "eyes" ? eyesHelp(bot) : MAP_HELP}
      </p>
      <p id={`${id}-stands`} className="sr-only">
        {scene && standsAt(scene, bot)}
      </p>
    </section>
  );
}

interface NearProps {
  readonly id: string;
  readonly bot: string;
  readonly scene: Scene | undefined;
  readonly state: LiveViewState;
}

/** Who is near the bot, in words. It keeps its height, whoever comes and goes. */
function Near({ id, bot, scene, state }: NearProps) {
  const { near, more } = scene === undefined ? { near: [], more: 0 } : whoIsNear(scene);
  // While the first picture comes in, whoever isn't there yet may still come.
  const sure = scene !== undefined && state.picture.kind !== "building";
  return (
    <p
      id={id}
      data-slot="live-view-near"
      className="line-clamp-2 h-[2lh] text-muted-foreground text-sm"
    >
      {near.map(({ id: one, called, named, what, where }, n) => (
        <span key={one}>
          {n > 0 && "; "}
          {/* A name is a server's or a player's text: it looks unlike the app's own words. */}
          {named ? <bdi className="font-medium text-foreground">{called}</bdi> : called}
          {what !== undefined && ` (${what})`}, {where}
        </span>
      ))}
      {more > 0 && `; and ${more} more`}
      {near.length > 0 ? "." : sure && nobodyNear(bot)}
    </p>
  );
}
