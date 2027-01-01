// Whose names stand in a picture, and where: twelve at most, players first, and none over another
// (the design track's D7).
import type { SceneEntity } from "./core/protocol";
import { shapeOf } from "./shapes";

/** The most names in one picture. */
export const MOST_NAMES = 12;

/** Whether an entity is called anything: by its own name, or by its kind's where that says much. */
export const isCalled = ({ name, kind }: SceneEntity): boolean =>
  name !== "" || shapeOf(kind).labelled;

/**
 * Who stands first where there isn't room for all: players, then whoever is nearer. A hundred signs
 * somebody put up would hide a person otherwise.
 */
export function firstOf(
  entities: readonly SceneEntity[],
  from: { readonly x: number; readonly y: number; readonly z: number },
): SceneEntity[] {
  const far = (one: SceneEntity) => Math.hypot(one.x - from.x, one.y - from.y, one.z - from.z);
  const rank = (one: SceneEntity) => (shapeOf(one.kind).sign === "player" ? 0 : 1);
  return entities
    .map((one) => ({ one, rank: rank(one), far: far(one) }))
    .sort((a, b) => a.rank - b.rank || a.far - b.far)
    .map(({ one }) => one);
}

/** What something takes of a picture, in CSS pixels. */
export interface Box {
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
}

const overlap = (a: Box, b: Box) =>
  a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height;

/** The first of these places where a name lies on none that's there already. */
export function roomFor(places: Iterable<Box>, taken: readonly Box[]): Box | undefined {
  for (const place of places) {
    if (!taken.some((other) => overlap(other, place))) {
      return place;
    }
  }
  return undefined;
}
