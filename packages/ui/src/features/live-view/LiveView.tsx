// The live view: what stands around a bot, twice. The bot's eyes are the big picture at first and
// the map is the small one, and one press swaps them (the user's decision, 2027-01-01; ADR-0078).
// It asks nobody for anything itself: whoever holds it hands it the agent's messages and the packs
// of textures, and gets its state, typed. Every name in it is shown as plain text.

import { cn } from "cn";
import { MapIcon, ScanEyeIcon } from "lucide-react";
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
import { AT_FIRST, type Big, type LiveViewState } from "./state";
import {
  EYES_HELP,
  EYES_LABEL,
  EYES_SHORT,
  eyesNotice,
  KEY_UNKNOWN,
  KEY_UNSEEN,
  LIVE_VIEW,
  LOOK_BACK,
  leftOutLine,
  MAP_LABEL,
  MAP_SHORT,
  noticeOf,
  standsAt,
  swapTo,
  whoIsNear,
} from "./texts";
import { View, type ViewInfo } from "./view";

export interface LiveViewProps {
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
  /** How the view stands, whenever that changes. `needsPicture` says when to ask the agent. */
  readonly onState?: ((state: LiveViewState) => void) | undefined;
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
/** How often the words for who can't see the picture are written anew, in ms. */
const WORDS_EVERY = 5_000;

const KEYS: Readonly<Record<string, readonly [number, number]>> = {
  ArrowLeft: [-PRESSED, 0],
  ArrowRight: [PRESSED, 0],
  ArrowUp: [0, -PRESSED],
  ArrowDown: [0, PRESSED],
};

/** Each cuts its own corners: the view itself would cut off its big picture's focus outline. */
const BIG = "absolute inset-0 overflow-hidden rounded-lg";
const SMALL: Readonly<Record<Big, string>> = {
  eyes: "absolute right-3 bottom-3 z-10 aspect-video h-[34%] overflow-hidden rounded-lg border",
  map: "absolute right-3 bottom-3 z-10 aspect-square h-[42%] overflow-hidden rounded-lg border",
};

function inWords(scene: Scene | undefined): string {
  return scene === undefined ? "" : `${standsAt(scene)} ${whoIsNear(scene)}`;
}

export function LiveView({
  messages,
  packFor,
  jar,
  onState,
  onOpen,
  marks,
  className,
}: LiveViewProps) {
  const eyesPlace = useRef<HTMLDivElement>(null);
  const mapPlace = useRef<HTMLDivElement>(null);
  const view = useRef<View | undefined>(undefined);
  const [state, setState] = useState(AT_FIRST);
  const [away, setAway] = useState(false);
  const [words, setWords] = useState("");
  const wordsId = useId();
  const helpId = useId();

  // The view calls whatever the holder gave last, and doesn't begin anew for another function.
  const given = useRef({ packFor, onState, onOpen });
  useLayoutEffect(() => {
    given.current = { packFor, onState, onOpen };
  });

  useEffect(() => {
    const [eyes, map] = [eyesPlace.current, mapPlace.current];
    if (eyes === null || map === null) {
      return;
    }
    let scene: Scene | undefined;
    const tell = (next: LiveViewState) => {
      setState(next);
      given.current.onState?.(next);
    };
    tell(AT_FIRST);
    setAway(false);
    const opened = new View(
      { eyes, map },
      {
        packFor: (states) => given.current.packFor(states),
        onState: tell,
        onScene: (now) => {
          // The first words come at once; after that they'd change faster than anyone hears them.
          if (scene === undefined || now === undefined) {
            setWords(inWords(now));
          }
          scene = now;
        },
        onLook: setAway,
      },
      { marks },
    );
    view.current = opened;
    given.current.onOpen?.(() => opened.info());
    const speaking = setInterval(() => setWords(inWords(scene)), WORDS_EVERY);
    const end = messages((bytes) => opened.take(bytes));
    return () => {
      end();
      clearInterval(speaking);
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

  const { big } = state;
  const other: Big = big === "eyes" ? "map" : "eyes";
  const both = state.eyes !== "unavailable";

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.ctrlKey || event.altKey || event.metaKey) {
      return;
    }
    const turn = KEYS[event.key];
    if (event.key === "m" || event.key === "M") {
      view.current?.show(other);
    } else if (big === "eyes" && turn !== undefined) {
      view.current?.look(...turn);
    } else if (big === "eyes" && event.key === "Home") {
      view.current?.lookBack();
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
      // The world goes with the hand, as on a map.
      view.current?.look(-event.movementX * DRAGGED, -event.movementY * DRAGGED);
    }
  };

  const notices = [noticeOf(state), eyesNotice(state), leftOutLine(state)].filter(
    (line) => line !== undefined,
  );
  const looks = big === "eyes" && both;
  return (
    <section
      aria-label={LIVE_VIEW}
      aria-describedby={wordsId}
      data-slot="live-view"
      onKeyDown={onKeyDown}
      className={cn(
        "relative isolate aspect-video w-full rounded-lg bg-(--view-unknown)",
        className,
      )}
    >
      <div
        ref={eyesPlace}
        data-slot="live-view-eyes"
        hidden={!both}
        className={cn(
          big === "eyes" ? BIG : SMALL.eyes,
          looks && "cursor-grab touch-none active:cursor-grabbing",
        )}
        {...(looks
          ? {
              role: "application",
              tabIndex: 0,
              "aria-label": EYES_LABEL,
              "aria-describedby": helpId,
              onPointerDown,
              onPointerMove,
            }
          : { "aria-hidden": true })}
      />
      <div
        ref={mapPlace}
        data-slot="live-view-map"
        className={big === "map" ? BIG : SMALL.map}
        {...(big === "map"
          ? { role: "img", "aria-label": MAP_LABEL, "aria-describedby": wordsId }
          : { "aria-hidden": true })}
      />
      {both && (
        <button
          type="button"
          aria-label={swapTo(other)}
          onClick={() => view.current?.show(other)}
          className={cn(SMALL[other], "z-20 flex items-start justify-end p-1.5")}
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
      )}
      <div
        role="status"
        className="pointer-events-none absolute top-3 left-3 z-20 flex max-w-[70%] flex-col items-start gap-1"
      >
        {notices.map((line) => (
          <p key={line} className="rounded-md bg-popover px-2 py-1 text-popover-foreground text-xs">
            {line}
          </p>
        ))}
      </div>
      {looks && away && (
        <Button
          variant="secondary"
          size="sm"
          className="absolute bottom-3 left-3 z-20"
          onClick={() => view.current?.lookBack()}
        >
          {LOOK_BACK}
        </Button>
      )}
      {big === "map" && (
        <ul className="absolute bottom-3 left-3 z-20 flex flex-col gap-1 rounded-md bg-popover px-2 py-1 text-popover-foreground text-xs">
          <li className="flex items-center gap-1.5">
            <span aria-hidden className="size-3 border bg-(--view-unseen)" />
            {KEY_UNSEEN}
          </li>
          <li className="flex items-center gap-1.5">
            <span aria-hidden className="size-3 border bg-(--view-unknown)" />
            {KEY_UNKNOWN}
          </li>
        </ul>
      )}
      <p id={helpId} className="sr-only">
        {EYES_HELP}
      </p>
      <p id={wordsId} className="sr-only">
        {words}
      </p>
    </section>
  );
}
