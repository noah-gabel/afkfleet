// The prototype's own drawings: flat placeholder items, the servers' marks and a bot's tile. They're
// drawn here from circles and strokes; nothing is taken from Minecraft or looks like its textures.
import { createContext, type ReactNode, useContext } from "react";
import type { ServerId, TileColour } from "./world/types";

export type ItemIconName =
  | "berry"
  | "pickaxe"
  | "axe"
  | "bread"
  | "stone"
  | "coal"
  | "bar"
  | "star"
  | "paper"
  | "seeds"
  | "helmet"
  | "chest"
  | "legs"
  | "boots"
  | "shield";

/** Each drawing on a 24 × 24 field. */
const DRAWINGS: Record<ItemIconName, ReactNode> = {
  berry: (
    <>
      <path
        d="M12 9C12 6 13.5 4 17 3.5"
        className="stroke-item-green"
        strokeWidth="2"
        fill="none"
      />
      <circle cx="8" cy="12" r="4" className="fill-item-red" />
      <circle cx="15.5" cy="12" r="4" className="fill-item-red" />
      <circle cx="11.8" cy="17.5" r="4" className="fill-item-red" />
    </>
  ),
  pickaxe: (
    <>
      <path d="M12 7L6 20" className="stroke-item-brown" strokeWidth="2.6" />
      <path
        d="M4.5 9C9 3.5 16 3.5 20 10.5"
        className="stroke-item-metal"
        strokeWidth="3"
        fill="none"
      />
    </>
  ),
  axe: (
    <>
      <path d="M14 4L7 20" className="stroke-item-brown" strokeWidth="2.6" />
      <path d="M13 4C17 3 20 5.5 20 10C17 9.5 13.5 10 11 11Z" className="fill-item-metal" />
    </>
  ),
  bread: (
    <>
      <ellipse cx="12" cy="13" rx="9" ry="5.5" className="fill-item-gold" />
      <path
        d="M8 10.5L9.5 14M12 10L13.5 13.5M16 10.5L17 13.5"
        className="stroke-item-brown"
        strokeWidth="1.6"
      />
    </>
  ),
  stone: (
    <>
      <path
        d="M4 16C3 11 7 6 13 6C18.5 6 21.5 10 20.5 15C19.5 19 6 20 4 16Z"
        className="fill-item-stone"
      />
      <path d="M8 12C9 10 11 9 13 9" className="stroke-item-metal" strokeWidth="1.6" fill="none" />
    </>
  ),
  coal: <path d="M6 9L12 5L18.5 8.5L19 15L13 19.5L5.5 16Z" className="fill-item-dark" />,
  bar: <path d="M7.5 8H18.5L20.5 16.5H3.5Z" className="fill-item-metal" />,
  star: (
    <path
      d="M12 3.5L14.6 9.2L20.8 9.9L16.2 14.1L17.5 20.2L12 17.1L6.5 20.2L7.8 14.1L3.2 9.9L9.4 9.2Z"
      className="fill-item-gold"
    />
  ),
  paper: (
    <>
      <rect x="5.5" y="4" width="13" height="16" rx="1.5" className="fill-item-metal" />
      <path
        d="M8.5 9H15.5M8.5 12.5H15.5M8.5 16H13"
        className="stroke-item-dark"
        strokeWidth="1.4"
      />
    </>
  ),
  seeds: (
    <>
      <ellipse cx="8" cy="9" rx="2" ry="3" className="fill-item-green" />
      <ellipse cx="15.5" cy="8" rx="2" ry="3" className="fill-item-green" />
      <ellipse cx="12" cy="15.5" rx="2" ry="3" className="fill-item-green" />
    </>
  ),
  helmet: (
    <path
      d="M4.5 17V12C4.5 7.5 8 5 12 5C16 5 19.5 7.5 19.5 12V17H15V13H9V17Z"
      className="fill-item-metal"
    />
  ),
  chest: (
    <path
      d="M8 4.5C9 7 15 7 16 4.5L21 7.5L18.5 11.5V19.5H5.5V11.5L3 7.5Z"
      className="fill-item-metal"
    />
  ),
  legs: <path d="M6 4.5H18L18.5 20H13.5L12 11L10.5 20H5.5Z" className="fill-item-metal" />,
  boots: (
    <path
      d="M4 6H10V18.5H3.5C3 16.5 4 15 4 13ZM14 6H20V13C20 15 21 16.5 20.5 18.5H14Z"
      className="fill-item-metal"
    />
  ),
  shield: (
    <>
      <path
        d="M12 3.5L19.5 6V12C19.5 16.5 16 19.5 12 21C8 19.5 4.5 16.5 4.5 12V6Z"
        className="fill-item-brown"
      />
      <circle cx="12" cy="12" r="2.6" className="fill-item-metal" />
    </>
  ),
};

/** An item's placeholder picture. Its name always stands beside it or on its control. */
export function ItemIcon({ name, className }: { name: ItemIconName; className?: string }) {
  return (
    <svg viewBox="0 0 24 24" aria-hidden="true" strokeLinecap="round" className={className}>
      {DRAWINGS[name]}
    </svg>
  );
}

const SERVER_MARKS: Record<ServerId, ReactNode> = {
  hugo: <path d="M7 6V18M17 6V18M7 12H17" strokeWidth="3" />,
  example: (
    <path d="M4.5 17L10 8L13.5 13.5L15.5 11L19.5 17Z" strokeWidth="2.4" strokeLinejoin="round" />
  ),
  creative: <path d="M6 6H11V11H6ZM14 13H19V18H14ZM14 6.5H18.5M6.5 15.5H10.5" strokeWidth="2.2" />,
};

/** A server's placeholder icon: a mark of our own, where the real app shows the server's. */
export function ServerMark({ id, size = "size-9" }: { id: ServerId; size?: string }) {
  return (
    <span
      className={`inline-flex shrink-0 items-center justify-center rounded-lg border bg-secondary text-secondary-foreground ${size}`}
    >
      <svg
        viewBox="0 0 24 24"
        aria-hidden="true"
        strokeLinecap="round"
        fill="none"
        className="size-2/3 stroke-current"
      >
        {SERVER_MARKS[id]}
      </svg>
    </span>
  );
}

const TILES: Record<TileColour, string> = {
  1: "bg-tile-1",
  2: "bg-tile-2",
  3: "bg-tile-3",
  4: "bg-tile-4",
  5: "bg-tile-5",
  6: "bg-tile-6",
};

/** Two signs that tell `name` from the others: its first letter, then its number or second capital. */
export function initials(name: string): string {
  const first = name.charAt(0).toUpperCase();
  const digit = /\d+$/.exec(name)?.[0].slice(-1);
  const capital = /[A-Z]/.exec(name.slice(1))?.[0];
  return `${first}${digit ?? capital ?? name.charAt(1)}`;
}

const TILE_SIZES = {
  sm: "size-7 rounded-md text-[0.6875rem]",
  md: "size-9 rounded-lg text-xs",
  lg: "size-12 rounded-lg text-base",
} as const;

/**
 * Whether a bot's picture is a head (option E) and not a tile with initials. The app would show the
 * head of the account's own skin; here it's a face drawn from the name, eight squares by eight, so
 * nothing of Mojang's is used.
 */
export const HeadsContext = createContext(false);

const SKINS = ["fill-head-skin-1", "fill-head-skin-2", "fill-head-skin-3", "fill-head-skin-4"];
const HAIRS = [
  "fill-head-hair-1",
  "fill-head-hair-2",
  "fill-head-hair-3",
  "fill-head-hair-4",
  "fill-head-hair-5",
];
/** Where the hair is, as [column, row, width, height], by style. Rows 0 and 1 always have it. */
const HAIR_STYLES: readonly (readonly [number, number, number, number])[][] = [
  [
    [0, 2, 1, 1],
    [7, 2, 1, 1],
  ],
  [[0, 2, 3, 1]],
  [
    [0, 2, 1, 3],
    [7, 2, 1, 3],
  ],
  [
    [5, 2, 3, 1],
    [7, 3, 1, 1],
  ],
];

function hashOf(name: string): number {
  let hash = 7;
  for (const sign of name) {
    hash = (hash * 31 + (sign.codePointAt(0) ?? 0)) % 100_003;
  }
  return hash;
}

function BotHead({ name, size }: { name: string; size: keyof typeof TILE_SIZES }) {
  const hash = hashOf(name);
  const skin = SKINS[hash % SKINS.length];
  const hair = HAIRS[Math.floor(hash / 7) % HAIRS.length];
  const style = HAIR_STYLES[Math.floor(hash / 41) % HAIR_STYLES.length] ?? [];
  return (
    <svg
      aria-hidden="true"
      viewBox="0 0 8 8"
      shapeRendering="crispEdges"
      className={`shrink-0 overflow-hidden ${TILE_SIZES[size]}`}
    >
      <rect width="8" height="8" className={skin} />
      <rect width="8" height="2" className={hair} />
      {style.map(([x, y, width, height]) => (
        <rect key={`${x} ${y}`} x={x} y={y} width={width} height={height} className={hair} />
      ))}
      <rect x="2" y="4" width="1" height="1" className="fill-head-eye" />
      <rect x="5" y="4" width="1" height="1" className="fill-head-eye" />
      <rect x="3" y="6" width="2" height="1" className="fill-head-mouth" />
    </svg>
  );
}

/**
 * A bot's picture: a coloured tile with its initials, or its head where the option shows heads.
 * Decorative, as its name always goes with it.
 */
export function BotTile({
  name,
  colour,
  size = "md",
}: {
  name: string;
  colour: TileColour;
  size?: keyof typeof TILE_SIZES;
}) {
  const heads = useContext(HeadsContext);
  if (heads) {
    return <BotHead name={name} size={size} />;
  }
  return (
    <span
      aria-hidden="true"
      className={`inline-flex shrink-0 items-center justify-center font-mono font-semibold text-tile-foreground select-none ${TILE_SIZES[size]} ${TILES[colour]}`}
    >
      {initials(name)}
    </span>
  );
}
