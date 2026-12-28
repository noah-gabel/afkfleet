// Option A, "Through its eyes": the room is what the bot sees, all of its width. The person looks around by
// dragging, and the bot's own head stays where it is. What the game has over the world can be there too, and
// "Play as this bot" stands on the picture.
import { EyeIcon } from "lucide-react";
import { Health } from "../../d4/Health";
import { Slots } from "../../d4/Slots";
import { LastLines } from "../../d4/Stage";
import { useTold } from "../../d4/told";
import { useViewSwitches } from "../../frame/view";
import { cx } from "../../shared/ui";
import type { Bot } from "../../shared/world/types";
import { type Hand, useHand, type Way } from "../hand";
import type { Camera } from "../land/Picture";
import { GameWords, PlayButton } from "../Playing";
import { Grip, Shown } from "../Shown";
import { Box, Fills, HowDrawn, Lines, NoView, ON_IT, OnView, Tools } from "../Stage";
import { useStream } from "../stream";

type Look = Omit<Camera, "isEased">;
const QUARTER = Math.PI / 2;
/** One press of an arrow: an eighth of a half turn. */
const STEP = Math.PI / 8;

/** It looks half down already where it stands, so this much more is as far as a head goes. */
const upTo = (pitch: number) => Math.min(QUARTER + 0.3, Math.max(-QUARTER + 0.45, pitch));

const LOOKS: Way<Look> = {
  home: { yaw: 0, pitch: 0, far: 0 },
  // The picture follows the hand: all of its width is a little more than a half turn.
  drag: ({ yaw, pitch, far }, right, down, wide) => {
    const by = (Math.PI * 1.25) / Math.max(420, wide);
    return { yaw: yaw + right * by, pitch: upTo(pitch + down * by), far };
  },
  step: ({ yaw, pitch, far }, right, down) => ({
    yaw: yaw - right * STEP,
    pitch: upTo(pitch - (down * STEP) / 2),
    far,
  }),
  zoom: null,
};

export function ThroughItsEyes({ bot }: { bot: Bot }) {
  const stream = useStream(bot);
  const hand = useHand(LOOKS);
  const { over } = useViewSwitches();
  if (stream.refusal === "needs") {
    return <NoView stream={stream} />;
  }
  const isOn = stream.refusal === null;
  const hasGame = over === "hud" && isOn && !stream.isUndrawable && stream.starting === null;
  return (
    <Fills bot={bot}>
      {(fill) => (
        <Box
          name="view-picture-box"
          className="absolute inset-0"
          over={
            <>
              <Tools bot={bot} fill={fill} kind="picture" />
              <Foot
                bot={bot}
                hand={hand}
                hasBack={isOn && !stream.isUndrawable}
                hasGame={hasGame}
              />
            </>
          }
        >
          {/* What's said about the person's own game stands on it already. */}
          <Shown kind="eyes" stream={stream} at={hand.at} says={stream.refusal !== "mine"} />
          {stream.isUndrawable ? null : (
            <Grip
              hand={hand}
              stream={stream}
              label={`What ${bot.name} sees`}
              keys="The arrows look around, Home looks where it looks."
            />
          )}
          <Lines stream={stream}>
            <HowDrawn stream={stream} inside />
          </Lines>
        </Box>
      )}
    </Fills>
  );
}

/** The picture's lower edge: the way back for the camera, what the game has there, and the button that plays. */
function Foot({
  bot,
  hand,
  hasBack,
  hasGame,
}: {
  bot: Bot;
  hand: Hand<Look>;
  hasBack: boolean;
  hasGame: boolean;
}) {
  return (
    <div className="pointer-events-none absolute inset-x-2 top-11 bottom-2 z-10 flex flex-col justify-end gap-1.5">
      <div className="flex min-h-0 flex-1 items-end justify-between gap-3">
        {hasGame ? (
          <div className={cx("contents", ON_IT)}>
            <LastLines bot={bot} />
          </div>
        ) : (
          <span />
        )}
        <div className="flex max-h-full min-h-0 w-144 max-w-full shrink-0 flex-col justify-end empty:hidden">
          <GameWords bot={bot} onPicture />
        </div>
      </div>
      <div
        className={cx(
          "grid shrink-0 items-end gap-2",
          ON_IT,
          hasGame ? "grid-cols-[1fr_minmax(0,20rem)_1fr]" : "grid-cols-[1fr_auto]",
        )}
      >
        {hasBack ? (
          <OnView
            data-name="view-back"
            aria-disabled={!hand.isMoved}
            className="justify-self-start"
            onClick={hand.back}
          >
            <EyeIcon aria-hidden />
            Look where it looks
          </OnView>
        ) : (
          <span />
        )}
        {hasGame ? <Hud bot={bot} /> : null}
        <div
          data-name="play-on-picture"
          className="pointer-events-auto justify-self-end rounded-lg bg-stage-panel p-1"
        >
          <PlayButton bot={bot} />
        </div>
      </div>
    </div>
  );
}

/** Hearts and hunger over the hotbar, as the game has them (D4-2). */
function Hud({ bot }: { bot: Bot }) {
  const told = useTold(bot);
  return (
    <div
      data-name="view-hud"
      className="pointer-events-auto flex flex-col gap-1 rounded-lg bg-stage-panel p-1.5"
    >
      <Health bot={bot} told={told} nameless wide />
      <Slots bot={bot} told={told} only="hotbar" onStage />
    </div>
  );
}
