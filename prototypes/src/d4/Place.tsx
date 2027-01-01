// Where the bot stands, for who manages it, behind a button (D4-9): anybody who sees a base's coordinates can go
// there, and a screen can be shared or filmed.
import { CheckIcon, CopyIcon, EyeOffIcon, MapPinIcon } from "lucide-react";
import { useContext, useEffect, useState } from "react";
import { axis } from "../d3/a/SpotField";
import { copyText } from "../frame/copy";
import { PlaceContext } from "../frame/page";
import { useManages } from "../frame/rights";
import { Button, cx } from "../shared/ui";
import type { Spot } from "../shared/world/turnTypes";
import type { Bot } from "../shared/world/types";
import { type BotTold, FADED } from "./told";

/** Its farm lies to the north of every spot here: the block a bot looks at is two in front of it. */
const DIRECTION = "facing\u00a0north";
const COPIED_FOR = 2_000;

export function Place({ bot, told: { quiet, isHidden, place: is } }: { bot: Bot; told: BotTold }) {
  const manages = useManages()(bot);
  const shown = useContext(PlaceContext);
  const { turns } = bot;
  if (!manages || turns === null || shown === null || isHidden || quiet === "too-old") {
    return null;
  }
  if (!shown.isShown) {
    return (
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
      className="text-note leading-7 text-muted-foreground"
    >
      <MapPinIcon aria-hidden className="mr-1.5 inline size-3.5 align-[-0.15em]" />
      {is === "unknown" ? (
        "Where it stands isn't known right now. "
      ) : (
        <span className={isLast ? FADED : undefined}>
          {isLast ? "Stood at " : null}
          <span className="font-mono text-xs">
            x&nbsp;{axis(at.x)} y&nbsp;{axis(at.y)} z&nbsp;{axis(at.z)}
          </span>{" "}
          · {world} · {DIRECTION}{" "}
        </span>
      )}
      <span className="whitespace-nowrap">
        {is === "known" ? <Copy spot={at} /> : null}
        <button
          type="button"
          data-name="hide-place"
          aria-label="Hide where it stands"
          onClick={() => shown.setShown(false)}
          className={cx(SMALL, "hover:bg-accent")}
        >
          <EyeOffIcon aria-hidden className="size-3.5" />
          Hide
        </button>
      </span>
    </p>
  );
}

const SMALL =
  "inline-flex h-6 items-center gap-1 rounded-md px-1.5 align-middle leading-none font-semibold motion-fade";

function Copy({ spot }: { spot: Spot }) {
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
      className={cx(SMALL, "text-foreground hover:bg-accent")}
    >
      <Icon aria-hidden className="size-3.5" />
      {copied === null ? "Copy" : copied ? "Copied" : "It wasn't copied"}
    </button>
  );
}
