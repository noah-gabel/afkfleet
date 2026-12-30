// The name of somebody in the live view: one of the page's own parts over the picture, so it's sharp at any
// size and has a ground of its own over whatever is behind it. Anybody on a server can choose one, and it can
// read like the app itself: so it looks like nothing the app says, a light label with square corners in both
// themes, and it's cut where it's longer than a name.
import { shortName } from "./beings";

/** A name's row: the label with its border, and the gap to the next one. */
export const ROW = 24;

export interface Taken {
  readonly x: number;
  readonly y: number;
  readonly wide: number;
}

/**
 * Where a name goes so that it covers no other: as high as it wants, or in the nearest free row between `top`
 * and `bottom`. It's added to those that are `taken`. Null where all of them are: one over another says neither.
 */
export function freeRow(taken: Taken[], wants: Taken, top: number, bottom: number): number | null {
  const beside = taken.filter(
    ({ x, wide }) => x < wants.x + wants.wide + 2 && wants.x < x + wide + 2,
  );
  const isFree = (y: number) =>
    y >= top && y <= bottom && beside.every((one) => Math.abs(one.y - y) >= ROW);
  const y =
    [wants.y, ...beside.flatMap((one) => [one.y - ROW, one.y + ROW])]
      .filter(isFree)
      .sort((a, b) => Math.abs(a - wants.y) - Math.abs(b - wants.y))
      .at(0) ?? null;
  if (y !== null) {
    taken.push({ ...wants, y });
  }
  return y;
}

/**
 * What of the app's own lies over the picture in `place`, as rows that are taken: no name covers the app's words
 * or its buttons, wherever somebody stands.
 */
export function appsRows(place: HTMLElement): readonly Taken[] {
  const all = place.closest('[data-name="view-in-room"], [data-name="filled-view"]');
  const { left, top, right, bottom } = place.getBoundingClientRect();
  const rows: Taken[] = [];
  for (const one of all?.querySelectorAll<HTMLElement>("[data-covers]") ?? []) {
    const box = one.getBoundingClientRect();
    if (box.width === 0 || box.right < left || box.left > right || box.top > bottom) {
      continue;
    }
    const at = { x: box.left - left - 3, wide: box.width + 6 };
    const [from, to] = [box.top - top, box.bottom - top - ROW + 2];
    for (let y = from; y < to; y += ROW) {
      rows.push({ ...at, y });
    }
    rows.push({ ...at, y: Math.max(from, to) });
  }
  return rows;
}

export function nameTag(text: string): HTMLSpanElement {
  const name = document.createElement("span");
  name.dataset.name = "view-name";
  name.className =
    "pointer-events-none absolute top-0 left-0 max-w-[calc(100%-4px)] truncate server-name px-1.5 leading-5";
  callIt(name, text);
  return name;
}

/** Puts `text` on its label, where it isn't on it yet. */
export function callIt(name: HTMLSpanElement, text: string) {
  const short = shortName(text);
  if (name.textContent !== short) {
    name.textContent = short;
    name.dataset.who = short;
  }
}
