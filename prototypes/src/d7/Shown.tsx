// A picture in its box: drawn while the stream is there, and otherwise what's said in its place. It's made when
// it's first needed, and all of it is given back when it goes.
import { type ReactNode, type RefObject, useEffect, useId, useRef, useState } from "react";
import { mannerOf } from "../shared/motion/styles";
import { cx } from "../shared/ui";
import type { Hand } from "./hand";
import { nearWords } from "./land/beings";
import { LandMap, type MapView } from "./land/LandMap";
import { type Camera, Picture } from "./land/Picture";
import { tilesOf } from "./land/tiles";
import { Says } from "./Stage";
import type { Stream } from "./stream";

export const CANNOT_DRAW = {
  says: "This PC can't draw the view.",
  helps: "Its graphics don't do what the picture takes. On another PC it works.",
};

const isStill = (element: Element | null) => element !== null && mannerOf(element).reduced;

/** Whether the picture can be drawn at all; the panel can say it can't, and so can the browser. */
function useDrawn(
  stream: Stream,
  make: (place: HTMLElement, onDrawn: (isWhole: boolean) => void) => { end: () => void },
  again: string,
) {
  const place = useRef<HTMLDivElement>(null);
  const [is, setIs] = useState<"coming" | "there" | "cannot">("coming");
  const maker = useRef(make);
  maker.current = make;
  const isOn = stream.refusal === null;
  // biome-ignore lint/correctness/useExhaustiveDependencies: `again` is a reason to make it anew
  useEffect(() => {
    const { current } = place;
    if (current === null || !isOn) {
      return undefined;
    }
    setIs("coming");
    try {
      const drawing = maker.current(current, (isWhole) => setIs(isWhole ? "there" : "coming"));
      return () => drawing.end();
    } catch {
      setIs("cannot");
      return undefined;
    }
  }, [isOn, again]);
  return { place, is };
}

/** The picture in 3D: through the bot's eyes, or from outside. */
export function Shown({
  kind,
  stream,
  at,
  says = true,
}: {
  kind: "eyes" | "outside";
  stream: Stream;
  at: RefObject<Camera>;
  /** Why there's none is said here; without it only that this PC can't. */
  says?: boolean;
}) {
  return stream.isUndrawable && stream.refusal === null ? (
    <Says name="view-cannot" {...CANNOT_DRAW} />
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
    (element, onDrawn) => {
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
              picture = new Picture(element, kind, tiles, ask, onDrawn);
            }
          })
          .catch(() => {
            // Without them it's drawn in plain colours, like anywhere else.
            if (!isOver) {
              picture = new Picture(element, kind, null, ask, onDrawn);
            }
          });
      } else {
        picture = new Picture(element, kind, null, ask, onDrawn);
      }
      return {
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
      {is === "cannot" && stream.refusal === null ? (
        <Says name="view-cannot" {...CANNOT_DRAW} />
      ) : (
        <InPlace stream={stream} isThere={is === "there"} says={says} />
      )}
    </>
  );
}

/** The map from above, which needs no 3D. */
export function ShownMap({
  stream,
  at,
  onSpot,
}: {
  stream: Stream;
  at: RefObject<MapView>;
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
      <InPlace stream={stream} isThere says />
    </>
  );
}

function InPlace({
  stream: { refusal, words, again, starting },
  isThere,
  says,
}: {
  stream: Stream;
  isThere: boolean;
  says: boolean;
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
      <Says name="view-starting" says={starting ?? "Getting the view…"} />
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
        {keys} {nearWords(scene)}
      </p>
      {children}
    </>
  );
}
