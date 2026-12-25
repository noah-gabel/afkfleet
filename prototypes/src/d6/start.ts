// The fake fleet D6 starts with. A new friend stands before the door, as a Member whose accounts an admin
// approves, or as the Owner, whose accounts nobody has to. The two others are in the app already, with D9's
// bots, and have never told it about their Minecraft. Each option starts from the same state, so the three
// can be compared.
import { startPresets } from "../d9/start";
import type { NewRole } from "../frame/choices";
import { freshSetup, type Role } from "../shared/world/setup";
import type { Persona, World } from "../shared/world/types";

/** Nothing happens by itself in the middle of the task somebody tries: no kick, no restart. */
const QUIET_FOR = 20 * 60;

const roleOf = (persona: Persona, newRole: NewRole): Role =>
  persona === "admin" ? "Admin" : persona === "new" && newRole === "owner" ? "Owner" : "Member";

/** The world `persona` starts D6 in. */
export function startSetup(persona: Persona, newRole: NewRole): World {
  const world = startPresets(persona);
  const role = roleOf(persona, newRole);
  const isOwner = role === "Owner";
  return {
    ...world,
    // An Owner has an admin's places; the fleet is theirs, and nobody else is in it yet.
    persona: isOwner ? "admin" : persona,
    ...(isOwner
      ? {
          people: [{ name: world.me, role: "Owner", bots: "No bot yet", seenAt: null }],
          approvals: [],
          invites: [],
        }
      : {}),
    life: { ...world.life, kickAt: QUIET_FOR, restartAt: QUIET_FOR },
    setup: freshSetup(role, persona !== "new"),
  };
}
