// The colours of the view: the app's own tokens, read where the view stands, so that it's light or
// dark as the app is. The graphics card and a canvas take numbers and texts, not CSS variables.
import type { Rgb } from "./pack/pack";

/** What each of the view's colours is called among the theme's tokens (`src/styles.css`). */
export const TOKENS = {
  /** Above the horizon. */
  sky: "--view-sky",
  /** What isn't known: a chunk that isn't there yet, and everything past the picture. */
  unknown: "--view-unknown",
  unknownLine: "--view-unknown-line",
  /** A place that nobody can see into, be it rock or a cave. */
  unseen: "--view-unseen",
  unseenDot: "--view-unseen-dot",
  /** Nothing down to the lowest block that's shown. */
  empty: "--background",
  bot: "--primary",
  /** The frame around the job's spot. */
  spot: "--primary",
  player: "--chart-2",
  hurts: "--chart-5",
  creature: "--chart-3",
  stand: "--chart-4",
  thing: "--chart-4",
  label: "--popover",
  labelText: "--popover-foreground",
} as const;

export type Tone = keyof typeof TOKENS;

/** Every colour as `#rrggbb`. */
export type Palette = Readonly<Record<Tone, string>>;

const HEX = /^#([0-9a-f]{3}|[0-9a-f]{6})$/i;

/** A colour as `#rrggbb`, however the stylesheet's minifier wrote it. */
function written(value: string, canvas: CanvasRenderingContext2D | null): string {
  const hex = HEX.exec(value)?.[1];
  if (hex !== undefined) {
    return `#${(hex.length === 3 ? hex.replace(/./g, "$&$&") : hex).toLowerCase()}`;
  }
  if (canvas !== null) {
    // A canvas answers any opaque colour it's given in this form.
    canvas.fillStyle = value;
    return typeof canvas.fillStyle === "string" ? canvas.fillStyle : value;
  }
  return value;
}

/** The palette where `element` stands. */
export function readPalette(element: Element, canvas: CanvasRenderingContext2D | null): Palette {
  const style = getComputedStyle(element);
  const read = Object.entries(TOKENS).map(([tone, token]) => [
    tone,
    written(style.getPropertyValue(token).trim(), canvas),
  ]);
  return Object.fromEntries(read) as Palette;
}

/** A colour's red, green and blue, 0 to 255. */
export function rgb(colour: string): Rgb {
  const number = Number.parseInt(colour.slice(1), 16) || 0;
  return [(number >> 16) & 255, (number >> 8) & 255, number & 255];
}
