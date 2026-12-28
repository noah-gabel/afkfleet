// Option B, "From outside": the bot from above and behind, as a box with a head and its name. The person turns
// around it and goes nearer. What stands between the camera and the bot is cut away, so a roof doesn't hide it,
// and the job's spot is a mark on the ground.
import { MinusIcon, PlusIcon, RotateCcwIcon } from "lucide-react";
import type { Bot } from "../../shared/world/types";
import { useHand, type Way } from "../hand";
import type { Camera } from "../land/Picture";
import { Grip, Shown } from "../Shown";
import { Box, Fills, HowDrawn, Lines, NoView, OnView, Tools } from "../Stage";
import { useStream } from "../stream";

type Around = Omit<Camera, "isEased">;
const STEP = Math.PI / 8;
const between = (low: number, high: number, value: number) => Math.min(high, Math.max(low, value));
/** Never below the ground beside it, and nearly straight down. */
const height = (pitch: number) => between(0.12, 1.45, pitch);

const TURNS: Way<Around> = {
  home: { yaw: 0, pitch: 0.74, far: 19 },
  drag: ({ yaw, pitch, far }, right, down, wide) => {
    const by = (Math.PI * 1.25) / Math.max(420, wide);
    return { yaw: yaw - right * by, pitch: height(pitch + down * by), far };
  },
  // The camera goes the arrow's way.
  step: ({ yaw, pitch, far }, right, down) => ({
    yaw: yaw + right * STEP,
    pitch: height(pitch - (down * STEP) / 2),
    far,
  }),
  zoom: ({ yaw, pitch, far }, nearer) => ({
    yaw,
    pitch,
    far: between(4, 42, far * 0.82 ** nearer),
  }),
};

export function FromOutside({ bot }: { bot: Bot }) {
  const stream = useStream(bot);
  const hand = useHand(TURNS);
  if (stream.refusal === "needs") {
    return <NoView stream={stream} />;
  }
  return (
    <Fills bot={bot}>
      {(fill) => (
        <Box
          name="view-picture-box"
          className="absolute inset-0"
          over={<Tools bot={bot} fill={fill} kind="picture" />}
        >
          <Shown kind="outside" stream={stream} at={hand.at} />
          {stream.isUndrawable ? null : (
            <Grip
              hand={hand}
              stream={stream}
              label={`${bot.name} from outside`}
              keys="The arrows go around it, + and − nearer and further, Home goes back behind it."
            />
          )}
          <Lines stream={stream}>
            <HowDrawn stream={stream} inside />
          </Lines>
          {stream.refusal !== null || stream.isUndrawable ? null : (
            <div className="pointer-events-none absolute inset-x-2 bottom-2 z-10 flex justify-between gap-2">
              <OnView data-name="view-back" aria-disabled={!hand.isMoved} onClick={hand.back}>
                <RotateCcwIcon aria-hidden />
                Back behind it
              </OnView>
              <Zooms zoom={hand.zoom} />
            </div>
          )}
        </Box>
      )}
    </Fills>
  );
}

/** Nearer and further, for a hand without a wheel. */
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
