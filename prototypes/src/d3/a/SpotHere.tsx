// D7: "Use where it stands now", in the notice after a game as on the job's card: what it does is said beside
// it without promising a sale, and "Undo" is there for a while, since the old spot is gone with one press. The
// tuning panel has the other way too: then it asks first. It's never there where nobody chose the place: after a
// death, in another world, or while the job lacks its tool.
import { useState } from "react";
import { useTooSoon } from "../../d7/useTooSoon";
import { Confirm } from "../../d9/Confirm";
import { useControls } from "../../frame/rights";
import { useViewSwitches } from "../../frame/view";
import { Button } from "../../shared/ui";
import type { Bot } from "../../shared/world/types";
import { offersHere, PLAYED } from "../../shared/world/viewing";
import { useWorld } from "../../shared/world/world";
import { useSpotHere } from "./useSpotHere";

/** Whether there's something to press: the place can be its spot, or has just become it. */
export function useHasSpotHere(bot: Bot): boolean {
  const { view } = useWorld().world;
  const controls = useControls()(bot);
  const canSet = useSpotHere(bot) !== null;
  return (
    controls &&
    canSet &&
    bot.name === PLAYED &&
    bot.state === "online" &&
    view !== null &&
    (view.oldSpot !== null || offersHere(bot, view))
  );
}

export function SpotHere({ bot }: { bot: Bot }) {
  const { world, act } = useWorld();
  const { here } = useViewSwitches();
  const setSpot = useSpotHere(bot);
  const has = useHasSpotHere(bot);
  const [asks, setAsks] = useState(false);
  // "Undo" comes where the button was: a double click must not take back what its first half did.
  const isTooSoon = useTooSoon(world.view?.oldSpot == null ? "use" : "undo");
  if (!has || setSpot === null) {
    return null;
  }
  const use = () => {
    setAsks(false);
    act({ type: "view", step: { do: "keep-spot" } });
    setSpot();
    act({ type: "view", step: { do: "new-spot" } });
  };
  if (world.view?.oldSpot != null) {
    return (
      <>
        <Button
          data-name="undo-spot"
          variant="outline"
          size="sm"
          onClick={() => {
            if (!isTooSoon()) {
              act({ type: "view", step: { do: "undo-spot" } });
            }
          }}
        >
          Undo
        </Button>
        <span className="min-w-0 flex-1 basis-56 text-note text-muted-foreground">
          Undo gives {bot.name} its old spot back.
        </span>
      </>
    );
  }
  return asks ? (
    <Confirm name="use-here-confirm" yes="Use this place" onYes={use} onNo={() => setAsks(false)}>
      {bot.name}'s old spot is given up. Its job goes on here, if there's something to do here.
    </Confirm>
  ) : (
    <>
      <Button
        data-name="use-here"
        variant="outline"
        size="sm"
        onClick={() => {
          if (!isTooSoon()) {
            if (here === "asks") {
              setAsks(true);
            } else {
              use();
            }
          }
        }}
      >
        Use where it stands now
      </Button>
      <span
        data-name="use-here-means"
        className="min-w-0 flex-1 basis-56 text-note text-muted-foreground"
      >
        This becomes {bot.name}'s spot. Its job goes on here, if there's something to do here.
      </span>
    </>
  );
}
