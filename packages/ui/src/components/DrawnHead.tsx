// A player's head, drawn by the app from the account's name: the same name always has the same one. It's
// what stands for a player until the app gets the face of a skin, and for a Bedrock account always, whose
// skin nobody can fetch (docs/design/decisions.md, D1-5 and D8-3). Decorative: the name goes with it.
const SKINS = ["fill-head-skin-1", "fill-head-skin-2", "fill-head-skin-3"] as const;
const HAIRS = [
  "fill-head-hair-1",
  "fill-head-hair-2",
  "fill-head-hair-3",
  "fill-head-hair-4",
  "fill-head-hair-5",
] as const;

type Rect = readonly [x: number, y: number, width: number, height: number];
/** What hair lies under its two rows at the top, in pixels of a face of 8 by 8. */
const STYLES: readonly (readonly Rect[])[] = [
  [
    [0, 2, 1, 1],
    [7, 2, 1, 1],
  ],
  [[0, 2, 3, 1]],
  [
    [0, 2, 1, 3],
    [7, 2, 1, 3],
  ],
  [
    [5, 2, 3, 1],
    [7, 3, 1, 1],
  ],
];

function hashOf(name: string): number {
  let hash = 7;
  for (const sign of name) {
    hash = (hash * 31 + (sign.codePointAt(0) ?? 0)) % 100_003;
  }
  return hash;
}

/** The head drawn from `name`. `className` is its size and its corners. */
export function DrawnHead({ name, className }: { name: string; className: string }) {
  const hash = hashOf(name);
  const hair = HAIRS[Math.floor(hash / 7) % HAIRS.length];
  const style = STYLES[Math.floor(hash / 41) % STYLES.length] ?? [];
  return (
    <svg
      aria-hidden="true"
      viewBox="0 0 8 8"
      shapeRendering="crispEdges"
      data-slot="drawn-head"
      className={`shrink-0 overflow-hidden ${className}`}
    >
      <rect width="8" height="8" className={SKINS[hash % SKINS.length]} />
      <rect width="8" height="2" className={hair} />
      {style.map(([x, y, width, height]) => (
        <rect key={`${x} ${y}`} x={x} y={y} width={width} height={height} className={hair} />
      ))}
      <rect x="2" y="4" width="1" height="1" className="fill-head-eye" />
      <rect x="5" y="4" width="1" height="1" className="fill-head-eye" />
      <rect x="3" y="6" width="2" height="1" className="fill-head-mouth" />
    </svg>
  );
}
