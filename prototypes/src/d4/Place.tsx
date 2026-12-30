// Where the bot stands, for who manages it: anybody who sees a base's coordinates can go there, and a
// screen can be shared or filmed. So the line can also wait behind a button (the tuning panel's switch).
import { CheckIcon, CopyIcon, EyeOffIcon, MapPinIcon } from "lucide-react";
import { useContext, useEffect, useState } from "react";
import { axis } from "../d3/a/SpotField";
import { copyText } from "../frame/copy";
import { PlaceContext } from "../frame/page";
import { useManages } from "../frame/rights";
import { useViewSwitches } from "../frame/view";
import { Button, cx } from "../shared/ui";
import type { Spot } from "../shared/world/turnTypes";
import type { Bot } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { type BotTold, FADED, useSwitches } from "./told";

/** Its farm lies to the north of every spot here: the block a bot looks at is two in front of it. */
const DIRECTION = "facing\u00a0north";
const COPIED_FOR = 2_000;

export function Place({
  bot,
  told: { quiet, isHidden, place: is },
  onStage = false,
}: {
  bot: Bot;
  told: BotTold;
  onStage?: boolean;
}) {
  const manages = useManages()(bot);
  const { place } = useSwitches();
  const shown = useContext(PlaceContext);
  const { turns } = bot;
  const { world: now } = useWorld();
  const { place: whilePlayed } = useViewSwitches();
  if (now.view !== null && manages && whilePlayed === "goes" && bot.playedBy !== undefined) {
    // D7's switch: somebody's own way through the world is nobody else's.
    return (
      <p data-name="place-not-now" className="text-note leading-7 text-muted-foreground">
        Where it stands isn't shown while {bot.playedBy} plays
      </p>
    );
  }
  if (!manages || turns === null || shown === null || isHidden || quiet === "too-old") {
    return null;
  }
  const ground = onStage && "rounded-md bg-stage-panel text-game-fg [--ring:var(--game-fg)]";
  if (!shown.isShown) {
    return onStage ? (
      <button
        type="button"
        data-name="show-place"
        onClick={() => shown.setShown(true)}
        className={cx("flex h-7 items-center gap-1.5 px-2 text-note hover:bg-stage-head", ground)}
      >
        <MapPinIcon aria-hidden className="size-3.5" />
        Show where it stands
      </button>
    ) : (
      <Button
        data-name="show-place"
        variant="ghost"
        size="sm"
        className="-ml-2 self-start"
        onClick={() => shown.setShown(true)}
      >
        <MapPinIcon aria-hidden />
        Show where it stands
      </Button>
    );
  }
  const { at, world } = turns;
  const isLast = is === "last";
  return (
    // One line of text with its buttons at its end: where it's longer than its place, it goes on below.
    <p
      data-name="place"
      data-last={isLast || undefined}
      className={cx("text-note leading-7", onStage ? "px-2" : "text-muted-foreground", ground)}
    >
      <MapPinIcon aria-hidden className="mr-1.5 inline size-3.5 align-[-0.15em]" />
      {is === "unknown" ? (
        "Where it stands isn't known right now. "
      ) : (
        <span className={isLast ? FADED[onStage ? "stage" : "page"] : undefined}>
          {isLast ? "Stood at " : null}
          <span className="font-mono text-xs">
            x&nbsp;{axis(at.x)} y&nbsp;{axis(at.y)} z&nbsp;{axis(at.z)}
          </span>{" "}
          · {world} · {DIRECTION}{" "}
        </span>
      )}
      <span className="whitespace-nowrap">
        {is === "known" ? <Copy spot={at} onStage={onStage} /> : null}
        {place === "asked" ? (
          <button
            type="button"
            data-name="hide-place"
            aria-label="Hide where it stands"
            onClick={() => shown.setShown(false)}
            className={cx(SMALL, onStage ? "hover:bg-stage-head" : "hover:bg-accent")}
          >
            <EyeOffIcon aria-hidden className="size-3.5" />
            Hide
          </button>
        ) : null}
      </span>
    </p>
  );
}

const SMALL =
  "inline-flex h-6 items-center gap-1 rounded-md px-1.5 align-middle leading-none font-semibold motion-fade";

function Copy({ spot, onStage }: { spot: Spot; onStage: boolean }) {
  const [copied, setCopied] = useState<boolean | null>(null);
  useEffect(() => {
    if (copied === null) {
      return;
    }
    const timer = window.setTimeout(() => setCopied(null), COPIED_FOR);
    return () => window.clearTimeout(timer);
  }, [copied]);
  const Icon = copied === true ? CheckIcon : CopyIcon;
  return (
    <button
      type="button"
      data-name="copy-place"
      onClick={() => void copyText(`${spot.x} ${spot.y} ${spot.z}`).then(setCopied)}
      className={cx(SMALL, onStage ? "hover:bg-stage-head" : "text-foreground hover:bg-accent")}
    >
      <Icon aria-hidden className="size-3.5" />
      {copied === null ? "Copy" : copied ? "Copied" : "It wasn't copied"}
    </button>
  );
}
