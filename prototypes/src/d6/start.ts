// The fake fleet D6 starts with. A new friend stands before the door, as a Member or an Admin whose accounts
// somebody above them approves, or as the Owner, whose accounts nobody has to. The two others are in the app
// already, with D9's bots, and have never told it about their Minecraft. Each option starts from the same
// state, so they can be compared.
import { startPresets } from "../d9/start";
import type { NewRole, SetupOption } from "../frame/choices";
import { FLEET_LIMIT, freshSetup, type Role, type SetupWorld } from "../shared/world/setup";
import type { Persona, World } from "../shared/world/types";

/** Nothing happens by itself in the middle of the task somebody tries: no kick, no restart. */
const QUIET_FOR = 20 * 60;

const NEW: Readonly<Record<NewRole, Role>> = { member: "Member", admin: "Admin", owner: "Owner" };

const roleOf = (persona: Persona, newRole: NewRole): Role =>
  persona === "admin" ? "Admin" : persona === "new" ? NEW[newRole] : "Member";

/** The fleet's other Members, for whoever is an admin there: the last of them is at their limit. */
function membersOf({ people, me }: World): SetupWorld["others"] {
  const members = people.filter(({ name, role }) => role === "Member" && name !== me);
  return Object.fromEntries(
    members.map(({ name }, at) => [
      name,
      { accounts: at === members.length - 1 ? FLEET_LIMIT : 1, limit: FLEET_LIMIT },
    ]),
  );
}

/** The world `persona` starts D6 in. */
export function startSetup(persona: Persona, newRole: NewRole, option: SetupOption): World {
  const world = startPresets(persona);
  const role = roleOf(persona, newRole);
  const isNew = persona === "new";
  // Whoever is new has an admin's places if they're one; the Owner's fleet has nobody else in it yet.
  const people =
    !isNew || role === "Member"
      ? {}
      : role === "Owner"
        ? {
            people: [{ name: world.me, role, bots: "No bot yet", seenAt: null }],
            approvals: [],
            invites: [],
          }
        : {
            people: world.people.map((one) => (one.name === world.me ? { ...one, role } : one)),
            approvals: [],
          };
  const next = { ...world, ...people };
  const others = membersOf(next);
  return {
    ...next,
    persona: isNew && role !== "Member" ? "admin" : persona,
    // What stands about them has to agree with how many they have.
    people: next.people.map((one) =>
      others[one.name]?.accounts === FLEET_LIMIT
        ? { ...one, bots: `Owns ${FLEET_LIMIT} bots` }
        : one,
    ),
    life: { ...world.life, kickAt: QUIET_FOR, restartAt: QUIET_FOR },
    setup: { ...freshSetup(role, !isNew, option), others },
  };
}
