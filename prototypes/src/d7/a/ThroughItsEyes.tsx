// Option A, "Through its eyes": the room is what the bot sees, all of its width. The person looks around by
// dragging, and the bot's own head stays where it is. What the game has over the world can be there too, and
// "Play as this bot" stands on the picture.
import { useContext, useLayoutEffect } from "react";
import { Health } from "../../d4/Health";
import { Slots } from "../../d4/Slots";
import { LastLines } from "../../d4/Stage";
import { useTold } from "../../d4/told";
import { useViewSwitches } from "../../frame/view";
import { cx } from "../../shared/ui";
import type { Bot } from "../../shared/world/types";
import { EyesPicture, LookAhead } from "../Eyes";
import { type Hand, useHand } from "../hand";
import { LOOKS, type Look } from "../looks";
import {
  GameWords,
  OnPictureContext,
  PlayButton,
  useIsTheirGame,
  useSaysOnPicture,
} from "../Playing";
import { Asks, Box, type Fill, Fills, Lines, NoView, OnIt, Tools, Under } from "../Stage";
import { type Stream, useStream } from "../stream";

export function ThroughItsEyes({ bot }: { bot: Bot }) {
  const stream = useStream(bot);
  if (stream.refusal === "needs") {
    return <NoView stream={stream} />;
  }
  return <Fills bot={bot}>{(fill) => <Room bot={bot} stream={stream} fill={fill} />}</Fills>;
}

function Room({ bot, stream, fill }: { bot: Bot; stream: Stream; fill: Fill }) {
  const hand = useHand(LOOKS);
  const { over } = useViewSwitches();
  // In a small window the words about a game would cover the picture: there the page has them, over it.
  const says = useSaysOnPicture();
  const { onFilled } = useContext(OnPictureContext);
  const { isFilled } = fill;
  useLayoutEffect(() => {
    onFilled(isFilled);
    return () => onFilled(false);
  }, [isFilled, onFilled]);
  const isOn = stream.refusal === null;
  const hasGame = over === "hud" && isOn && !stream.isUndrawable && stream.starting === null;
  return (
    <div className="absolute inset-0 flex flex-col gap-1">
      <Box
        name="view-picture-box"
        className="relative min-h-0 flex-1"
        over={
          <>
            <Tools bot={bot} fill={fill} kind="picture" showsHidden={stream.showsHidden} />
            <Foot
              bot={bot}
              hand={hand}
              hasBack={isOn && !stream.isUndrawable}
              hasGame={hasGame}
              says={says}
            />
            <Asks stream={stream} />
          </>
        }
      >
        {/* What's said about the person's own game stands on it already. */}
        <EyesPicture
          bot={bot}
          stream={stream}
          hand={hand}
          says={!says || stream.refusal !== "mine"}
        />
        <Lines stream={stream} />
      </Box>
      <Under bot={bot} stream={stream} />
    </div>
  );
}

/** The picture's lower edge: the way back for the camera, what the game has there, and the button that plays. */
function Foot({
  bot,
  hand,
  hasBack,
  hasGame,
  says,
}: {
  bot: Bot;
  hand: Hand<Look>;
  hasBack: boolean;
  hasGame: boolean;
  says: boolean;
}) {
  const isElsewhere = useIsTheirGame(bot) && !says;
  return (
    <div className="pointer-events-none absolute inset-x-2 top-11 bottom-2 z-10 flex flex-col justify-end gap-1.5">
      <div className="flex min-h-0 flex-1 items-end justify-between gap-3">
        {hasGame ? (
          <OnIt>
            <div data-covers>
              <LastLines bot={bot} />
            </div>
          </OnIt>
        ) : (
          <span />
        )}
        <div
          data-covers
          className="flex max-h-full min-h-0 w-144 max-w-full shrink-0 flex-col justify-end empty:hidden"
        >
          {says ? <GameWords bot={bot} onPicture /> : null}
        </div>
      </div>
      <OnIt
        className={cx(
          "grid shrink-0 items-end gap-2",
          hasGame ? "grid-cols-[1fr_minmax(0,20rem)_1fr]" : "grid-cols-[1fr_auto]",
        )}
      >
        {hasBack ? <LookAhead hand={hand} /> : <span />}
        {hasGame ? <Hud bot={bot} /> : null}
        {/* From the press on it stands with the words, where those aren't on the picture: they push this down. */}
        {isElsewhere ? null : (
          <div
            data-name="play-on-picture"
            data-covers
            className="pointer-events-auto justify-self-end rounded-lg bg-stage-panel p-1"
          >
            <PlayButton bot={bot} />
          </div>
        )}
      </OnIt>
    </div>
  );
}

/** Hearts and hunger over the hotbar, as the game has them (D4-2). */
function Hud({ bot }: { bot: Bot }) {
  const told = useTold(bot);
  return (
    <div
      data-name="view-hud"
      data-covers
      className="pointer-events-auto flex flex-col gap-1 rounded-lg bg-stage-panel p-1.5"
    >
      <Health bot={bot} told={told} nameless wide />
      <Slots bot={bot} told={told} only="hotbar" onStage />
    </div>
  );
}
