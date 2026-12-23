// "Use current position": where the bot stands now, and the button that makes it the bot's spot.
import { CheckIcon, MapPinIcon } from "lucide-react";
import { Button } from "../../shared/ui";
import type { Spot } from "../../shared/world/turnTypes";
import type { Bot } from "../../shared/world/types";

/** `spot` as the game writes a position. */
export function spotWords(spot: Spot): string {
  return `x ${spot.x}, y ${spot.y}, z ${spot.z}`;
}

const same = (one: Spot, other: Spot) =>
  one.x === other.x && one.y === other.y && one.z === other.z;

/** Where `bot` stands, its spot, and how the one becomes the other. */
export function SpotPicker({
  bot,
  spot,
  onChange,
}: {
  bot: Bot;
  spot: Spot | null;
  onChange: (spot: Spot) => void;
}) {
  const at = bot.turns?.at;
  if (at === undefined) {
    return null;
  }
  const taken = spot !== null && same(spot, at);
  return (
    <div data-name="spot" className="flex flex-col gap-2 rounded-lg border bg-card p-3">
      <div className="flex items-start gap-2.5">
        <MapPinIcon
          aria-hidden
          className={`mt-0.5 size-4 shrink-0 ${spot === null ? "text-muted-foreground" : "text-primary"}`}
        />
        <dl className="flex min-w-0 flex-1 flex-col gap-1">
          <div>
            <dt className="text-[0.8rem] text-muted-foreground">
              {bot.state === "online" ? "It stands at" : "It last stood at"}
            </dt>
            <dd className="font-mono">{spotWords(at)}</dd>
          </div>
          <div>
            <dt className="text-[0.8rem] text-muted-foreground">Its spot</dt>
            <dd className={spot === null ? "text-muted-foreground" : "font-mono"}>
              {spot === null ? "Not set: it stays wherever it is" : spotWords(spot)}
            </dd>
          </div>
        </dl>
      </div>
      <Button
        variant={spot === null ? "default" : "outline"}
        aria-disabled={taken}
        onClick={() => {
          if (!taken) {
            onChange(at);
          }
        }}
      >
        {taken ? <CheckIcon aria-hidden /> : null}
        {taken ? "This is its spot" : "Use current position"}
      </Button>
      <p className="text-[0.8rem] text-muted-foreground">
        So it can find its way back if it's pushed.
      </p>
    </div>
  );
}
