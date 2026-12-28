// The person's own Minecraft's textures for the blocks, piled up for the picture. Only the user's own file has
// any; everywhere else the world is drawn in flat colours of our own.
import {
  DataArrayTexture,
  NearestFilter,
  NearestMipmapLinearFilter,
  RepeatWrapping,
  RGBAFormat,
} from "three";
import { blockPictures } from "../../shared/pictures/Pixels";
import type { Tile } from "./blocks";
import type { Tiles } from "./Picture";

const SIDE = 16;

/** The bytes of one picture, 16 by 16. */
async function bytesOf(source: string): Promise<Uint8ClampedArray> {
  const image = new Image();
  image.src = source;
  await image.decode();
  const canvas = document.createElement("canvas");
  canvas.width = SIDE;
  canvas.height = SIDE;
  const pen = canvas.getContext("2d", { willReadFrequently: true });
  if (pen === null) {
    throw new Error("no canvas");
  }
  pen.drawImage(image, 0, 0);
  return pen.getImageData(0, 0, SIDE, SIDE).data;
}

export async function tilesOf(): Promise<Tiles | null> {
  const pictures = blockPictures();
  if (pictures === null) {
    return null;
  }
  const names = Object.keys(pictures);
  const all = await Promise.all(Object.values(pictures).map(bytesOf));
  const pile = new Uint8Array(SIDE * SIDE * 4 * all.length);
  for (const [at, bytes] of all.entries()) {
    pile.set(bytes, at * SIDE * SIDE * 4);
  }
  const texture = new DataArrayTexture(pile, SIDE, SIDE, all.length);
  texture.format = RGBAFormat;
  texture.magFilter = NearestFilter;
  texture.minFilter = NearestMipmapLinearFilter;
  texture.generateMipmaps = true;
  texture.wrapS = RepeatWrapping;
  texture.wrapT = RepeatWrapping;
  texture.needsUpdate = true;
  return { texture, at: (tile: Tile) => names.indexOf(tile) };
}
