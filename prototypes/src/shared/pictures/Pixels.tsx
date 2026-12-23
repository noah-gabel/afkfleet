// The one switch between our own drawings and Mojang's textures. `pnpm mine` builds the user's own file
// with the textures it fetched (scripts/mojang.mjs); every other build has none and shows the drawings,
// from the same screens. In git there are only the textures' names (names.json).
//
// A texture is shown in whole pixels only: one of its pixels is always the same whole number of the
// screen's (`--pixel`, set by usePixels), whatever the window's size, the look or the tuning.

import textures from "virtual:textures";
import { useLayoutEffect } from "react";
import { cx } from "../ui";
import names from "./names.json";

/** Whether this file shows Mojang's textures. */
export const HAS_TEXTURES = textures !== null;

/** The name of the texture for the item called `item`, if this file has one. */
export function textureOf(item: string): string | null {
  const name = (names.items as Record<string, string>)[item];
  return name !== undefined && textures?.[name] !== undefined ? name : null;
}

export const VITALS = names.vitals;

/** How many CSS pixels one pixel of a texture is: two, or what comes to whole ones on this screen. */
function pixel(): number {
  const { devicePixelRatio: ratio } = window;
  return Math.max(1, Math.floor(2 * ratio)) / ratio;
}

/** Keeps `--pixel` right while the window moves to another screen or is zoomed. */
export function usePixels() {
  useLayoutEffect(() => {
    if (!HAS_TEXTURES) {
      return;
    }
    const set = () => document.documentElement.style.setProperty("--pixel", `${pixel()}px`);
    set();
    window.addEventListener("resize", set);
    return () => window.removeEventListener("resize", set);
  }, []);
}

/** The texture `name`, `side` of its pixels wide and high. */
export function Pixels({
  name,
  side,
  className,
}: {
  name: string;
  side: 9 | 16;
  className?: string | undefined;
}) {
  const size = `calc(var(--pixel) * ${side})`;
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
