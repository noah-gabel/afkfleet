// Flat placeholder pictures for items, drawn here from circles, boxes and strokes: about fifty, so an
// item window has something to search. Nothing is taken from Minecraft or looks like its textures.
import type { ReactNode } from "react";

/** A block: a box with a few marks in another colour. */
const block = (fill: string, marks: string, path = "M8 9H11M14 13H17M8 16.5H10"): ReactNode => (
  <>
    <rect x="4" y="4" width="16" height="16" rx="3" className={fill} />
    <path d={path} className={marks} strokeWidth="1.8" fill="none" />
  </>
);

/** An ore: a stone box with grains. */
const ore = (grains: string): ReactNode => (
  <>
    <rect x="4" y="4" width="16" height="16" rx="3" className="fill-item-stone" />
    <circle cx="9" cy="9.5" r="2" className={grains} />
    <circle cx="15.2" cy="12" r="2.2" className={grains} />
    <circle cx="9.5" cy="15.8" r="1.7" className={grains} />
  </>
);

const bar = (fill: string): ReactNode => <path d="M7.5 8H18.5L20.5 16.5H3.5Z" className={fill} />;
const gem = (fill: string): ReactNode => (
  <path d="M8 5H16L20.5 10.5L12 20L3.5 10.5Z" className={fill} />
);
const pile = (fill: string): ReactNode => (
  <path d="M3.5 18.5C5 12.5 9 8 12 8C15 8 19 12.5 20.5 18.5Z" className={fill} />
);
const ball = (fill: string, shine: string): ReactNode => (
  <>
    <circle cx="12" cy="12.5" r="7.5" className={fill} />
    <path d="M8.5 10.5C9.2 9 10.5 8 12 8" className={shine} strokeWidth="1.8" fill="none" />
  </>
);
const stalks = (stroke: string): ReactNode => (
  <path d="M7 20V7M12 20V4M17 20V8" className={stroke} strokeWidth="2.8" fill="none" />
);
const root = (fill: string): ReactNode => (
  <>
    <path d="M12 8L10 3.5M12 8L14.5 4" className="stroke-item-green" strokeWidth="2" fill="none" />
    <path d="M7 9.5C8 7 16 7 17 9.5C17 14 14 18.5 12 21C10 18.5 7 14 7 9.5Z" className={fill} />
  </>
);

/** Each drawing on a 24 × 24 field. */
const PICTURES = {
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
  potion: (
    <>
      <path
        d="M10 4H14V9L18.5 15.5C20 18 18.5 20.5 16 20.5H8C5.5 20.5 4 18 5.5 15.5L10 9Z"
        className="fill-item-metal"
      />
      <path
        d="M8.2 14H15.8L17 16C17.8 17.6 17 19 15.6 19H8.4C7 19 6.2 17.6 7 16Z"
        className="fill-item-red"
      />
    </>
  ),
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
  glowberry: (
    <>
      <path
        d="M12 3V8M12 8L8 11M12 8L16 11"
        className="stroke-item-green"
        strokeWidth="2"
        fill="none"
      />
      <circle cx="8" cy="14" r="3.6" className="fill-item-orange" />
      <circle cx="16" cy="14" r="3.6" className="fill-item-orange" />
    </>
  ),
  apple: (
    <>
      <path
        d="M12 8C12 6 13 4.5 14.5 4"
        className="stroke-item-brown"
        strokeWidth="2"
        fill="none"
      />
      <path
        d="M12 8.5C9 6.5 4.5 8.5 4.5 13C4.5 17.5 8 20.5 12 19.5C16 20.5 19.5 17.5 19.5 13C19.5 8.5 15 6.5 12 8.5Z"
        className="fill-item-red"
      />
    </>
  ),
  melon: (
    <>
      <path d="M3.5 9H20.5C20.5 15 17 19 12 19C7 19 3.5 15 3.5 9Z" className="fill-item-green" />
      <path d="M6 9H18C18 13.5 15.5 16.5 12 16.5C8.5 16.5 6 13.5 6 9Z" className="fill-item-red" />
    </>
  ),
  carrot: root("fill-item-orange"),
  potato: <ellipse cx="12" cy="13" rx="8" ry="6" className="fill-item-brown" />,
  wheat: (
    <path
      d="M12 21V8M12 9L8 5M12 9L16 5M12 13L8 9.5M12 13L16 9.5M12 17L8 13.5M12 17L16 13.5"
      className="stroke-item-gold"
      strokeWidth="2.2"
      fill="none"
    />
  ),
  cane: stalks("stroke-item-lime"),
  bamboo: stalks("stroke-item-green"),
  kelp: (
    <path
      d="M12 21C8 17 16 15 12 11C8 7 14 6 12 3"
      className="stroke-item-green"
      strokeWidth="3"
      fill="none"
    />
  ),
  pumpkin: block("fill-item-orange", "stroke-item-brown", "M9 5V19M15 5V19"),
  cactus: block("fill-item-green", "stroke-item-lime", "M8 6V18M12 6V18M16 6V18"),
  cocoa: (
    <>
      <ellipse cx="8.5" cy="13" rx="3.4" ry="5" className="fill-item-brown" />
      <ellipse cx="16" cy="12" rx="3.4" ry="5" className="fill-item-brown" />
    </>
  ),
  honey: (
    <>
      <rect x="9.5" y="3.5" width="5" height="3.5" rx="1" className="fill-item-brown" />
      <path d="M8.5 8H15.5L18 12V20H6V12Z" className="fill-item-gold" />
    </>
  ),
  egg: <ellipse cx="12" cy="13" rx="6" ry="7.5" className="fill-item-skin" />,
  feather: (
    <>
      <path d="M18.5 4C11 5 7 10 7.5 16.5C14 16 18 11.5 18.5 4Z" className="fill-item-metal" />
      <path d="M5 20L14 9" className="stroke-item-stone" strokeWidth="1.8" />
    </>
  ),
  leather: (
    <path d="M5 6L9 7.5H15L19 6L18 12L20 18L14.5 17H9.5L4 18L6 12Z" className="fill-item-brown" />
  ),
  string: (
    <path
      d="M5 7C12 3 19 8 12 11C5 14 10 20 19 16"
      className="stroke-item-metal"
      strokeWidth="2.2"
      fill="none"
    />
  ),
  bone: (
    <path
      d="M7 17L17 7M5 16L8 19M16 5L19 8"
      className="stroke-item-skin"
      strokeWidth="4"
      fill="none"
    />
  ),
  powder: pile("fill-item-stone"),
  pearl: ball("fill-item-blue", "stroke-item-metal"),
  slime: ball("fill-item-lime", "stroke-item-green"),
  flesh: (
    <path
      d="M6 8C9 4 17 5 18.5 9C20 13 16 14 16.5 17C15 21 7 20 6 16C5 13 4 11 6 8Z"
      className="fill-item-pink"
    />
  ),
  arrow: (
    <>
      <path d="M6 18L17 7" className="stroke-item-brown" strokeWidth="2.2" />
      <path d="M20.5 3.5L19 10L14 5Z" className="fill-item-stone" />
      <path d="M4 16.5L7.5 20" className="stroke-item-metal" strokeWidth="2.6" />
    </>
  ),
  cobble: block("fill-item-stone", "stroke-item-dark", "M5 10H12V5M12 10V15H19M9 15V19M5 15H12"),
  dirt: block("fill-item-brown", "stroke-item-dark"),
  sand: block("fill-item-skin", "stroke-item-gold"),
  gravel: block("fill-item-metal", "stroke-item-dark"),
  log: (
    <>
      <rect x="4" y="4" width="16" height="16" rx="3" className="fill-item-brown" />
      <circle cx="12" cy="12" r="5" className="fill-item-skin" />
      <circle cx="12" cy="12" r="2" className="fill-item-brown" />
    </>
  ),
  planks: block(
    "fill-item-skin",
    "stroke-item-brown",
    "M4 9.5H20M4 14.5H20M10 4V9.5M15 9.5V14.5M9 14.5V20",
  ),
  glass: (
    <>
      <rect
        x="4.5"
        y="4.5"
        width="15"
        height="15"
        rx="2"
        className="fill-none stroke-item-blue"
        strokeWidth="2"
      />
      <path d="M8 13L13 8M11 16L16 11" className="stroke-item-blue" strokeWidth="1.6" />
    </>
  ),
  obsidian: block("fill-item-dark", "stroke-item-purple"),
  coalore: ore("fill-item-dark"),
  ironore: ore("fill-item-skin"),
  goldore: ore("fill-item-gold"),
  diamondore: ore("fill-item-blue"),
  goldbar: bar("fill-item-gold"),
  copperbar: bar("fill-item-orange"),
  diamond: gem("fill-item-blue"),
  emerald: gem("fill-item-lime"),
  redstone: pile("fill-item-red"),
  lapis: pile("fill-item-blue"),
  quartz: gem("fill-item-skin"),
  amethyst: gem("fill-item-purple"),
  book: (
    <>
      <rect x="5" y="4" width="14" height="16" rx="1.5" className="fill-item-purple" />
      <path d="M8 4V20" className="stroke-item-metal" strokeWidth="1.8" />
    </>
  ),
  torch: (
    <>
      <path d="M12 21V11" className="stroke-item-brown" strokeWidth="3" />
      <circle cx="12" cy="7" r="3.5" className="fill-item-gold" />
    </>
  ),
  spawner: (
    <>
      <rect
        x="4.5"
        y="4.5"
        width="15"
        height="15"
        rx="2"
        className="fill-none stroke-item-dark"
        strokeWidth="2.4"
      />
      <path
        d="M9.5 5V19M14.5 5V19M5 9.5H19M5 14.5H19"
        className="stroke-item-dark"
        strokeWidth="1.8"
      />
      <circle cx="12" cy="12" r="2.4" className="fill-item-orange" />
    </>
  ),
} satisfies Record<string, ReactNode>;

export type ItemIconName = keyof typeof PICTURES;

export const DRAWINGS: Readonly<Record<ItemIconName, ReactNode>> = PICTURES;
