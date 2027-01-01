// The decided room (D7-1): two pictures at once. What the bot sees is the large one at first and the map from
// straight above the small one; a press on the small one makes it the large one, and that choice is kept. A PC
// that can't draw in 3D has the map alone. The large picture is moved by hand, the small one is one button.
import { ArrowLeftRightIcon, EyeIcon, LocateFixedIcon, MapIcon, MapPinIcon } from "lucide-react";
import { useState } from "react";
import { isGone } from "../../shared/bot/state";
import type { Bot } from "../../shared/world/types";
import { useHand } from "../hand";
import { Legend } from "../Legend";
import { LookAhead } from "../LookAhead";
import { type Large, useLarge } from "../large";
import { LOOKS } from "../looks";
import { PANS } from "../pans";
import { Grip, Shown, ShownMap } from "../Shown";
import { Asks, Box, Fills, Lines, NoView, OnView, Tools, Under, Zooms } from "../Stage";
import { useStream } from "../stream";

const LARGE = "relative col-start-1 row-start-1";
const SMALL = "relative col-start-2 row-start-1";

/** The whole of the small picture: one press makes it the large one. */
function Swap({ to, onSwap }: { to: Large; onSwap: () => void }) {
  return (
    <button
      type="button"
      data-name="view-swap"
      data-covers
      aria-label={
        to === "map" ? "Make the map the large picture" : "Make what the bot sees the large picture"
      }
      title="Make this the large picture"
      onClick={onSwap}
      className="group absolute inset-0 z-10 flex cursor-pointer items-end rounded-xl p-2 text-left"
    >
      <span className="inline-flex h-7 items-center gap-1.5 rounded-md bg-stage-panel px-2 text-note font-semibold whitespace-nowrap motion-fade group-hover:bg-stage-head [&_svg]:size-4">
        {to === "map" ? <MapIcon aria-hidden /> : <EyeIcon aria-hidden />}
        {to === "map" ? "The map" : "Its eyes"}
        <ArrowLeftRightIcon aria-hidden className="opacity-70" />
      </span>
    </button>
  );
}

export function MapAndWindow({ bot }: { bot: Bot }) {
  const stream = useStream(bot);
  const pans = useHand(PANS);
  const looks = useHand(LOOKS);
  const { large, setLarge } = useLarge();
  const [off, setOff] = useState<{ side: string; blocks: number } | null>(null);
  if (stream.isShut || (stream.refusal === "offline" && isGone(bot))) {
    return <NoView stream={stream} />;
  }
  const isOn = stream.refusal === null;
  // This PC can't draw in 3D: the map has the room, and what the person chose isn't touched.
  const isOnlyMap = stream.isUndrawable;
  const isEyes = !isOnlyMap && large === "eyes";
  /** The one that becomes small goes back to the bot first: it can't be moved there. */
  const swap = () => {
    if (isEyes) {
      looks.back();
    } else {
      pans.back();
    }
    setLarge(isEyes ? "map" : "eyes");
  };
  return (
    <Fills bot={bot}>
      {(fill) => (
        <div className="absolute inset-0 flex flex-col gap-1">
          <div
            className={
              isOnlyMap
                ? "grid min-h-0 flex-1 grid-cols-1 grid-rows-[minmax(0,1fr)]"
                : "grid min-h-0 flex-1 grid-cols-[minmax(0,1fr)_minmax(11rem,30%)] grid-rows-[minmax(0,1fr)] gap-x-2"
            }
          >
            {isOnlyMap ? null : (
              <Box key="eyes" name="view-eyes-box" className={isEyes ? LARGE : SMALL}>
                <Shown kind="eyes" stream={stream} at={looks.at} says={isEyes} />
                {isEyes ? (
                  <>
                    <Grip
                      hand={looks}
                      stream={stream}
                      label={`What ${bot.name} sees`}
                      keys="The arrows look around, Home looks ahead again."
                    />
                    <Lines stream={stream} beside="max-w-[calc(100%-18rem)]" />
                    {isOn ? (
                      <div className="pointer-events-none absolute inset-x-2 bottom-2 z-10 flex">
                        <LookAhead hand={looks} />
                      </div>
                    ) : null}
                  </>
                ) : isOn ? (
                  <Swap to="eyes" onSwap={swap} />
                ) : null}
              </Box>
            )}
            <Box key="map" name="view-map-box" className={isEyes ? SMALL : LARGE}>
              <ShownMap
                stream={stream}
                at={pans.at}
                says={!isEyes}
                onSpot={(next) => {
                  if (next?.side !== off?.side || next?.blocks !== off?.blocks) {
                    setOff(next);
                  }
                }}
              />
              {isEyes ? (
                isOn ? (
                  <Swap to="map" onSwap={swap} />
                ) : null
              ) : (
                <>
                  <Grip
                    hand={pans}
                    stream={stream}
                    label={`Map around ${bot.name}, north is up`}
                    // Whoever stands near the bot is lower down.
                    isKeysOnTop
                    keys="The arrows move the map, + and − zoom, Home goes to the bot."
                  />
                  <Lines stream={stream} beside="max-w-[calc(100%-18rem)]" />
                  {isOn ? (
                    <div className="pointer-events-none absolute inset-x-2 bottom-2 z-10 flex items-end justify-between gap-2">
                      <OnView
                        data-name="view-back"
                        aria-disabled={!pans.isMoved}
                        onClick={pans.back}
                      >
                        <LocateFixedIcon aria-hidden />
                        Back to the bot
                      </OnView>
                      {off === null ? null : (
                        <p
                          data-name="spot-is-off"
                          data-covers
                          className="inline-flex items-center gap-1.5 rounded-md bg-stage-panel px-2 py-0.5 text-note"
                        >
                          <MapPinIcon aria-hidden className="size-3.5 shrink-0" />
                          Its spot is {off.blocks} blocks{" "}
                          {off.side === "above" ? "above it" : `away, to the ${off.side}`}
                        </p>
                      )}
                      <Zooms zoom={pans.zoom} />
                    </div>
                  ) : null}
                </>
              )}
            </Box>
            {/* Over the large one, whichever it is. */}
            <div className="pointer-events-none relative z-10 col-start-1 row-start-1">
              <Tools
                bot={bot}
                fill={fill}
                kind={isOnlyMap ? "map" : "both"}
                showsHidden={stream.showsHidden}
                legend={<Legend hasSpot={bot.turns?.plan.post !== undefined} />}
              />
              <Asks stream={stream} />
            </div>
          </div>
          <Under bot={bot} stream={stream} isOnlyMap={isOnlyMap} />
        </div>
      )}
    </Fills>
  );
}
