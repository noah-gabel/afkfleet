// How each kind of entity is drawn. **This is the one place that says so:** a plain box in its
// size and a colour for what it is, until a shape of its own takes a kind's place here (Plan.md
// P18.15 to P18.19). A block's shape is decided in `mesh/looks.ts`.
import type { Tone } from "./palette";

/** What an entity is to whoever looks at the map: each has a dot of its own look there. */
export type Sign = "player" | "hurts" | "creature" | "stand";

/**
 * Each dot's outline, for who can't tell the colours apart: a circle's radius, or a path's corners.
 * Both are in dot sizes from its middle.
 */
export const OUTLINES: Readonly<Record<Sign, number | readonly (readonly [number, number])[]>> = {
  player: 1.25,
  creature: 0.8,
  hurts: [
    [0, -1.4],
    [1.3, 1],
    [-1.3, 1],
  ],
  stand: [
    [-0.9, -0.9],
    [0.9, -0.9],
    [0.9, 0.9],
    [-0.9, 0.9],
  ],
};

/** What's drawn of an entity. */
export interface EntityShape {
  /** The only one so far. */
  readonly kind: "box";
  readonly tone: Extract<Tone, Sign | "thing">;
  /** Its dot on the map; what only lies around has none. */
  readonly sign: Sign | undefined;
  /** Whether its kind is written over it; its own name always is. */
  readonly labelled: boolean;
}

const shape = (sign: Sign | undefined, labelled: boolean): EntityShape => ({
  kind: "box",
  tone: sign ?? "thing",
  sign,
  labelled,
});
const PLAYER = shape("player", true);
const HURTS = shape("hurts", true);
const CREATURE = shape("creature", true);
const STAND = shape("stand", false);
const THING = shape(undefined, false);

/** Kinds that lie around, fly or hang there: many at once, and none of them anyone. */
const THINGS =
  /^minecraft:(?:item|experience_orb|.*arrow|.*_display|.*item_frame|painting|falling_block|tnt|marker|interaction|area_effect_cloud|.*fireball|snowball|egg|.*potion|ender_pearl|experience_bottle|firework_rocket|fishing_bobber|lightning_bolt|leash_knot|evoker_fangs|shulker_bullet|llama_spit|eye_of_ender|wind_charge|breeze_wind_charge|trident|wither_skull|.*_boat|.*_raft|.*minecart|end_crystal)$/;

/** Mobs that attack a player, some of them only when they're looked at or hit. */
const HURTING =
  /^minecraft:(?:zombie|.*_zombie|husk|drowned|zombie_villager|zombified_piglin|zoglin|skeleton|.*_skeleton|stray|bogged|parched|creeper|spider|cave_spider|enderman|endermite|silverfish|witch|slime|magma_cube|blaze|ghast|piglin|piglin_brute|hoglin|guardian|elder_guardian|shulker|phantom|pillager|vindicator|evoker|illusioner|ravager|vex|warden|breeze|creaking|wither|ender_dragon|giant)$/;

/**
 * How a kind is drawn. One that nobody can name is on the map as well: "nobody is near" would be a
 * guess otherwise.
 */
export function shapeOf(kind: string): EntityShape {
  if (kind === "minecraft:player") {
    return PLAYER;
  }
  // A mannequin looks like a player and is none.
  if (kind === "minecraft:armor_stand" || kind === "minecraft:mannequin") {
    return STAND;
  }
  if (THINGS.test(kind)) {
    return THING;
  }
  return HURTING.test(kind) ? HURTS : CREATURE;
}
