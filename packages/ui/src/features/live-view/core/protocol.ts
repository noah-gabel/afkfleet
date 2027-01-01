// What the page and the live view's own thread tell each other. Everything here can be sent from
// one to the other: plain values and arrays of numbers.
import type { Area, Bot } from "../form/message";
import type { PictureStanding } from "../form/pictures";
import type { Open, Raster } from "../map/raster";

/** To the thread. */
export type ToCore =
  /**
   * The first word: how many pictures the graphics card takes, 0 for a PC that draws no faces, and
   * how many codes are marks.
   */
  | { readonly kind: "open"; readonly pictures: number; readonly marks?: number | undefined }
  /** A message from the agent, inflated. */
  | { readonly kind: "message"; readonly bytes: Uint8Array<ArrayBuffer> }
  /** The pack for the names that were last asked for, or that there's none. */
  | { readonly kind: "pack"; readonly bytes: Uint8Array<ArrayBuffer> | null }
  /** Another pack may be there now: ask for all the names again. */
  | { readonly kind: "ask_again" }
  /** How many chunks to every side are drawn at most: fewer on a PC that draws slowly. */
  | { readonly kind: "reach"; readonly chunks: Area["radius"] }
  /** The stream was given back: what's held is old, until another picture begins. */
  | { readonly kind: "left" };

/** A section's faces, ready for the graphics card. */
export interface MadeSection {
  readonly key: string;
  /** Its place, in sections. */
  readonly x: number;
  readonly y: number;
  readonly z: number;
  readonly solid: Int16Array<ArrayBuffer>;
  /** The ones one sees through. */
  readonly blended: Int16Array<ArrayBuffer>;
}

/** An entity as it's drawn. */
export interface SceneEntity {
  readonly id: number;
  /** An identifier, or empty for a kind nobody can name. */
  readonly kind: string;
  /** A server's text, cleaned: shown as text, never as HTML. Empty for none. */
  readonly name: string;
  /** Its feet, in blocks. */
  readonly x: number;
  readonly y: number;
  readonly z: number;
  readonly width: number;
  readonly height: number;
  /** Where its head is turned, in degrees as the bot's yaw. */
  readonly yaw: number;
  /** What it's open to where it stands on the map; who's open to nothing isn't on the map. */
  readonly open: Open | undefined;
}

/** Where the bot is, and who is around it. */
export interface Scene {
  /** Counts the agent's messages of positions: a scene with the same number moved nothing. */
  readonly moves: number;
  /** The dimension's name. */
  readonly world: string;
  /** What's drawn of it: never more than the agent tells. */
  readonly area: Area;
  readonly bot: Bot;
  /** How far over its feet its eyes are, in blocks: less while it sneaks, swims or crawls. */
  readonly eyes: number;
  /**
   * What its eyes are in, where nobody could see out: a block, or a place that isn't known. From
   * there the world would lie open from within, caves and all, so nothing of it is drawn.
   */
  readonly covered: "block" | "unknown" | undefined;
  /** The bot was put where it is, so the view doesn't glide there. */
  readonly jumped: boolean;
  /** Without the bot itself, and without what's where nobody can see. */
  readonly entities: readonly SceneEntity[];
}

/** What's there and isn't shown, because there's more than a picture holds. */
export interface LeftOut {
  readonly entities: number;
  readonly blockEntities: number;
  /** Sections whose faces would be too many: they're shown as not known. */
  readonly sections: number;
}

/** Where the pack of textures stands. */
export type Textures = "none" | "shown" | "refused";

/** From the thread. */
export type FromCore =
  | { readonly kind: "standing"; readonly picture: PictureStanding; readonly leftOut: LeftOut }
  /** Asks for the pack for these block states, in this order. */
  | { readonly kind: "names"; readonly names: readonly string[] }
  | {
      readonly kind: "textures";
      readonly textures: Textures;
      /** Every picture's pixels, one picture behind the other. */
      readonly pixels: Uint8Array<ArrayBuffer>;
      readonly count: number;
    }
  /** Faces of the picture number `turn`, which may not be the one that's shown yet. */
  | {
      readonly kind: "sections";
      readonly turn: number;
      readonly made: readonly MadeSection[];
      readonly gone: readonly string[];
    }
  /**
   * From now on the picture number `turn` is the one that's shown, and no other is needed. `empty`
   * if nothing of it is made yet: then what was known of the world before it is gone too.
   */
  | { readonly kind: "show"; readonly turn: number; readonly empty: boolean }
  | { readonly kind: "scene"; readonly scene: Scene }
  | { readonly kind: "map"; readonly map: Raster };
