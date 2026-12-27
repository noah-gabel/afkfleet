// Where the bot stands, for who manages it: anybody who sees a base's coordinates can go there, and a
// screen can be shared or filmed. So the line can also wait behind a button (the tuning panel's switch).
import { CheckIcon, CopyIcon, EyeOffIcon, MapPinIcon } from "lucide-react";
import { useEffect, useState } from "react";
import { axis } from "../d3/a/SpotField";
import { copyText } from "../frame/copy";
import { useManages } from "../frame/rights";
import { Button, cx } from "../shared/ui";
import type { Spot } from "../shared/world/turnTypes";
import type { Bot } from "../shared/world/types";
import { type BotTold, useSwitches } from "./told";

/** Its farm lies to the north of every spot here: the block a bot looks at is two in front of it. */
const DIRECTION = "facing\u00a0north";
const COPIED_FOR = 2_000;

export function Place({
  bot,
  told: { quiet },
  onStage = false,
}: {
  bot: Bot;
  told: BotTold;
  onStage?: boolean;
}) {
  const manages = useManages()(bot);
  const { place } = useSwitches();
  const [open, setOpen] = useState(false);
  const { turns } = bot;
  if (!manages || turns === null || quiet === "never-online" || quiet === "too-old") {
    return null;
  }
  const ground = onStage && "rounded-md bg-stage-panel text-game-fg [--ring:var(--game-fg)]";
  if (place === "asked" && !open) {
    return onStage ? (
      <button
        type="button"
        data-name="show-place"
        onClick={() => setOpen(true)}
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
        onClick={() => setOpen(true)}
      >
        <MapPinIcon aria-hidden />
        Show where it stands
      </Button>
    );
  }
  const { at, world } = turns;
  return (
    // One line of text with its buttons at its end: where it's longer than its place, it goes on below.
    <p
      data-name="place"
      className={cx("text-note leading-7", onStage ? "px-2" : "text-muted-foreground", ground)}
    >
      <MapPinIcon aria-hidden className="mr-1.5 inline size-3.5 align-[-0.15em]" />
      <span className="font-mono text-xs">
        x&nbsp;{axis(at.x)} y&nbsp;{axis(at.y)} z&nbsp;{axis(at.z)}
      </span>{" "}
      · {world} · {DIRECTION}{" "}
      <span className="whitespace-nowrap">
        <Copy spot={at} onStage={onStage} />
        {place === "asked" ? (
          <button
            type="button"
            data-name="hide-place"
            aria-label="Hide where it stands"
            onClick={() => setOpen(false)}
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
