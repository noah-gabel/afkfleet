// How a map is moved: option C's, and in the others where the tuning panel gives a PC without 3D a map.
import type { Way } from "./hand";
import type { MapView } from "./land/LandMap";

export type Over = Omit<MapView, "isEased">;
const between = (low: number, high: number, value: number) => Math.min(high, Math.max(low, value));
/** Nobody loses the bot: the map ends a little further than what's known. */
const near = (blocks: number) => between(-60, 60, blocks);

export const PANS: Way<Over> = {
  home: { x: 0, z: 0, scale: 9 },
  drag: ({ x, z, scale }, right, down) => ({
    x: near(x - right / scale),
    z: near(z - down / scale),
    scale,
  }),
  step: ({ x, z, scale }, right, down) => ({
    x: near(x + (right * 40) / scale),
    z: near(z + (down * 40) / scale),
    scale,
  }),
  zoom: ({ x, z, scale }, nearer) => ({ x, z, scale: between(2.5, 26, scale * 1.25 ** nearer) }),
};
