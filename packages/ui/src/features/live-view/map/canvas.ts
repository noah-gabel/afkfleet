// The map on its canvas: always there, also on a PC that draws no eyes, since a plain canvas is all
// it needs. North is up. What isn't known has lines and what nobody can see has dots, as in the
// bot's eyes, so that neither looks like a block.
import type { SceneEntity } from "../core/protocol";
import type { Moment } from "../glide";
import type { Palette } from "../palette";
import { shapeOf } from "../shapes";
import { calledOf, NORTH_MARK, shortened } from "../texts";
import { type Raster, SPOT_EMPTY, SPOT_HIDDEN, SPOT_MISSING, spotAt } from "./raster";

/** Sizes in CSS pixels. */
const LETTERS = 11;
const MARK = 4;
const ARROW = 9;
const LINES_APART = 8;
/** A block is at least this large before it gets a dot of its own. */
const DOTS_FROM = 3;

/** How an entity is marked on the map. */
export interface Mark {
  readonly entity: SceneEntity;
  /** It's above the height the map is cut at, over what's shown there. */
  readonly above: boolean;
}

/**
 * Who's marked: whoever one sees looking down from the height the map is cut at, and whoever is
 * above it. What's under the ground that's shown isn't there on the map.
 */
export function marksOf(map: Raster, entities: readonly SceneEntity[]): readonly Mark[] {
  return entities.flatMap((entity): Mark[] => {
    const at = spotAt(map, Math.floor(entity.x), Math.floor(entity.z));
    if (at === undefined) {
      return [];
    }
    const above = Math.floor(entity.y) > map.cut;
    const covered =
      at.spot === SPOT_MISSING ||
      at.spot === SPOT_HIDDEN ||
      (at.spot !== SPOT_EMPTY && entity.y + entity.height <= at.height);
    return above || !covered ? [{ entity, above }] : [];
  });
}

/** What a name takes on the map. */
interface Box {
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
}

const overlap = (a: Box, b: Box) =>
  a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height;

export class MapCanvas {
  readonly canvas = document.createElement("canvas");
  private readonly context = this.canvas.getContext("2d");
  /** The ground alone, which only changes with the map, the colours and the size. */
  private readonly ground = document.createElement("canvas");
  private map: Raster | undefined;
  private palette: Palette | undefined;
  private font = "sans-serif";
  private old = true;
  private size = { width: 0, height: 0, ratio: 0 };

  constructor(place: HTMLElement) {
    this.canvas.className = "block size-full";
    this.canvas.setAttribute("aria-hidden", "true");
    place.append(this.canvas);
  }

  paint(palette: Palette, font: string): void {
    this.palette = palette;
    this.font = font;
    this.old = true;
  }

  take(map: Raster | undefined): void {
    this.map = map;
    this.old = true;
  }

  close(): void {
    this.canvas.remove();
    this.canvas.width = 0;
    this.ground.width = 0;
  }

  /** Draws the map, as large as its place is on the page. */
  draw(moment: Moment | undefined, width: number, height: number, ratio: number): void {
    const { context, palette, size } = this;
    if (context === null || palette === undefined || width < 1 || height < 1) {
      return;
    }
    if (size.width !== width || size.height !== height || size.ratio !== ratio) {
      this.size = { width, height, ratio };
      this.canvas.width = Math.round(width * ratio);
      this.canvas.height = Math.round(height * ratio);
      this.old = true;
    }
    if (this.old) {
      this.old = false;
      this.drawGround(palette);
    }
    context.setTransform(1, 0, 0, 1, 0, 0);
    context.drawImage(this.ground, 0, 0);
    context.setTransform(ratio, 0, 0, ratio, 0, 0);
    if (moment !== undefined && this.map !== undefined) {
      this.drawMarks(context, palette, this.map, moment);
    }
    this.drawNorth(context, palette);
  }

  /** How large a block is, and where the map's first one begins, in CSS pixels. */
  private fit(map: Raster): { scale: number; left: number; top: number } {
    const { width, height } = this.size;
    const scale = Math.min(width, height) / map.size;
    return { scale, left: (width - map.size * scale) / 2, top: (height - map.size * scale) / 2 };
  }

  private drawGround(palette: Palette): void {
    const { ground, map, size } = this;
    ground.width = this.canvas.width;
    ground.height = this.canvas.height;
    const context = ground.getContext("2d");
    if (context === null) {
      return;
    }
    context.scale(size.ratio, size.ratio);
    context.fillStyle = palette.unknown;
    context.fillRect(0, 0, size.width, size.height);
    context.strokeStyle = palette.unknownLine;
    context.beginPath();
    for (let x = -size.height; x < size.width; x += LINES_APART) {
      context.moveTo(x, size.height);
      context.lineTo(x + size.height, 0);
    }
    context.stroke();
    if (map === undefined) {
      return;
    }
    const { scale, left, top } = this.fit(map);
    const blocks = blocksOf(map, palette);
    if (blocks !== undefined) {
      context.imageSmoothingEnabled = false;
      context.drawImage(blocks, left, top, map.size * scale, map.size * scale);
      blocks.width = 0;
    }
    if (scale >= DOTS_FROM) {
      context.fillStyle = palette.unseenDot;
      const dot = Math.max(1, scale / 4);
      map.spots.forEach((spot, n) => {
        if (spot === SPOT_HIDDEN) {
          const x = left + ((n % map.size) + 0.5) * scale;
          const y = top + (Math.floor(n / map.size) + 0.5) * scale;
          context.fillRect(x - dot / 2, y - dot / 2, dot, dot);
        }
      });
    }
  }

  private drawMarks(
    context: CanvasRenderingContext2D,
    palette: Palette,
    map: Raster,
    { bot, entities }: Moment,
  ): void {
    const { scale, left, top } = this.fit(map);
    const placed = (x: number, z: number) =>
      [left + (x - map.x) * scale, top + (z - map.z) * scale] as const;
    const [botX, botY] = placed(bot.x, bot.z);
    const taken: Box[] = [
      { x: botX - ARROW, y: botY - ARROW, width: 2 * ARROW, height: 2 * ARROW },
    ];
    const marks = marksOf(map, entities)
      .map(({ entity, above }) => ({ entity, above, at: placed(entity.x, entity.z) }))
      .sort((one, next) => far(one.at, botX, botY) - far(next.at, botX, botY));
    context.lineWidth = 1.5;
    for (const { entity, above, at } of marks) {
      const tone = palette[shapeOf(entity.kind).tone];
      context.beginPath();
      context.arc(at[0], at[1], MARK, 0, 2 * Math.PI);
      context.fillStyle = above ? palette.label : tone;
      context.fill();
      context.strokeStyle = above ? tone : palette.label;
      context.stroke();
    }
    context.font = `600 ${LETTERS}px ${this.font}`;
    context.textBaseline = "middle";
    for (const { entity, at } of marks) {
      if (entity.name !== "" || shapeOf(entity.kind).labelled) {
        const text = shortened(calledOf(entity));
        const width = context.measureText(text).width + 6;
        const box = { x: at[0] + MARK + 3, y: at[1] - 8, width, height: 16 };
        // The nearest to the bot keep their names where there's no room for all.
        if (!taken.some((other) => overlap(other, box))) {
          taken.push(box);
          context.fillStyle = palette.label;
          context.fillRect(box.x, box.y, box.width, box.height);
          context.fillStyle = palette.labelText;
          context.fillText(text, box.x + 3, at[1]);
        }
      }
    }
    drawArrow(context, palette, botX, botY, bot.yaw);
  }

  private drawNorth(context: CanvasRenderingContext2D, palette: Palette): void {
    const x = this.size.width / 2;
    context.font = `600 ${LETTERS}px ${this.font}`;
    context.textBaseline = "middle";
    const width = context.measureText(NORTH_MARK).width + 8;
    context.fillStyle = palette.label;
    context.fillRect(x - width / 2, 4, width, 16);
    context.fillStyle = palette.labelText;
    context.fillText(NORTH_MARK, x - width / 2 + 4, 12);
  }
}

const far = (at: readonly [number, number], x: number, y: number) =>
  Math.hypot(at[0] - x, at[1] - y);

/** The bot: an arrow that points where it looks. */
function drawArrow(
  context: CanvasRenderingContext2D,
  palette: Palette,
  x: number,
  y: number,
  yaw: number,
): void {
  context.save();
  context.translate(x, y);
  // The arrow is drawn to the north, and the game's 0 looks south.
  context.rotate(((yaw + 180) * Math.PI) / 180);
  context.beginPath();
  context.moveTo(0, -ARROW);
  context.lineTo(ARROW * 0.7, ARROW * 0.75);
  context.lineTo(0, ARROW * 0.35);
  context.lineTo(-ARROW * 0.7, ARROW * 0.75);
  context.closePath();
  context.fillStyle = palette.bot;
  context.fill();
  context.lineWidth = 1.5;
  context.strokeStyle = palette.label;
  context.stroke();
  context.restore();
}

/** The map's blocks, a pixel each; where there's none to show, its colour or nothing. */
function blocksOf(map: Raster, palette: Palette): HTMLCanvasElement | undefined {
  const canvas = document.createElement("canvas");
  canvas.width = map.size;
  canvas.height = map.size;
  const context = canvas.getContext("2d");
  if (context === null) {
    return undefined;
  }
  context.putImageData(new ImageData(map.pixels, map.size, map.size), 0, 0);
  for (const [spot, tone] of [
    [SPOT_HIDDEN, palette.unseen],
    [SPOT_EMPTY, palette.empty],
  ] as const) {
    context.fillStyle = tone;
    map.spots.forEach((at, n) => {
      if (at === spot) {
        context.fillRect(n % map.size, Math.floor(n / map.size), 1, 1);
      }
    });
  }
  return canvas;
}
