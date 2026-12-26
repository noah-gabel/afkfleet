// The prototype's own drawings: the servers' marks and a bot's tile, and an item's picture: our own
// placeholder (itemDrawings.tsx), or Mojang's texture in the user's own file (pictures/Pixels.tsx).
import { createContext, type ReactNode, useContext } from "react";
import { DRAWINGS, type ItemIconName } from "./itemDrawings";
import { Pixels, textureOf, useTextures } from "./pictures/Pixels";
import type { ServerId, TileColour } from "./world/types";

/** What an item is told by: its name, and the drawing that stands for it. */
export interface ItemLook {
  name: string;
  icon: ItemIconName;
}

/**
 * An item's picture. Its name always stands beside it or on its control. `className` is the drawing's
 * size: a texture has one of its own, in whole pixels.
 */
export function ItemIcon({
  item,
  big = false,
  className,
}: {
  item: ItemLook;
  /** Only a texture asks for it: it has two sizes, and a drawing any. */
  big?: boolean;
  className?: string;
}) {
  const isShown = useTextures();
  const texture = isShown ? textureOf(item.name) : null;
  if (texture !== null) {
    return <Pixels name={texture} side={16} big={big} />;
  }
  return (
    <svg viewBox="0 0 24 24" aria-hidden="true" strokeLinecap="round" className={className}>
      {DRAWINGS[item.icon]}
    </svg>
  );
}

const SERVER_MARKS: Record<ServerId, ReactNode> = {
  hugo: <path d="M7 6V18M17 6V18M7 12H17" strokeWidth="3" />,
  example: (
    <path d="M4.5 17L10 8L13.5 13.5L15.5 11L19.5 17Z" strokeWidth="2.4" strokeLinejoin="round" />
  ),
  creative: <path d="M6 6H11V11H6ZM14 13H19V18H14ZM14 6.5H18.5M6.5 15.5H10.5" strokeWidth="2.2" />,
  other: <path d="M12 5A7 7 0 1 0 12 19A7 7 0 1 0 12 5M5 12H19M12 5V19" strokeWidth="1.8" />,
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
  sm: "size-7 rounded-md text-mark",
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

/** The head drawn from `name`. `className` is its size and its corners. */
export function BotHead({ name, className }: { name: string; className: string }) {
  const hash = hashOf(name);
  const skin = SKINS[hash % SKINS.length];
  const hair = HAIRS[Math.floor(hash / 7) % HAIRS.length];
  const style = HAIR_STYLES[Math.floor(hash / 41) % HAIR_STYLES.length] ?? [];
  return (
    <svg
      aria-hidden="true"
      viewBox="0 0 8 8"
      shapeRendering="crispEdges"
      data-name="bot-head"
      className={`shrink-0 overflow-hidden ${className}`}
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
    return <BotHead name={name} className={TILE_SIZES[size]} />;
  }
  return (
    <span
      aria-hidden="true"
      data-name="bot-head"
      className={`inline-flex shrink-0 items-center justify-center font-mono font-semibold text-tile-foreground select-none ${TILE_SIZES[size]} ${TILES[colour]}`}
    >
      {initials(name)}
    </span>
  );
}
