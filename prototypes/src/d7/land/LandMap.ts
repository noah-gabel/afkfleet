// Option C's map: the made-up world from straight above in flat colours, drawn with a plain canvas, so it's
// there on a PC that can't draw the picture. North is up. The bot is an arrow, everybody else a dot with a
// name, and where a roof is over the bot it's taken off at the height of its head, with its outline left.
import { namedIn, type Scene, type Seen, shortName } from "./beings";
import { B, BUSHES, LOOKS, type Rgb } from "./blocks";
import { chanceAt, type Land, landIn, roofOver, stageAt } from "./land";
import { CHUNK } from "./mesh";
import { appsRows, callIt, freeRow, nameTag, ROW, type Taken } from "./nameTag";

/** What of the map is in sight: how far its middle is from the bot, and how large a block is. */
export interface MapView {
  x: number;
  z: number;
  scale: number;
  isEased: boolean;
}

export interface MapAsked {
  scene: Scene | null;
  view: MapView;
  reach: number;
  /** The small map can't be moved, so what's known fills it: no empty strip beside the ground. */
  fills: boolean;
  isStill: boolean;
}

/** So many pictures a second: nothing on it goes faster than somebody walks. */
const RATE = 15;
/** What each dot is, for the map and for what explains it. */
export const DOTS = {
  player: "#4f8fe0",
  hidden: "#4f8fe0",
  cow: "#8a5a3c",
  zombie: "#d5533f",
  stand: "#8b8f93",
  bot: "#ffffff",
} as const;
const DARK = "#14181a";
const LIGHT = "#ffffff";
export const SPOT = "#ffd23c";
const UNKNOWN = "#2b3330";

const css = ([red, green, blue]: Rgb, by = 1): string =>
  `rgb(${[red, green, blue].map((one) => Math.round(Math.min(1, one * by) * 255)).join(" ")})`;

export class LandMap {
  readonly canvas = document.createElement("canvas");
  private readonly pen: CanvasRenderingContext2D;
  /** The ground, one of its points a block. */
  private readonly ground = document.createElement("canvas");
  private groundIs = "";
  private west = 0;
  private north = 0;
  private roof: ReadonlySet<string> = new Set();
  /** The rows the app's own words and buttons take, and when that was looked at. */
  private apps: readonly Taken[] = [];
  private looked: number | null = null;
  private readonly names = new Map<string, HTMLSpanElement>();
  private readonly watch: ResizeObserver;
  private frame = 0;
  private last = 0;
  private is: { x: number; z: number; scale: number } | null = null;
  private sees = "";

  constructor(
    private readonly place: HTMLElement,
    private readonly ask: () => MapAsked,
    private readonly onSpot: (off: { side: string; blocks: number } | null) => void,
  ) {
    const pen = this.canvas.getContext("2d");
    if (pen === null) {
      throw new Error("no canvas");
    }
    this.pen = pen;
    this.canvas.dataset.name = "view-map";
    this.canvas.className = "absolute inset-0 size-full";
    this.canvas.setAttribute("aria-hidden", "true");
    place.prepend(this.canvas);
    this.watch = new ResizeObserver(() => {
      this.last = 0;
    });
    this.watch.observe(place);
    this.frame = requestAnimationFrame(this.draw);
  }

  end() {
    cancelAnimationFrame(this.frame);
    this.watch.disconnect();
    for (const name of this.names.values()) {
      name.remove();
    }
    this.names.clear();
    this.canvas.width = 0;
    this.ground.width = 0;
    this.canvas.remove();
    delete this.place.dataset.sees;
    delete this.place.dataset.late;
  }

  private readonly draw = (time: number) => {
    this.frame = requestAnimationFrame(this.draw);
    const { scene, view, reach, fills, isStill } = this.ask();
    const { clientWidth: wide, clientHeight: high } = this.place;
    if (scene === null || wide === 0 || time - this.last < 1_000 / RATE - 4) {
      return;
    }
    const passed = Math.min(0.2, (time - this.last) / 1_000);
    this.last = time;
    const ratio = Math.min(2, window.devicePixelRatio);
    if (
      this.canvas.width !== Math.round(wide * ratio) ||
      this.canvas.height !== Math.round(high * ratio)
    ) {
      this.canvas.width = Math.round(wide * ratio);
      this.canvas.height = Math.round(high * ratio);
    }
    const land = landIn(scene);
    this.survey(land, scene, reach);
    const part = isStill || !view.isEased || this.is === null ? 1 : 1 - Math.exp(-passed * 9);
    const was = this.is ?? view;
    const size = fills ? Math.max(view.scale, this.filling(scene, wide, high)) : view.scale;
    this.is = {
      x: was.x + (view.x - was.x) * part,
      z: was.z + (view.z - was.z) * part,
      scale: was.scale + (size - was.scale) * part,
    };
    const { scale } = this.is;
    const [cx, cz] = [scene.bot.x + this.is.x, scene.bot.z + this.is.z];
    /** Where a place in the world is on the map, in its own points. */
    const at = (x: number, z: number) => ({
      x: (x - cx) * scale + wide / 2,
      y: (z - cz) * scale + high / 2,
    });
    const { pen } = this;
    pen.setTransform(ratio, 0, 0, ratio, 0, 0);
    pen.fillStyle = UNKNOWN;
    pen.fillRect(0, 0, wide, high);
    pen.imageSmoothingEnabled = false;
    const corner = at(this.west, this.north);
    pen.drawImage(
      this.ground,
      corner.x,
      corner.y,
      this.ground.width * scale,
      this.ground.height * scale,
    );
    for (const { x, z } of land.bushes) {
      const stage = BUSHES[stageAt(x, z, scene.now, scene.isPicked)];
      const point = at(x, z);
      if (this.isKnown(x, z)) {
        const side = (stage.wide / 16) * scale;
        const gap = (scale - side) / 2;
        pen.fillStyle = css(stage.colour, 0.9 + chanceAt(x, z) * 0.2);
        pen.fillRect(point.x + gap, point.y + gap, side, side);
        if (stage.ripe) {
          pen.fillStyle = "#cc2229";
          const dot = Math.max(1, scale / 5);
          pen.fillRect(point.x + scale * 0.3, point.y + scale * 0.3, dot, dot);
          pen.fillRect(point.x + scale * 0.6, point.y + scale * 0.55, dot, dot);
        }
      }
    }
    this.outline(at, scale);
    this.spot(scene, at, scale, wide, high);
    this.people(scene, at, scale, wide, high);
    this.canvas.dataset.frames = String(Number(this.canvas.dataset.frames ?? 0) + 1);
    this.place.dataset.late = scene.late.toFixed(1);
  };

  /** How large a block has to be for the ground to reach every edge, with the bot in the middle. */
  private filling({ bot }: Scene, wide: number, high: number): number {
    const beside = Math.min(bot.x - this.west, this.west + this.ground.width - bot.x);
    const above = Math.min(bot.z - this.north, this.north + this.ground.height - bot.z);
    return Math.max(wide / 2 / beside, high / 2 / above);
  }

  private isKnown(x: number, z: number): boolean {
    return (
      x >= this.west &&
      z >= this.north &&
      x < this.west + this.ground.width &&
      z < this.north + this.ground.height
    );
  }

  /** The blocks from above, once for as long as nothing of it changes. */
  private survey(land: Land, { bot, now, land: id }: Scene, reach: number) {
    const [cx, cz] = [Math.floor(bot.x / CHUNK) - reach, Math.floor(bot.z / CHUNK) - reach];
    const [bx, by, bz] = [Math.floor(bot.x), Math.floor(bot.y), Math.floor(bot.z)];
    const over = roofOver(land, bx, by + 1, bz, now);
    const changes = land.changes.map(({ x, z }) => land.blockAt(x, by, z, now)).join();
    const key = `${id} ${cx} ${cz} ${reach} ${over} ${by} ${changes}`;
    if (key === this.groundIs) {
      return;
    }
    this.groundIs = key;
    this.west = cx * CHUNK;
    this.north = cz * CHUNK;
    const side = (2 * reach + 1) * CHUNK;
    this.roof = over === null ? new Set() : sameRoof(land, bx, over, bz, now);
    this.ground.width = side;
    this.ground.height = side;
    const pen = this.ground.getContext("2d");
    if (pen === null) {
      return;
    }
    for (let z = this.north; z < this.north + side; z += 1) {
      for (let x = this.west; x < this.west + side; x += 1) {
        const from = this.roof.has(`${x} ${z}`) ? by + 1 : land.to;
        const seen = topOf(land, x, from, z, now);
        if (seen === null) {
          continue;
        }
        const north = topOf(land, x, from, z - 1, now)?.y ?? seen.y;
        // Higher ground is lighter towards the south, as on the game's own maps.
        const slope = seen.y > north ? 1.08 : seen.y < north ? 0.88 : 1;
        pen.fillStyle = css(seen.colour, slope * (0.95 + chanceAt(x, z) * 0.08));
        pen.fillRect(x - this.west, z - this.north, 1, 1);
      }
    }
  }

  /** Where the roof ends that was taken off. */
  private outline(at: (x: number, z: number) => { x: number; y: number }, scale: number) {
    if (this.roof.size === 0) {
      return;
    }
    const { pen } = this;
    pen.beginPath();
    for (const key of this.roof) {
      const [x = 0, z = 0] = key.split(" ").map(Number);
      const from = at(x, z);
      for (const [dx, dz, x0, y0, x1, y1] of [
        [0, -1, 0, 0, 1, 0],
        [0, 1, 0, 1, 1, 1],
        [-1, 0, 0, 0, 0, 1],
        [1, 0, 1, 0, 1, 1],
      ] as const) {
        if (!this.roof.has(`${x + dx} ${z + dz}`)) {
          pen.moveTo(from.x + x0 * scale, from.y + y0 * scale);
          pen.lineTo(from.x + x1 * scale, from.y + y1 * scale);
        }
      }
    }
    pen.lineWidth = 3;
    pen.strokeStyle = DARK;
    pen.stroke();
    pen.lineWidth = 1.2;
    pen.setLineDash([5, 3]);
    pen.strokeStyle = LIGHT;
    pen.stroke();
    pen.setLineDash([]);
  }

  /** The job's spot as a frame on the ground, or, further off than the map shows, at the map's edge. */
  private spot(
    { spot, bot }: Scene,
    at: (x: number, z: number) => { x: number; y: number },
    scale: number,
    wide: number,
    high: number,
  ) {
    if (spot === null) {
      this.onSpot(null);
      return;
    }
    const { pen } = this;
    const point = at(spot.x, spot.z);
    const isOff = point.x < 0 || point.y < 0 || point.x > wide || point.y > high;
    const side = Math.max(10, scale * 1.7);
    const x = Math.min(wide - 9, Math.max(9, point.x));
    const y = Math.min(high - 9, Math.max(9, point.y));
    pen.lineWidth = 5;
    pen.strokeStyle = DARK;
    pen.strokeRect(x - side / 2, y - side / 2, side, side);
    pen.lineWidth = 2.5;
    pen.strokeStyle = SPOT;
    pen.strokeRect(x - side / 2, y - side / 2, side, side);
    this.onSpot(
      isOff
        ? {
            side: point.y < 0 ? "north" : point.y > high ? "south" : point.x < 0 ? "west" : "east",
            blocks: Math.round(Math.hypot(spot.x - bot.x, spot.z - bot.z)),
          }
        : spot.y - bot.y > 3
          ? // Its frame is on the map, and nothing there tells that it's far over the bot.
            { side: "above", blocks: Math.round(spot.y - bot.y) }
          : null,
    );
  }

  private people(
    scene: Scene,
    at: (x: number, z: number) => { x: number; y: number },
    scale: number,
    wide: number,
    high: number,
  ) {
    const sees: string[] = [];
    if (this.looked === null || performance.now() - this.looked > 200) {
      this.looked = performance.now();
      this.apps = appsRows(this.place);
    }
    const taken = [...this.apps];
    // The bot lies over the rest, and its name goes first: then the others' that the picture has.
    const { bot, others } = scene;
    const named = [bot, ...namedIn(scene)];
    for (const [id, name] of this.names) {
      if (!named.some((one) => one.id === id)) {
        name.remove();
        this.names.delete(id);
      }
    }
    const round = Math.max(4.5, Math.min(9, scale * 0.6));
    const isOn = (point: { x: number; y: number }) =>
      point.x > 0 && point.y > 0 && point.x < wide && point.y < high;
    for (const one of [...others.toReversed(), bot]) {
      const point = at(one.x, one.z);
      if (isOn(point)) {
        this.dot(one, point, round);
      }
    }
    for (const one of named) {
      const point = at(one.x, one.z);
      const isIn = isOn(point);
      let name = this.names.get(one.id);
      if (name === undefined) {
        name = nameTag(one.name);
        this.place.append(name);
        this.names.set(one.id, name);
      }
      callIt(name, one.name);
      name.hidden = !isIn;
      if (!isIn) {
        continue;
      }
      // Beside its dot; the bot's under its arrow, where whoever stands behind it isn't covered.
      const long = name.offsetWidth;
      const x = one.id === "bot" ? point.x - long / 2 : point.x + round + 5;
      const y = one.id === "bot" ? point.y - round * 1.5 - 24 : point.y - 10;
      const left = Math.min(wide - long - 2, Math.max(2, x));
      const top = freeRow(
        taken,
        { x: left, y: Math.min(high - ROW, Math.max(2, y)), wide: long },
        2,
        high - ROW,
      );
      name.hidden = top === null;
      if (one.id === "bot") {
        // Nobody's name covers the arrow: whoever stands right beside the bot has theirs above or below it.
        taken.push({ x: point.x - round * 1.2, y: point.y - ROW / 2, wide: round * 2.4 });
      }
      if (top !== null) {
        sees.push(shortName(one.name));
        name.style.transform = `translate(${Math.round(left)}px, ${Math.round(top)}px)`;
      }
    }
    const now = sees.join(", ");
    if (now !== this.sees) {
      this.sees = now;
      this.place.dataset.sees = now;
    }
  }

  private dot(one: Seen, point: { x: number; y: number }, round: number) {
    const { pen } = this;
    pen.lineWidth = 2;
    pen.strokeStyle = DARK;
    if (one.id === "bot") {
      this.arrow(point, one.yaw, round * 1.5);
      return;
    }
    pen.beginPath();
    pen.arc(point.x, point.y, round + 1, 0, Math.PI * 2);
    pen.fillStyle = LIGHT;
    pen.fill();
    pen.stroke();
    pen.beginPath();
    pen.arc(point.x, point.y, round - 1, 0, Math.PI * 2);
    pen.fillStyle = DOTS[one.kind];
    pen.fill();
  }

  /** The bot, pointing where it looks. */
  private arrow({ x, y }: { x: number; y: number }, yaw: number, long: number) {
    const { pen } = this;
    pen.save();
    pen.translate(x, y);
    pen.rotate(-yaw);
    pen.beginPath();
    pen.moveTo(0, -long);
    pen.lineTo(long * 0.72, long * 0.8);
    pen.lineTo(0, long * 0.42);
    pen.lineTo(-long * 0.72, long * 0.8);
    pen.closePath();
    pen.fillStyle = LIGHT;
    pen.fill();
    pen.lineWidth = 2.5;
    pen.stroke();
    pen.restore();
  }
}

/** The highest block at (`x`, `z`) from `from` down, and its colour from above. */
function topOf(land: Land, x: number, from: number, z: number, now: number) {
  for (let y = from; y >= land.from; y -= 1) {
    const block = land.blockAt(x, y, z, now);
    // A bush is drawn over the ground by itself, since it grows.
    const look = block === B.bush ? null : LOOKS[block];
    if (look !== null) {
      return { y, colour: look.top };
    }
  }
  return null;
}

/** Every place under the same roof: what touches the block over the bot at that height. */
function sameRoof(land: Land, x: number, y: number, z: number, now: number): ReadonlySet<string> {
  const found = new Set<string>([`${x} ${z}`]);
  const open: [number, number][] = [[x, z]];
  for (let next = open.pop(); next !== undefined && found.size < 2_000; next = open.pop()) {
    for (const [dx, dz] of [
      [1, 0],
      [-1, 0],
      [0, 1],
      [0, -1],
    ] as const) {
      const [nx, nz] = [next[0] + dx, next[1] + dz];
      const key = `${nx} ${nz}`;
      if (!found.has(key) && land.blockAt(nx, y, nz, now) !== B.air) {
        found.add(key);
        open.push([nx, nz]);
      }
    }
  }
  return found;
}
