// Option C, "A map, and a window": the room is a map from straight above, which needs no 3D and says at once who
// is near and where. Beside it a small window has the bot's own view, and the two change places with one press.
import { LocateFixedIcon, MapIcon, MapPinIcon } from "lucide-react";
import { useRef, useState } from "react";
import type { Bot } from "../../shared/world/types";
import { Zooms } from "../b/FromOutside";
import { EyesPicture, EyesSwitch, LookAhead } from "../Eyes";
import { useHand } from "../hand";
import { Legend } from "../Legend";
import { LOOKS } from "../looks";
import { PANS } from "../pans";
import { Grip, Shown, ShownMap } from "../Shown";
import { Asks, Box, Fills, Lines, NoView, OnView, Tools, Under } from "../Stage";
import { useStream } from "../stream";

/** The small window shows what the bot looks at, and isn't turned. */
const LOOK = { yaw: 0, pitch: 0, far: 0, isEased: false };
const LARGE = "relative col-start-1 row-start-1";
const SMALL = "relative col-start-2 row-start-1";

export function MapAndWindow({ bot }: { bot: Bot }) {
  const stream = useStream(bot);
  const hand = useHand(PANS);
  const turned = useHand(LOOKS);
  const look = useRef(LOOK);
  const [isEyes, setEyes] = useState(false);
  const [off, setOff] = useState<{ side: string; blocks: number } | null>(null);
  if (stream.refusal === "needs") {
    return <NoView stream={stream} />;
  }
  const isOn = stream.refusal === null;
  const map = (
    <ShownMap
      stream={stream}
      at={hand.at}
      says={!isEyes}
      onSpot={(next) => {
        if (next?.side !== off?.side || next?.blocks !== off?.blocks) {
          setOff(next);
        }
      }}
    />
  );
  return (
    <Fills bot={bot}>
      {(fill) => (
        <div className="absolute inset-0 flex flex-col gap-1">
          <div className="grid min-h-0 flex-1 grid-cols-[minmax(0,1fr)_minmax(11rem,30%)] grid-rows-[minmax(0,1fr)] gap-x-2">
            <Box key="map" name="view-map-box" className={isEyes ? SMALL : LARGE}>
              {map}
              {isEyes ? null : (
                <>
                  <Grip
                    hand={hand}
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
                        aria-disabled={!hand.isMoved}
                        onClick={hand.back}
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
                      <Zooms zoom={hand.zoom} />
                    </div>
                  ) : null}
                </>
              )}
            </Box>
            <Box key="window" name="view-window" className={isEyes ? LARGE : SMALL}>
              {isEyes ? (
                <>
                  <EyesPicture bot={bot} stream={stream} hand={turned} />
                  <Lines stream={stream} beside="max-w-[calc(100%-18rem)]" />
                  {isOn && !stream.isUndrawable ? (
                    <div className="pointer-events-none absolute inset-x-2 bottom-2 z-10 flex">
                      <LookAhead hand={turned} />
                    </div>
                  ) : null}
                </>
              ) : (
                <Shown kind="eyes" bot={bot} stream={stream} at={look} says={false} />
              )}
            </Box>
            {/* One place for both, so whoever pressed the switch keeps the focus on it. */}
            <div className="pointer-events-none relative z-10 col-start-1 row-start-1">
              <Tools
                bot={bot}
                fill={fill}
                kind={isEyes ? "picture" : "map"}
                showsHidden={stream.showsHidden}
                legend={
                  isEyes ? undefined : <Legend hasSpot={bot.turns?.plan.post !== undefined} />
                }
              >
                {isOn ? (
                  <EyesSwitch
                    isEyes={isEyes}
                    own="The map"
                    icon={<MapIcon aria-hidden />}
                    onSwitch={() => setEyes(!isEyes)}
                  />
                ) : null}
              </Tools>
              <Asks stream={stream} />
            </div>
          </div>
          <Under bot={bot} stream={stream} />
        </div>
      )}
    </Fills>
  );
}
