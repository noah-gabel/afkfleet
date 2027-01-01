// The map on its canvas: always there, also on a PC that draws no eyes, since a plain canvas is all
// it needs. North is up. What isn't known has lines and what nobody can see has dots, as in the
// bot's eyes, so that neither looks like a block. The small map goes with the bot and shows a dot
// for everybody; the large one has their names too, and the person moves and zooms it.
import type { SceneEntity } from "../core/protocol";
import type { Moment } from "../glide";
import { type Box, firstOf, isCalled, MOST_NAMES, roomFor } from "../names";
import type { Palette } from "../palette";
import { type Sign, shapeOf } from "../shapes";
import { calledOf, NORTH_MARK, shortened } from "../texts";
import { type Raster, SPOT_EMPTY, SPOT_HIDDEN } from "./raster";

/** Sizes in CSS pixels. */
const LETTERS = 11;
const MARK = 4;
const ARROW = 9;
const LINES_APART = 8;
const NAME_HIGH = 16;
/** The frame around the job's spot is at least this large. */
const FRAME = 12;
/** A block is at least this large before one nobody can see gets a dot of its own. */
const DOTS_FROM = 3;
/** The large map shows this many blocks from its upper edge to its lower one, or fills its place. */
const HIGH = 40;
/** How much closer and farther one can look than that. */
const CLOSEST = 8;
const FARTHEST = 0.5;

/** A block of a world: where the bot's job is done. */
export interface Spot {
  /** The dimension's name: in another one nothing is marked. */
  readonly world: string;
  readonly x: number;
  readonly z: number;
}

/** Someone on the map. */
export interface Mark {
  readonly entity: SceneEntity;
  readonly sign: Sign;
  /** It's on the roof over the bot, which the map leaves out. */
  readonly above: boolean;
}

/**
 * Who's on the map: whoever is open to the sky or to the bot. Who's in a cave or under another
 * roof isn't, and neither is what only lies around.
 */
export function marksOf(entities: readonly SceneEntity[]): readonly Mark[] {
  return entities.flatMap((entity): Mark[] => {
    const { sign } = shapeOf(entity.kind);
    return sign === undefined || entity.open === undefined
      ? []
      : [{ entity, sign, above: entity.open === "roof" }];
  });
}

interface Place {
  /** How large a block is, and where the map's first one begins, in CSS pixels. */
  readonly scale: number;
  readonly left: number;
  readonly top: number;
}

export class MapCanvas {
  readonly canvas = document.createElement("canvas");
  /** Whether it's the large one. */
  large = false;
  /** Where the bot's job is done, if anywhere. */
  spot: Spot | undefined;
  private readonly context = this.canvas.getContext("2d");
  /** What isn't known, as large as the picture: it lies under everything. */
  private readonly back = document.createElement("canvas");
  /** The map's blocks, a pixel each. */
  private blocks: HTMLCanvasElement | undefined;
  private unseen: readonly (readonly [number, number])[] = [];
  private map: Raster | undefined;
  private palette: Palette | undefined;
  private font = "sans-serif";
  private old = true;
  private size = { width: 0, height: 0, ratio: 0 };
  /** Where the person moved it, in blocks; otherwise it goes with the bot. */
  private middle: { x: number; z: number } | undefined;
  private closer = 1;
  private bot: { readonly x: number; readonly z: number } | undefined;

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

  /** Whether the person moved it away from the bot, or looks closer or from farther. */
  get moved(): boolean {
    return this.middle !== undefined || this.closer !== 1;
  }

  /** Moves the map under its place, in CSS pixels, no farther than to its edge. */
  move(right: number, down: number): void {
    const { map } = this;
    if (map !== undefined) {
      const { scale } = this.place(map);
      const from = this.middleOf(map);
      const within = (at: number, first: number) =>
        Math.min(first + map.size, Math.max(first, at));
      this.middle = {
        x: within(from.x - right / scale, map.x),
        z: within(from.z - down / scale, map.z),
      };
    }
  }

  /** Looks closer, or from farther: a block gets `times` as large. */
  zoom(times: number): void {
    const closer = Math.min(CLOSEST, Math.max(FARTHEST, this.closer * times));
    // What comes back to where it began is no change of the person's any more.
    this.closer = Math.abs(closer - 1) < 0.01 ? 1 : closer;
  }

  /** Goes with the bot again. */
  home(): void {
    this.middle = undefined;
    this.closer = 1;
  }

  close(): void {
    this.canvas.remove();
    for (const canvas of [this.canvas, this.back, this.blocks]) {
      if (canvas !== undefined) {
        canvas.width = 0;
      }
    }
  }

  /** Draws the map, as large as its place is on the page. */
  draw(moment: Moment | undefined, width: number, height: number, ratio: number): void {
    const { context, palette, size } = this;
    if (context === null || palette === undefined || width < 1 || height < 1) {
      return;
    }
    const other = size.width !== width || size.height !== height || size.ratio !== ratio;
    if (other) {
      this.size = { width, height, ratio };
      this.canvas.width = Math.round(width * ratio);
      this.canvas.height = Math.round(height * ratio);
    }
    if (other || this.old) {
      this.drawBack(palette);
    }
    if (this.old) {
      this.old = false;
      this.drawBlocks(palette);
    }
    if (moment !== undefined) {
      this.bot = moment.bot;
    }
    context.setTransform(1, 0, 0, 1, 0, 0);
    context.drawImage(this.back, 0, 0);
    context.setTransform(ratio, 0, 0, ratio, 0, 0);
    if (this.map !== undefined) {
      const place = this.place(this.map);
      this.drawGround(context, palette, this.map, place);
      if (moment !== undefined) {
        this.drawMarks(context, palette, this.map, place, moment);
      }
    }
    this.drawNorth(context, palette);
  }

  private middleOf(map: Raster): { readonly x: number; readonly z: number } {
    const half = map.size / 2;
    return this.middle ?? this.bot ?? { x: map.x + half, z: map.z + half };
  }

  private place(map: Raster): Place {
    const { width, height } = this.size;
    const fits = Math.min(width, height) / map.size;
    const fills = Math.max(width, height) / map.size;
    const scale = this.large
      ? Math.max(fits, Math.min(fills, height / HIGH)) * this.closer
      : fits;
    const { x, z } = this.middleOf(map);
    return { scale, left: width / 2 - (x - map.x) * scale, top: height / 2 - (z - map.z) * scale };
  }

  private drawBack(palette: Palette): void {
    const { back, size } = this;
    back.width = this.canvas.width;
    back.height = this.canvas.height;
    const context = back.getContext("2d");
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
  }

  private drawBlocks(palette: Palette): void {
    const { map } = this;
    this.blocks = map && blocksOf(map, palette);
    const unseen: (readonly [number, number])[] = [];
    map?.spots.forEach((spot, n) => {
      if (spot === SPOT_HIDDEN) {
        unseen.push([(n % map.size) + 0.5, Math.floor(n / map.size) + 0.5]);
      }
    });
    this.unseen = unseen;
  }

  private drawGround(
    context: CanvasRenderingContext2D,
    palette: Palette,
    map: Raster,
    { scale, left, top }: Place,
  ): void {
    if (this.blocks !== undefined) {
      context.imageSmoothingEnabled = false;
      context.drawImage(this.blocks, left, top, map.size * scale, map.size * scale);
    }
    if (scale >= DOTS_FROM) {
      context.fillStyle = palette.unseenDot;
      const dot = Math.max(1, scale / 4);
      for (const [x, z] of this.unseen) {
        context.fillRect(left + x * scale - dot / 2, top + z * scale - dot / 2, dot, dot);
      }
    }
  }

  private drawMarks(
    context: CanvasRenderingContext2D,
    palette: Palette,
    map: Raster,
    { scale, left, top }: Place,
    { world, bot, entities }: Moment,
  ): void {
    const placed = (x: number, z: number) =>
      [left + (x - map.x) * scale, top + (z - map.z) * scale] as const;
    const [botX, botY] = placed(bot.x, bot.z);
    context.lineWidth = 2;
    if (this.spot?.world === world) {
      const [x, y] = placed(Math.floor(this.spot.x) + 0.5, Math.floor(this.spot.z) + 0.5);
      const wide = Math.max(FRAME, scale);
      context.strokeStyle = palette.spot;
      context.strokeRect(x - wide / 2, y - wide / 2, wide, wide);
    }
    const marks = marksOf(entities);
    context.lineWidth = 1.5;
    for (const { entity, sign, above } of marks) {
      const [x, y] = placed(entity.x, entity.z);
      drawSign(context, sign, x, y);
      const tone = palette[sign];
      context.fillStyle = above ? palette.label : tone;
      context.fill();
      context.strokeStyle = above ? tone : palette.label;
      context.stroke();
    }
    drawArrow(context, palette, botX, botY, bot.yaw);
    if (this.large) {
      const arrow = { x: botX - ARROW, y: botY - ARROW, width: 2 * ARROW, height: 2 * ARROW };
      this.drawNames(context, palette, marks, placed, arrow, bot);
    }
  }

  /** Twelve names at most, players first, each beside its dot where no other lies. */
  private drawNames(
    context: CanvasRenderingContext2D,
    palette: Palette,
    marks: readonly Mark[],
    placed: (x: number, z: number) => readonly [number, number],
    arrow: Box,
    bot: Moment["bot"],
  ): void {
    const { width, height } = this.size;
    const seen = marks
      .map(({ entity }) => entity)
      .filter((one) => {
        const [x, y] = placed(one.x, one.z);
        return isCalled(one) && x >= 0 && y >= 0 && x <= width && y <= height;
      });
    context.font = `600 ${LETTERS}px ${this.font}`;
    context.textBaseline = "middle";
    const taken: Box[] = [arrow];
    for (const entity of firstOf(seen, bot).slice(0, MOST_NAMES)) {
      const text = shortened(calledOf(entity));
      const [x, y] = placed(entity.x, entity.z);
      const wide = context.measureText(text).width + 6;
      const box = roomFor(besides(x, y, wide), taken);
      if (box !== undefined) {
        taken.push(box);
        context.fillStyle = palette.label;
        context.fillRect(box.x, box.y, box.width, box.height);
        context.fillStyle = palette.labelText;
        context.fillText(text, box.x + 3, box.y + NAME_HIGH / 2);
      }
    }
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

/** Where a name may stand: right of its dot, left of it, and then a line farther down or up. */
function* besides(x: number, y: number, width: number): Generator<Box> {
  for (const line of [0, 1, -1, 2, -2, 3, -3, 4, -4]) {
    for (const from of [x + MARK + 3, x - MARK - 3 - width]) {
      yield { x: from, y: y + (line - 0.5) * NAME_HIGH, width, height: NAME_HIGH };
    }
  }
}

/** The outline of a dot: each kind has a shape too, for who can't tell the colours apart. */
export function drawSign(
  context: Pick<CanvasRenderingContext2D, "beginPath" | "closePath" | "arc" | "moveTo" | "lineTo">,
  sign: Sign,
  x: number,
  y: number,
): void {
  const through = (...corners: readonly (readonly [number, number])[]) => {
    corners.forEach(([right, down], n) => {
      context[n === 0 ? "moveTo" : "lineTo"](x + right * MARK, y + down * MARK);
    });
    context.closePath();
  };
  context.beginPath();
  if (sign === "player") {
    context.arc(x, y, MARK * 1.25, 0, 2 * Math.PI);
  } else if (sign === "creature") {
    context.arc(x, y, MARK * 0.8, 0, 2 * Math.PI);
  } else if (sign === "hurts") {
    through([0, -1.4], [1.3, 1], [-1.3, 1]);
  } else {
    through([-0.9, -0.9], [0.9, -0.9], [0.9, 0.9], [-0.9, 0.9]);
  }
}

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
