// Looking around through the bot's eyes: option A's whole room, and one press away in the others. The bot's own
// head stays where it is.
import type { Way } from "./hand";
import type { Camera } from "./land/Picture";

export type Look = Omit<Camera, "isEased">;
const QUARTER = Math.PI / 2;
/** One press of an arrow: an eighth of a half turn. */
const STEP = Math.PI / 8;

/** It looks half down already where it stands, so this much more is as far as a head goes. */
const upTo = (pitch: number) => Math.min(QUARTER + 0.3, Math.max(-QUARTER + 0.45, pitch));

export const LOOKS: Way<Look> = {
  home: { yaw: 0, pitch: 0, far: 0 },
  // The picture follows the hand: all of its width is a little more than a half turn.
  drag: ({ yaw, pitch, far }, right, down, wide) => {
    const by = (Math.PI * 1.25) / Math.max(420, wide);
    return { yaw: yaw + right * by, pitch: upTo(pitch + down * by), far };
  },
  step: ({ yaw, pitch, far }, right, down) => ({
    yaw: yaw - right * STEP,
    pitch: upTo(pitch - (down * STEP) / 2),
    far,
  }),
  zoom: null,
};
