// What the live view says about itself: typed, for whoever holds it. A bot's room decides how each
// reads and looks (the design track's D7).
import type { LeftOut, Textures } from "./core/protocol";
import type { PictureStanding } from "./form/pictures";

/** Which of the two pictures is the big one. */
export type Big = "eyes" | "map";

/** How far the picture is. */
export type PictureState =
  | PictureStanding
  /** Nothing has come for a while, not even the agent's sign of life: what's shown may be old. */
  | { readonly kind: "silent" }
  /** The view's own thread broke off. Opened again, it starts anew. */
  | { readonly kind: "stopped" };

export interface LiveViewState {
  readonly picture: PictureState;
  /**
   * The bot's eyes: `unavailable` on a PC that can't draw them, and `lost` while the graphics card
   * is away. The map is there either way. `covered` while the bot's head is in a block: nobody sees
   * anything from there.
   */
  readonly eyes: "starting" | "shown" | "covered" | "lost" | "unavailable";
  /** `asked` while a pack is on its way; `refused` for one that can't be read. */
  readonly textures: Textures | "asked";
  readonly big: Big;
  readonly leftOut: LeftOut;
}

export const AT_FIRST: LiveViewState = {
  picture: { kind: "waiting" },
  eyes: "starting",
  textures: "none",
  big: "eyes",
  leftOut: { entities: 0, blockEntities: 0, sections: 0 },
};

/** Whether the holder should ask the agent for a picture: there's none, or it can't be followed. */
export function needsPicture({ picture }: LiveViewState): boolean {
  return picture.kind === "waiting" || picture.kind === "behind";
}
