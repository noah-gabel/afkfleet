// What the map's signs mean, for the box behind the "?" of a bot's room (D7). The dots have the
// outlines the map draws them with.
import { OUTLINES, type Sign } from "./shapes";
import { mapShows, SIGNS } from "./texts";

const COLOURS: Readonly<Record<Sign, string>> = {
  player: "fill-chart-2",
  hurts: "fill-chart-5",
  creature: "fill-chart-3",
  stand: "fill-chart-4",
};

function Dot({ sign }: { readonly sign: Sign }) {
  const form = OUTLINES[sign];
  return (
    <svg aria-hidden viewBox="-2 -2 4 4" className={`size-4 ${COLOURS[sign]}`}>
      {typeof form === "number" ? (
        <circle r={form} />
      ) : (
        <polygon points={form.map((corner) => corner.join(",")).join(" ")} />
      )}
    </svg>
  );
}

const SIGN_ROWS = [
  ["player", <Dot key="dot" sign="player" />],
  ["hurts", <Dot key="dot" sign="hurts" />],
  ["creature", <Dot key="dot" sign="creature" />],
  ["stand", <Dot key="dot" sign="stand" />],
  ["spot", <span key="dot" aria-hidden className="size-3.5 border-2 border-primary" />],
  ["unseen", <span key="dot" aria-hidden className="size-3.5 border bg-(--view-unseen)" />],
  ["unknown", <span key="dot" aria-hidden className="size-3.5 border bg-(--view-unknown)" />],
] as const;

export interface MapSignsProps {
  /** What the bot is called. */
  readonly bot: string;
}

export function MapSigns({ bot }: MapSignsProps) {
  return (
    <div className="flex flex-col gap-2 text-sm">
      <ul className="flex flex-col gap-1">
        <li className="flex items-center gap-2">
          <svg aria-hidden viewBox="-10 -10 20 20" className="size-4 fill-primary">
            <polygon points="0,-9 6,7 0,3 -6,7" />
          </svg>
          {SIGNS.bot}
        </li>
        {SIGN_ROWS.map(([sign, mark]) => (
          <li key={sign} className="flex items-center gap-2">
            <span className="grid size-4 place-items-center">{mark}</span>
            {SIGNS[sign]}
          </li>
        ))}
      </ul>
      <p className="text-muted-foreground">{mapShows(bot)}</p>
    </div>
  );
}
