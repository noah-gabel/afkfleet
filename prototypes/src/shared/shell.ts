// What a shared screen asks of the option around it. Each option's shell decides where a bot, a
// place and the linking live, so a screen says "open the audit log" and never how to get there.
import { createContext, useContext } from "react";
import type { Persona } from "./world/types";

/** The screens beside the bots. */
export type Place = "accounts" | "servers" | "workshop" | "admin" | "profile" | "connection";
/** The parts of Admin. */
export type AdminPart = "people" | "agents" | "audit";

export const PLACE_NAMES: Record<Place, string> = {
  accounts: "Accounts",
  servers: "Servers",
  workshop: "Workshop",
  admin: "Admin",
  profile: "Profile",
  connection: "Connection",
};

const EVERYONE: readonly Place[] = ["accounts", "servers"];
const OWN: readonly Place[] = ["profile", "connection"];

/** The places `persona` may see. Only the admin, who also writes scripts, has the middle two. */
export function placesOf(persona: Persona): readonly Place[] {
  return persona === "admin" ? [...EVERYONE, "workshop", "admin", ...OWN] : [...EVERYONE, ...OWN];
}

export interface Shell {
  openBot: (name: string) => void;
  openPlace: (place: Place, part?: AdminPart) => void;
  /** Starts linking an account. */
  openLink: () => void;
}

export const ShellContext = createContext<Shell>({
  openBot: () => {},
  openPlace: () => {},
  openLink: () => {},
});

/** The option's shell. */
export function useShell() {
  return useContext(ShellContext);
}
