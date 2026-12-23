// Health and hunger: two rows of ten small shapes with the numbers beside them. The shapes are ours,
// squares for health and circles for hunger, so the rows differ without their colours.
import { cx } from "../ui";
import type { Bot } from "../world/types";

const PLACES = Array.from({ length: 10 }, (_, index) => index);

const KINDS = {
  health: { name: "Health", fill: "fill-vital-health" },
  hunger: { name: "Hunger", fill: "fill-vital-hunger" },
} as const;

/** One of the ten: empty, half or full. */
function Pip({ kind, fill }: { kind: keyof typeof KINDS; fill: 0 | 1 | 2 }) {
  const colour = KINDS[kind].fill;
  return (
    <svg viewBox="0 0 10 10" aria-hidden="true" className="size-2.5">
      {kind === "health" ? (
        <>
          <rect x="0.5" y="0.5" width="9" height="9" rx="2" className="fill-muted stroke-input" />
          {fill === 0 ? null : (
            <path
              d={
                fill === 2
                  ? "M2.5 0.5H7.5A2 2 0 0 1 9.5 2.5V7.5A2 2 0 0 1 7.5 9.5H2.5A2 2 0 0 1 0.5 7.5V2.5A2 2 0 0 1 2.5 0.5Z"
                  : "M5 0.5H2.5A2 2 0 0 0 0.5 2.5V7.5A2 2 0 0 0 2.5 9.5H5Z"
              }
              className={colour}
            />
          )}
        </>
      ) : (
        <>
          <circle cx="5" cy="5" r="4.5" className="fill-muted stroke-input" />
          {fill === 0 ? null : fill === 2 ? (
            <circle cx="5" cy="5" r="4.5" className={colour} />
          ) : (
            <path d="M5 0.5A4.5 4.5 0 0 0 5 9.5Z" className={colour} />
          )}
        </>
      )}
    </svg>
  );
}

function Row({
  kind,
  value,
  short,
  faded,
}: {
  kind: keyof typeof KINDS;
  value: number;
  short: boolean;
  faded: boolean;
}) {
  return (
    <div data-name={kind} className="flex items-center gap-2">
      <span className="w-14 shrink-0 text-[0.8rem] text-muted-foreground">{KINDS[kind].name}</span>
      <span aria-hidden="true" className={cx("flex gap-0.5", faded && "opacity-50")}>
        {PLACES.map((place) => {
          const left = value - place * 2;
          return <Pip key={place} kind={kind} fill={left >= 2 ? 2 : left === 1 ? 1 : 0} />;
        })}
      </span>
      <span className="font-mono text-xs whitespace-nowrap">
        {value}
        <span className={short ? "sr-only" : "text-muted-foreground"}> of 20</span>
      </span>
    </div>
  );
}

/**
 * `bot`'s health and hunger; `short` leaves out what they're counted of. A bot that isn't online
 * shows them faded: they're the last known.
 */
export function Vitals({ bot, short = false }: { bot: Bot; short?: boolean }) {
  const faded = bot.state !== "online";
  return (
    <div data-name="vitals" className="flex flex-col gap-1">
      <Row kind="health" value={bot.health} short={short} faded={faded} />
      <Row kind="hunger" value={bot.hunger} short={short} faded={faded} />
    </div>
  );
}
