// Option C, "A map, and a window": the room is a map from straight above, which needs no 3D and says at once who
// is near and where. Beside it a small window has the bot's own view, and the two can change places.
import { LocateFixedIcon, MapPinIcon, Maximize2Icon } from "lucide-react";
import { useRef, useState } from "react";
import { cx } from "../../shared/ui";
import type { Bot } from "../../shared/world/types";
import { Zooms } from "../b/FromOutside";
import { useHand, type Way } from "../hand";
import type { MapView } from "../land/LandMap";
import { Grip, Shown, ShownMap } from "../Shown";
import { Box, type Fill, Fills, HowDrawn, Lines, NoView, OnView, Tools } from "../Stage";
import { type Stream, useStream } from "../stream";

type Over = Omit<MapView, "isEased">;
const between = (low: number, high: number, value: number) => Math.min(high, Math.max(low, value));
/** Nobody loses the bot: the map ends a little further than what's known. */
const near = (blocks: number) => between(-60, 60, blocks);

const PANS: Way<Over> = {
  home: { x: 0, z: 0, scale: 9 },
  drag: ({ x, z, scale }, right, down) => ({
    x: near(x - right / scale),
    z: near(z - down / scale),
    scale,
  }),
  step: ({ x, z, scale }, right, down) => ({
    x: near(x + (right * 40) / scale),
    z: near(z + (down * 40) / scale),
    scale,
  }),
  zoom: ({ x, z, scale }, nearer) => ({ x, z, scale: between(2.5, 26, scale * 1.25 ** nearer) }),
};
/** The window shows what the bot looks at, and isn't turned: looking around is option A's. */
const LOOK = { yaw: 0, pitch: 0, far: 0, isEased: false };

export function MapAndWindow({ bot }: { bot: Bot }) {
  const stream = useStream(bot);
  const hand = useHand(PANS);
  const look = useRef(LOOK);
  const [large, setLarge] = useState<"map" | "window">("map");
  const [off, setOff] = useState<{ side: string; blocks: number } | null>(null);
  const boxes = useRef<HTMLDivElement>(null);
  if (stream.refusal === "needs") {
    return <NoView stream={stream} />;
  }
  const swap = (to: "map" | "window") => {
    setLarge(to);
    // The button that was pressed is gone: what it made large has the focus.
    requestAnimationFrame(() =>
      boxes.current
        ?.querySelector<HTMLElement>(`[data-key="${to}"] :is([data-name="view-grip"], button)`)
        ?.focus({ preventScroll: true }),
    );
  };
  const isOn = stream.refusal === null;
  return (
    <Fills bot={bot}>
      {(fill) => (
        <div
          ref={boxes}
          className="absolute inset-0 grid grid-cols-[minmax(0,1fr)_minmax(13rem,33%)] grid-rows-[minmax(0,1fr)_auto] gap-x-2 gap-y-1"
        >
          {(large === "map" ? (["map", "window"] as const) : (["window", "map"] as const)).map(
            (one) => {
              const isLarge = one === large;
              const place = isLarge ? "row-span-2" : "";
              return one === "map" ? (
                <MapBox
                  key="map"
                  bot={bot}
                  stream={stream}
                  hand={hand}
                  fill={fill}
                  isLarge={isLarge}
                  className={place}
                  off={off}
                  onSpot={(next) => {
                    if (next?.side !== off?.side || next?.blocks !== off?.blocks) {
                      setOff(next);
                    }
                  }}
                  onLarge={() => swap("map")}
                />
              ) : (
                <WindowBox
                  key="window"
                  bot={bot}
                  stream={stream}
                  look={look}
                  fill={fill}
                  isLarge={isLarge}
                  className={place}
                  onLarge={() => swap("window")}
                />
              );
            },
          )}
          <div data-name="window-lines" className="flex min-h-10 flex-col gap-0.5 pb-1 text-note">
            {isOn ? <HowDrawn stream={stream} /> : null}
          </div>
        </div>
      )}
    </Fills>
  );
}

function MapBox({
  bot,
  stream,
  hand,
  fill,
  isLarge,
  className,
  off,
  onSpot,
  onLarge,
}: {
  bot: Bot;
  stream: Stream;
  hand: ReturnType<typeof useHand<Over>>;
  fill: Fill;
  isLarge: boolean;
  className: string;
  /** Where the job's spot is, once it's further off than the map shows. */
  off: { side: string; blocks: number } | null;
  onSpot: (off: { side: string; blocks: number } | null) => void;
  onLarge: () => void;
}) {
  const isOn = stream.refusal === null;
  return (
    <div data-key="map" className={cx("relative min-h-0 min-w-0", className)}>
      <Box
        name="view-map-box"
        className="absolute inset-0"
        over={isLarge ? <Tools bot={bot} fill={fill} kind="map" /> : null}
      >
        <ShownMap stream={stream} at={hand.at} onSpot={onSpot} />
        <Grip
          hand={hand}
          stream={stream}
          label={`Map around ${bot.name}, north is up`}
          // Whoever stands near the bot is lower down.
          isKeysOnTop
          keys="The arrows move the map, + and − zoom, Home goes to the bot."
        />
        {isLarge ? (
          <>
            <Lines stream={stream} />
            {isOn ? (
              <div className="pointer-events-none absolute inset-x-2 bottom-2 z-10 flex items-end justify-between gap-2">
                <OnView data-name="view-back" aria-disabled={!hand.isMoved} onClick={hand.back}>
                  <LocateFixedIcon aria-hidden />
                  Back to the bot
                </OnView>
                {off === null ? null : (
                  <p
                    data-name="spot-is-off"
                    className="inline-flex items-center gap-1.5 rounded-md bg-stage-panel px-2 py-0.5 text-note"
                  >
                    <MapPinIcon aria-hidden className="size-3.5 shrink-0" />
                    Its spot is {off.blocks} blocks away, to the {off.side}
                  </p>
                )}
                <Zooms zoom={hand.zoom} />
              </div>
            ) : null}
          </>
        ) : (
          <MakeLarge name="map-large" what="the map" onLarge={onLarge} />
        )}
      </Box>
    </div>
  );
}

function WindowBox({
  bot,
  stream,
  look,
  fill,
  isLarge,
  className,
  onLarge,
}: {
  bot: Bot;
  stream: Stream;
  look: Parameters<typeof Shown>[0]["at"];
  fill: Fill;
  isLarge: boolean;
  className: string;
  onLarge: () => void;
}) {
  return (
    <div data-key="window" className={cx("relative min-h-0 min-w-0", className)}>
      <Box
        name="view-window"
        className="absolute inset-0"
        over={isLarge ? <Tools bot={bot} fill={fill} kind="picture" /> : null}
      >
        <Shown kind="eyes" stream={stream} at={look} says={isLarge} />
        {isLarge ? (
          <Lines stream={stream} />
        ) : stream.refusal === null && !stream.isUndrawable ? (
          <MakeLarge name="window-large" what="its own view" onLarge={onLarge} />
        ) : null}
      </Box>
    </div>
  );
}

const MakeLarge = ({
  name,
  what,
  onLarge,
}: {
  name: string;
  what: string;
  onLarge: () => void;
}) => (
  <OnView
    data-name={name}
    aria-label={`Make ${what} large`}
    className="absolute top-2 right-2 z-10"
    onClick={onLarge}
  >
    <Maximize2Icon aria-hidden />
    Make it large
  </OnView>
);
