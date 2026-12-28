// The one switch between our own drawings and Mojang's textures. `pnpm mine` builds the user's own file
// with the textures it fetched (scripts/mojang.mjs); every other build has none and shows the drawings,
// from the same screens. In git there are only the textures' names (names.json).
//
// A texture is shown in whole pixels only: one of its pixels is always the same whole number of the
// screen's (`--pixel`, set by usePixels), whatever the window's size, the look or the tuning.

import textures from "virtual:textures";
import { createContext, useContext, useLayoutEffect } from "react";
import { cx } from "../ui";
import names from "./names.json";

/** Whether this file has Mojang's textures. */
export const HAS_TEXTURES = textures !== null;

/**
 * Whether the person wants to see them. In D6 that's asked, as in the real app; everywhere else the user's
 * own file shows them from the start.
 */
export const PicturesContext = createContext(true);

/** Whether the game's textures are shown: this file has them, and the person wants them. */
export function useTextures(): boolean {
  return useContext(PicturesContext) && HAS_TEXTURES;
}

/** The name of the texture for the item called `item`, if this file has one. */
export function textureOf(item: string): string | null {
  const name = (names.items as Record<string, string>)[item];
  return name !== undefined && textures?.[name] !== undefined ? name : null;
}

export const VITALS = names.vitals;

/** D7: the textures of the made-up world's blocks by their names there, each as an address; null without them. */
export const blockPictures = (): Readonly<Record<string, string>> | null =>
  textures === null ? null : addressesOf(textures);

const addressesOf = (all: Readonly<Record<string, string>>): Readonly<Record<string, string>> =>
  Object.fromEntries(
    Object.entries(names.blocks).map(([name, texture]) => [
      name,
      `data:image/png;base64,${all[texture] ?? ""}`,
    ]),
  );

/** How many CSS pixels one pixel of a texture is: `wanted`, or what comes to whole ones on this screen. */
function pixel(wanted: number): number {
  const { devicePixelRatio: ratio } = window;
  return Math.max(1, Math.floor(wanted * ratio)) / ratio;
}

/** Keeps `--pixel` and `--pixel-big` right while the window moves to another screen or is zoomed. */
export function usePixels() {
  useLayoutEffect(() => {
    if (!HAS_TEXTURES) {
      return;
    }
    const set = () => {
      const { style } = document.documentElement;
      style.setProperty("--pixel", `${pixel(2)}px`);
      style.setProperty("--pixel-big", `${pixel(3)}px`);
    };
    set();
    window.addEventListener("resize", set);
    return () => window.removeEventListener("resize", set);
  }, []);
}

/** The texture `name`, `side` of its pixels wide and high; `big` is half as large again. */
export function Pixels({
  name,
  side,
  big = false,
  className,
}: {
  name: string;
  side: 9 | 16;
  big?: boolean;
  className?: string | undefined;
}) {
  const size = `calc(var(${big ? "--pixel-big" : "--pixel"}) * ${side})`;
  return (
    <img
      src={`data:image/png;base64,${textures?.[name] ?? ""}`}
      alt=""
      draggable={false}
      data-texture={name}
      className={cx("block max-w-none shrink-0 [image-rendering:pixelated] select-none", className)}
      style={{ width: size, height: size }}
    />
  );
}
