// What moves, between two words about it: the agent tells positions five times a second, and the
// view goes from one to the next in between (S3). What was put somewhere else, or went farther
// than anything walks or flies in that time, is there at once: a jump isn't glided.

import type { Scene, SceneEntity } from "./core/protocol";
import { MOVES_EVERY } from "./form/caps";
import type { Bot } from "./form/message";

/** Farther than this in one step is no way one goes, in blocks. */
const LEAP = 8;
/** How far up and down one can look. */
const STEEPEST = 90;

/** An angle between -180 and 180 degrees. */
export function turned(degrees: number): number {
  return degrees - 360 * Math.round(degrees / 360);
}

/** Where something is and where it's turned: x, y, z in blocks, then degrees. */
type Place = readonly [number, number, number, number, number];

const distance = (a: Place, b: Place) => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);

/** One thing on its way from a place to another. */
class Glide {
  private from: Place;
  private to: Place;
  private since = Number.NEGATIVE_INFINITY;

  constructor(at: Place) {
    this.from = at;
    this.to = at;
  }

  /** Goes on to `to` from where it is now, or is there at once. */
  toward(to: Place, now: number, atOnce: boolean): void {
    const at = this.at(now);
    // The shorter way around, whichever turn the numbers are in.
    const yaw = at[3] + turned(to[3] - at[3]);
    const way = distance(at, to);
    // Who stands where they stood isn't on a way: nothing is drawn for them.
    const stays = way === 0 && yaw === at[3] && to[4] === at[4];
    const leaps = atOnce || stays || way > LEAP;
    this.to = [to[0], to[1], to[2], yaw, to[4]];
    this.from = leaps ? this.to : at;
    this.since = leaps ? Number.NEGATIVE_INFINITY : now;
  }

  moves(now: number): boolean {
    return now - this.since < MOVES_EVERY;
  }

  at(now: number): Place {
    const part = Math.min(1, Math.max(0, (now - this.since) / MOVES_EVERY));
    if (part === 1) {
      return this.to;
    }
    const mix = (n: 0 | 1 | 2 | 3 | 4) => this.from[n] + (this.to[n] - this.from[n]) * part;
    return [mix(0), mix(1), mix(2), mix(3), mix(4)];
  }
}

/** Everything as it stands at one moment. */
export interface Moment {
  /** The dimension's name. */
  readonly world: string;
  readonly bot: Pick<Bot, "x" | "y" | "z" | "yaw" | "pitch">;
  /** Where the eyes look: as the bot does, or where the person turned them. */
  readonly look: { readonly yaw: number; readonly pitch: number };
  /** How far over its feet the bot's eyes are, and what they're in where they see nothing. */
  readonly eyes: number;
  readonly covered: Scene["covered"];
  readonly entities: readonly SceneEntity[];
  /** Something is still on its way, so the next moment looks different. */
  readonly moving: boolean;
}

/** Where the bot and everything around it are at any moment, and where the person looks. */
export class Motion {
  /** Nothing glides: the person asked their system for less motion. */
  calm = false;
  private scene: Scene | undefined;
  private bot: Glide | undefined;
  private entities = new Map<number, Glide>();
  private own: { yaw: number; pitch: number } | undefined;

  /** Whether the person looks somewhere else than the bot. */
  get looksAway(): boolean {
    return this.own !== undefined;
  }

  /** The newest scene, or none: a world that's gone, with whoever was in it. */
  take(scene: Scene | undefined, now: number): void {
    const before = this.scene;
    this.scene = scene;
    if (scene === undefined) {
      this.bot = undefined;
      this.entities.clear();
      return;
    }
    const moved = before?.moves !== scene.moves;
    const atOnce = this.calm || scene.jumped || before?.world !== scene.world;
    const { bot } = scene;
    const place: Place = [bot.x, bot.y, bot.z, bot.yaw, bot.pitch];
    if (this.bot === undefined) {
      this.bot = new Glide(place);
    } else if (moved) {
      this.bot.toward(place, now, atOnce);
    }
    const glides = new Map<number, Glide>();
    for (const one of scene.entities) {
      const at: Place = [one.x, one.y, one.z, one.yaw, 0];
      const glide = this.entities.get(one.id);
      if (glide !== undefined && moved) {
        // The bot's jump is its own: what stands around it didn't jump with it.
        glide.toward(at, now, this.calm || before?.world !== scene.world);
      }
      glides.set(one.id, glide ?? new Glide(at));
    }
    this.entities = glides;
  }

  /** The person turns the eyes, in degrees: to the right and down. The bot doesn't turn. */
  look(right: number, down: number, now: number): void {
    const from = this.own ?? this.at(now)?.look;
    if (from !== undefined) {
      const pitch = Math.min(STEEPEST, Math.max(-STEEPEST, from.pitch + down));
      this.own = { yaw: turned(from.yaw + right), pitch };
    }
  }

  /** The eyes look where the bot does again. */
  lookBack(): void {
    this.own = undefined;
  }

  at(now: number): Moment | undefined {
    if (this.scene === undefined || this.bot === undefined) {
      return undefined;
    }
    const [x, y, z, yaw, pitch] = this.bot.at(now);
    let moving = this.bot.moves(now);
    const entities = this.scene.entities.map((entity): SceneEntity => {
      const glide = this.entities.get(entity.id);
      if (glide === undefined) {
        return entity;
      }
      moving ||= glide.moves(now);
      const at = glide.at(now);
      return { ...entity, x: at[0], y: at[1], z: at[2], yaw: at[3] };
    });
    const { world, eyes, covered } = this.scene;
    const look = this.own ?? { yaw, pitch };
    return { world, bot: { x, y, z, yaw, pitch }, look, eyes, covered, entities, moving };
  }
}
