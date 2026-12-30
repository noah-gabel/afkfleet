// A picture in its box: drawn while the stream is there, and otherwise what's said in its place. It's made when
// it's first needed, and all of it is given back when it goes. A PC that slept has lost it: then it's made once
// more, and if that fails too, it says that it can't be drawn.
import { type ReactNode, type RefObject, useEffect, useId, useRef, useState } from "react";
import { useViewSwitches } from "../frame/view";
import { mannerOf } from "../shared/motion/styles";
import { cx } from "../shared/ui";
import type { Bot } from "../shared/world/types";
import { type Hand, useHand } from "./hand";
import { nearWords } from "./land/beings";
import { LandMap, type MapView } from "./land/LandMap";
import { type Camera, Picture } from "./land/Picture";
import { tilesOf } from "./land/tiles";
import { PANS } from "./pans";
import { Says } from "./Stage";
import type { Stream } from "./stream";

export const CANNOT_DRAW = {
  says: "This PC can't draw the view.",
  helps: "Its graphics can't show a picture in 3D. Who's near the bot is still said below.",
};
/** Lost again so soon after it was made anew, in milliseconds: then it can't be drawn. */
const TOO_SOON = 5_000;

type Drawing = { end: () => void; lose?: () => void };

const isStill = (element: Element | null) => element !== null && mannerOf(element).reduced;

/** Whether the picture can be drawn at all; the panel can say it can't, and so can the browser. */
function useDrawn(
  stream: Stream,
  make: (place: HTMLElement, onDrawn: (isWhole: boolean) => void, onLost: () => void) => Drawing,
  again: string,
) {
  const place = useRef<HTMLDivElement>(null);
  const [is, setIs] = useState<"coming" | "there" | "again" | "cannot">("coming");
  /** How often it was made anew since it was lost, and when the last time was. */
  const [tries, setTries] = useState(0);
  const lostAt = useRef<number | null>(null);
  const drawing = useRef<Drawing | null>(null);
  const maker = useRef(make);
  maker.current = make;
  const isOn = stream.refusal === null;
  // biome-ignore lint/correctness/useExhaustiveDependencies: `again` and `tries` are reasons to make it anew
  useEffect(() => {
    const { current } = place;
    if (current === null || !isOn) {
      lostAt.current = null;
      return undefined;
    }
    const isAgain = lostAt.current !== null && performance.now() - lostAt.current < TOO_SOON;
    const comes = isAgain ? "again" : "coming";
    setIs(comes);
    try {
      const made = maker.current(
        current,
        (isWhole) => setIs(isWhole ? "there" : comes),
        () => {
          if (lostAt.current !== null && performance.now() - lostAt.current < TOO_SOON) {
            setIs("cannot");
            return;
          }
          lostAt.current = performance.now();
          setIs("again");
          setTries((now) => now + 1);
        },
      );
      drawing.current = made;
      return () => {
        drawing.current = null;
        made.end();
      };
    } catch {
      setIs("cannot");
      return undefined;
    }
  }, [isOn, again, tries]);
  // Then the option has another picture, or says so, and nothing is drawn here any more.
  const { fails } = stream;
  useEffect(() => {
    if (is === "cannot") {
      fails();
    }
  }, [is, fails]);
  // The bar takes it away, as a PC does that slept.
  const { times } = stream.lost;
  const known = useRef(times);
  useEffect(() => {
    if (known.current !== times) {
      known.current = times;
      drawing.current?.lose?.();
    }
  }, [times]);
  return { place, is };
}

/** Where no picture can be drawn: the sentence, or as the tuning panel says the map, which needs no 3D. */
function Cannot({ bot, stream }: { bot: Bot; stream: Stream }) {
  const { cannot } = useViewSwitches();
  const hand = useHand(PANS);
  return cannot !== "map" ? (
    <Says name="view-cannot" {...CANNOT_DRAW} />
  ) : (
    <>
      <ShownMap stream={stream} at={hand.at} onSpot={() => {}} />
      <Grip
        hand={hand}
        stream={stream}
        label={`Map around ${bot.name}, north is up`}
        isKeysOnTop
        keys="The arrows move the map, + and − zoom, Home goes to the bot."
      />
      <p
        data-name="map-instead"
        className="pointer-events-none absolute bottom-2 left-2 z-10 rounded-md bg-stage-panel px-2 py-0.5 text-note"
      >
        This PC can't draw the view, so here's a map.
      </p>
    </>
  );
}

/** The picture in 3D: through the bot's eyes, or from outside. */
export function Shown({
  kind,
  bot,
  stream,
  at,
  says = true,
}: {
  kind: "eyes" | "outside";
  bot: Bot;
  stream: Stream;
  at: RefObject<Camera>;
  /** Why there's none is said here; without it only that this PC can't. */
  says?: boolean;
}) {
  return stream.isUndrawable && stream.refusal === null ? (
    <Cannot bot={bot} stream={stream} />
  ) : (
    <Drawn kind={kind} stream={stream} at={at} says={says} />
  );
}

function Drawn({
  kind,
  stream,
  at,
  says,
}: {
  kind: "eyes" | "outside";
  stream: Stream;
  at: RefObject<Camera>;
  says: boolean;
}) {
  const now = useRef(stream);
  now.current = stream;
  const { place, is } = useDrawn(
    stream,
    (element, onDrawn, onLost) => {
      if (now.current.lost.isForGood) {
        throw new Error("the graphics are gone");
      }
      let picture: Picture | null = null;
      let isOver = false;
      const ask = () => ({
        scene: now.current.scene(),
        camera: at.current,
        reach: now.current.reach,
        rate: now.current.rate,
        isStill: isStill(element),
      });
      if (stream.hasTextures) {
        tilesOf()
          .then((tiles) => {
            if (isOver) {
              tiles?.texture.dispose();
            } else {
              picture = new Picture(element, kind, tiles, ask, onDrawn, onLost);
            }
          })
          .catch(() => {
            // Without them it's drawn in plain colours, like anywhere else.
            if (!isOver) {
              try {
                picture = new Picture(element, kind, null, ask, onDrawn, onLost);
              } catch {
                onLost();
              }
            }
          });
      } else {
        picture = new Picture(element, kind, null, ask, onDrawn, onLost);
      }
      return {
        lose: () => picture?.lose(),
        end: () => {
          isOver = true;
          picture?.end();
        },
      };
    },
    `${kind} ${stream.hasTextures}`,
  );
  return (
    <>
      <div ref={place} data-name={`drawn-${kind}`} className="absolute inset-0" />
      <InPlace
        stream={stream}
        isThere={is === "there"}
        says={says}
        {...(is === "again" ? { coming: "This PC lost the picture. Drawing it once more…" } : {})}
      />
    </>
  );
}

/** The map from above, which needs no 3D. */
export function ShownMap({
  stream,
  at,
  says = true,
  onSpot,
}: {
  stream: Stream;
  at: RefObject<MapView>;
  says?: boolean;
  onSpot: (off: { side: string; blocks: number } | null) => void;
}) {
  const now = useRef({ stream, onSpot });
  now.current = { stream, onSpot };
  const { place } = useDrawn(
    stream,
    (element) => {
      const map = new LandMap(
        element,
        () => ({
          scene: now.current.stream.scene(),
          view: at.current,
          // A map costs little, so a slow PC has all of it.
          reach: now.current.stream.asked,
          isStill: isStill(element),
        }),
        (off) => now.current.onSpot(off),
      );
      return map;
    },
    "map",
  );
  return (
    <>
      <div ref={place} data-name="drawn-map" className="absolute inset-0" />
      <InPlace stream={stream} isThere says={says} />
    </>
  );
}

function InPlace({
  stream: { refusal, words, again, starting },
  isThere,
  says,
  coming = "Getting the view…",
}: {
  stream: Stream;
  isThere: boolean;
  says: boolean;
  /** What's said while it isn't drawn yet. */
  coming?: string;
}) {
  if (refusal !== null && words !== null) {
    return says ? (
      <Says name="view-not-now" {...words} again={again} />
    ) : (
      <div className="absolute inset-0 bg-view-off" />
    );
  }
  return starting !== null || !isThere ? (
    says ? (
      <Says name="view-starting" says={starting ?? coming} />
    ) : (
      <div className="absolute inset-0 bg-view-off" />
    )
  ) : null;
}

/**
 * What takes hold of a picture: one stop of Tab over all of it. What the keys do and who's near the bot is said
 * to whoever doesn't see it.
 */
export function Grip<T>({
  hand,
  stream,
  label,
  keys,
  isKeysOnTop = false,
  children,
}: {
  hand: Hand<T>;
  stream: Stream;
  label: string;
  /** What the keys do, in a line, over the picture's lower edge or under its upper one. */
  keys: string;
  isKeysOnTop?: boolean;
  children?: ReactNode;
}) {
  const about = useId();
  const scene = stream.refusal === null && stream.starting === null ? stream.scene() : null;
  return scene === null ? null : (
    <>
      <div
        {...hand.holds}
        role="application"
        aria-label={label}
        aria-describedby={about}
        // biome-ignore lint/a11y/noNoninteractiveTabindex: the picture is moved by the arrows
        tabIndex={0}
        data-name="view-grip"
        className="holds-picture peer absolute inset-0 cursor-grab touch-none active:cursor-grabbing"
      />
      <p
        data-name="view-keys"
        aria-hidden
        className={cx(
          "pointer-events-none absolute left-2 hidden rounded-md bg-stage-panel px-2 py-0.5 text-note peer-focus-visible:block",
          isKeysOnTop ? "top-10.5" : "bottom-12",
        )}
      >
        {keys}
      </p>
      <p id={about} className="sr-only">
        {keys} {nearWords(scene, stream.asked * 16)}
      </p>
      {children}
    </>
  );
}
