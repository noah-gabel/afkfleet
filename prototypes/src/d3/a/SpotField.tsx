// Where a job belongs (D3-10). It's filled in with where the bot stands, so there's nothing to do; one
// press takes the place it's at now. The coordinates are shown to who manages the bot, the rest see only
// whether there's a spot and whether the bot is on it. It says plainly that no bot walks back. A bot that was
// never online stands nowhere yet (D6): its first place becomes its spot.
import { CheckIcon, ChevronDownIcon, MapPinIcon } from "lucide-react";
import { useState } from "react";
import { useManages } from "../../frame/rights";
import { plural } from "../../shared/format";
import { useComing } from "../../shared/motion/useComing";
import { Button, cx } from "../../shared/ui";
import { hereOf, postHere } from "../../shared/world/post";
import { wasNeverOnline } from "../../shared/world/setup";
import type { Post, Spot } from "../../shared/world/turnTypes";
import type { Bot } from "../../shared/world/types";
import { isNotYet, NOT_PLAYED } from "../../shared/world/viewing";
import { useWorld } from "../../shared/world/world";
import { NumberField } from "../shared/fields";

/** One of a place's three numbers: `131,5`. */
export const axis = (value: number) => String(Math.round(value * 10) / 10).replace(".", ",");

/** `farmworld, x 131,5 y 64 z -297,5`, where a line ends between two of them at most. */
export const placeWords = ({ world, spot }: { world: string; spot: Spot }) =>
  `${world}, x\u00a0${axis(spot.x)} y\u00a0${axis(spot.y)} z\u00a0${axis(spot.z)}`;

export const NO_WAY_BACK = "The bot doesn't walk back by itself. Bring it back, or take it over.";

export function SpotField({
  bot,
  label,
  block,
  post,
  onChange,
}: {
  bot: Bot;
  label: string;
  block: boolean;
  /** Null before somebody set the job up. */
  post: Post | null;
  onChange: (post: Post) => void;
}) {
  const { world } = useWorld();
  const manages = useManages()(bot);
  const isNowhere = wasNeverOnline(world, bot.name);
  const [open, setOpen] = useState(false);
  const more = useComing<HTMLDivElement>();
  const { turns } = bot;
  if (turns === null) {
    return null;
  }
  const here = hereOf(turns, block);
  const now = post ?? postHere(turns, block);
  const taken = placeWords(here) === placeWords(now);
  return (
    <div data-name="spot" className="flex flex-col gap-3 surface-card pad-card">
      <div className="flex flex-wrap items-center gap-x-3 gap-y-2">
        <MapPinIcon aria-hidden className="size-4 shrink-0 text-primary" />
        <div className="flex min-w-0 flex-1 basis-44 flex-col">
          <span className="text-note font-semibold">{label}</span>
          {isNowhere ? (
            <span data-name="first-spot" className="text-note text-muted-foreground">
              {block
                ? "The block it looks at when it's online for the first time. You can change it then."
                : "Where it stands when it's online for the first time. You can change it then."}
            </span>
          ) : manages ? (
            <span className="font-mono text-xs">{placeWords(now)}</span>
          ) : (
            <span className="text-note text-muted-foreground">
              {taken ? "On its spot" : "Its spot is somewhere else"}
            </span>
          )}
        </div>
        {isNowhere ? null : (
          <Button
            variant="outline"
            size="sm"
            aria-disabled={taken}
            onClick={() => {
              if (!taken) {
                onChange({ ...now, ...here, block });
              }
            }}
          >
            {taken ? <CheckIcon aria-hidden /> : null}
            {taken
              ? block
                ? "The block it's looking at"
                : "Where it stands"
              : block
                ? "Use the block it's looking at"
                : "Use current position"}
          </Button>
        )}
      </div>
      <button
        type="button"
        data-name="spot-room"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        className="flex items-center gap-1.5 self-start rounded-sm text-left text-note text-primary underline-offset-4 hover:underline"
      >
        {plural(now.room, "block")} of room, and back on it, it waits {now.waitS} s
        <ChevronDownIcon
          aria-hidden
          className={cx("size-3.5 shrink-0 motion-turn", open && "rotate-180")}
        />
      </button>
      {open ? (
        <div ref={more} className="flex flex-wrap gap-x-6 gap-y-3">
          <NumberField
            label="Room around it"
            unit={now.room === 1 ? "block" : "blocks"}
            value={now.room}
            min={0}
            max={32}
            onChange={(room) => onChange({ ...now, room })}
          />
          <NumberField
            label="Back on it, it waits"
            unit="seconds"
            value={now.waitS}
            min={0}
            max={600}
            step={5}
            onChange={(waitS) => onChange({ ...now, waitS })}
          />
        </div>
      ) : null}
      <p className="text-note text-muted-foreground">
        Anywhere else the job pauses, so it never clicks or sells where it doesn't belong.{" "}
        {isNotYet(bot, world.view)
          ? `The bot doesn't walk back by itself. ${NOT_PLAYED}.`
          : NO_WAY_BACK}
      </p>
    </div>
  );
}
