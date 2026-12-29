// The name of somebody in the live view: one of the page's own parts over the picture, so it's sharp at any
// size and has a ground of its own over whatever is behind it.
/** A name's row, with the gap to the next one. */
const ROW = 22;

interface Taken {
  readonly x: number;
  readonly y: number;
  readonly wide: number;
}

/**
 * Where a name goes so that it covers no other: as high as it wants, or in the nearest free row between `top`
 * and `bottom`. It's added to those that are `taken`.
 */
export function freeRow(taken: Taken[], wants: Taken, top: number, bottom: number): number {
  const beside = taken.filter(
    ({ x, wide }) => x < wants.x + wants.wide + 2 && wants.x < x + wide + 2,
  );
  const isFree = (y: number) =>
    y >= top && y <= bottom && beside.every((one) => Math.abs(one.y - y) >= ROW);
  const y =
    [wants.y, ...beside.flatMap((one) => [one.y - ROW, one.y + ROW])]
      .filter(isFree)
      .sort((a, b) => Math.abs(a - wants.y) - Math.abs(b - wants.y))
      .at(0) ?? wants.y;
  taken.push({ ...wants, y });
  return y;
}

export function nameTag(text: string): HTMLSpanElement {
  const name = document.createElement("span");
  name.dataset.name = "view-name";
  name.dataset.who = text;
  name.className =
    "pointer-events-none absolute top-0 left-0 rounded-sm bg-stage-panel px-1.5 font-mono text-xs leading-5 whitespace-nowrap text-game-fg";
  name.textContent = text;
  return name;
}
