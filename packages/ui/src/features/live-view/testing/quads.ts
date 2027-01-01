// Reads the mesher's numbers back, for tests: what a graphics card would be given.
import { CORNER } from "../mesh/quads";

export interface Quad {
  /** Each corner's place in its section, in blocks. */
  readonly corners: readonly (readonly [number, number, number])[];
  /** Each corner's place in the picture, in pictures. */
  readonly places: readonly (readonly [number, number])[];
  readonly picture: number;
  readonly colour: readonly [number, number, number];
  readonly alpha: number;
  /** Which way it looks: the side's number, or -1 for none of the six. */
  readonly side: number;
}

const DIRECTIONS = ["0,-1,0", "0,1,0", "0,0,-1", "0,0,1", "-1,0,0", "1,0,0"];

export function quadsOf(data: Int16Array): Quad[] {
  const quads: Quad[] = [];
  for (let from = 0; from < data.length; from += 4 * CORNER) {
    const at = (corner: number, number: number) => data[from + corner * CORNER + number] ?? 0;
    const corners = [0, 1, 2, 3].map(
      (c) => [at(c, 0) / 1024, at(c, 1) / 1024, at(c, 2) / 1024] as const,
    );
    const [a, b, c] = corners as [Corner, Corner, Corner];
    // The corners run counterclockwise as seen from outside: so the cross product looks out.
    const [p, q] = [minus(b, a), minus(c, b)];
    const normal = [
      p[1] * q[2] - p[2] * q[1],
      p[2] * q[0] - p[0] * q[2],
      p[0] * q[1] - p[1] * q[0],
    ].map((part) => Math.sign(part) + 0);
    quads.push({
      corners,
      places: [0, 1, 2, 3].map((n) => [at(n, 4) / 1024, at(n, 5) / 1024] as const),
      picture: at(0, 3),
      colour: [at(0, 6) & 255, (at(0, 6) >> 8) & 255, at(0, 7) & 255],
      alpha: (at(0, 7) >> 8) & 255,
      side: DIRECTIONS.indexOf(normal.join()),
    });
  }
  return quads;
}

type Corner = readonly [number, number, number];

function minus(a: Corner, b: Corner): [number, number, number] {
  return [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
}

/** The lowest and the highest corner of a quad. */
export function bounds({ corners }: Quad): readonly [Corner, Corner] {
  const axis = (n: 0 | 1 | 2) => corners.map((corner) => corner[n]);
  const low = ([0, 1, 2] as const).map((n) => Math.min(...axis(n)));
  const high = ([0, 1, 2] as const).map((n) => Math.max(...axis(n)));
  return [low as unknown as Corner, high as unknown as Corner];
}
