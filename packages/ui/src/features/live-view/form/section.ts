// A section's blocks, 16×16×16, as compact as they came: fleet-core's `section.rs`.
import { AIR, MISSING } from "./caps";
import { notAllowed } from "./errors";
import type { Reader } from "./reader";

/** How many cells a section has. */
export const CELLS = 4096;
/** The most codes for which each block takes one byte. */
const FEW = 256;

/** A section's codes. A cell's number is its height's four bits, then z's, then x's. */
export type Section =
  /** Every block is the same. */
  | { readonly kind: "one"; readonly code: number }
  /** Up to 256 different ones, and for each block which. */
  | { readonly kind: "few"; readonly palette: Uint16Array; readonly cells: Uint8Array }
  /** Every block's own. */
  | { readonly kind: "many"; readonly codes: Uint16Array };

/** A section of nothing but air. */
export const ALL_AIR: Section = { kind: "one", code: AIR };

/** Codes that changed in a section: cells in order, and the code each has now. */
export interface Cells {
  readonly cells: Uint16Array;
  readonly codes: Uint16Array;
}

/** The code of a cell. */
export function codeIn(section: Section, cell: number): number {
  switch (section.kind) {
    case "one":
      return section.code;
    case "few":
      return section.palette[section.cells[cell] ?? 0] ?? MISSING;
    case "many":
      return section.codes[cell] ?? MISSING;
  }
}

/** The highest of some codes. */
export function highest(codes: Uint16Array): number {
  let most = 0;
  for (const code of codes) {
    if (code > most) {
      most = code;
    }
  }
  return most;
}

/** The highest code a section names, whether a block has it or not. */
export function highestIn(section: Section): number {
  switch (section.kind) {
    case "one":
      return section.code;
    case "few":
      return highest(section.palette);
    case "many":
      return highest(section.codes);
  }
}

/** Writes a section's 4,096 codes to `out`. */
export function spread(section: Section, out: Uint16Array): void {
  if (section.kind === "one") {
    out.fill(section.code);
  } else if (section.kind === "many") {
    out.set(section.codes);
  } else {
    const { palette, cells } = section;
    for (let cell = 0; cell < CELLS; cell += 1) {
      out[cell] = palette[cells[cell] ?? 0] ?? MISSING;
    }
  }
}

/** The section with these codes, as compact as it goes. */
export function sectionOf(codes: Uint16Array): Section {
  const places = new Map<number, number>();
  const cells = new Uint8Array(CELLS);
  for (let cell = 0; cell < CELLS; cell += 1) {
    const code = codes[cell] ?? MISSING;
    let place = places.get(code);
    if (place === undefined) {
      place = places.size;
      if (place === FEW) {
        return { kind: "many", codes: codes.slice() };
      }
      places.set(code, place);
    }
    cells[cell] = place;
  }
  const palette = Uint16Array.from(places.keys());
  return palette.length === 1
    ? { kind: "one", code: palette[0] ?? MISSING }
    : { kind: "few", palette, cells };
}

/** The section with some cells changed. */
export function withCells(section: Section, { cells, codes }: Cells): Section {
  const all = new Uint16Array(CELLS);
  spread(section, all);
  cells.forEach((cell, n) => {
    all[cell] = codes[n] ?? MISSING;
  });
  return sectionOf(all);
}

/** Reads a section: one code for all, a palette and a byte a block, or every block's own. */
export function readSection(from: Reader): Section {
  const count = from.count("section", FEW, 1);
  if (count === 0) {
    const bytes = from.take(2 * CELLS);
    const view = new DataView(bytes.buffer);
    const codes = new Uint16Array(CELLS);
    for (let cell = 0; cell < CELLS; cell += 1) {
      codes[cell] = view.getUint16(2 * cell, true);
    }
    return { kind: "many", codes };
  }
  const palette = new Uint16Array(count);
  for (let n = 0; n < count; n += 1) {
    palette[n] = from.short();
  }
  if (count === 1) {
    return { kind: "one", code: palette[0] ?? MISSING };
  }
  const cells = from.take(CELLS);
  if (cells.some((place) => place >= count)) {
    throw notAllowed("section");
  }
  return { kind: "few", palette, cells };
}
