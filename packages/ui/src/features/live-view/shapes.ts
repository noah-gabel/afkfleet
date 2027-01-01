// How each kind of entity is drawn. **This is the one place that says so:** a plain box in its
// size and a colour for what it is, until a shape of its own takes a kind's place here (Plan.md
// P18.15 to P18.19). A block's shape is decided in `mesh/looks.ts`.
import type { Tone } from "./palette";

/** What's drawn of an entity. */
export interface EntityShape {
  /** The only one so far. */
  readonly kind: "box";
  readonly tone: Extract<Tone, "player" | "mob" | "thing">;
  /** Whether its kind is written over it; its own name always is. */
  readonly labelled: boolean;
}

const PLAYER: EntityShape = { kind: "box", tone: "player", labelled: true };
const MOB: EntityShape = { kind: "box", tone: "mob", labelled: true };
const THING: EntityShape = { kind: "box", tone: "thing", labelled: false };

/** Kinds that lie around, fly or hang there: many at once, and none of them anyone. */
const THINGS =
  /^minecraft:(?:item|experience_orb|.*arrow|.*_display|.*item_frame|painting|falling_block|tnt|marker|interaction|area_effect_cloud|.*fireball|snowball|egg|.*potion|ender_pearl|experience_bottle|firework_rocket|fishing_bobber|lightning_bolt|leash_knot|evoker_fangs|shulker_bullet|llama_spit|eye_of_ender|wind_charge|.*_boat|.*_raft|.*minecart|armor_stand|end_crystal)$/;

export function shapeOf(kind: string): EntityShape {
  if (kind === "minecraft:player") {
    return PLAYER;
  }
  return kind === "" || THINGS.test(kind) ? THING : MOB;
}
