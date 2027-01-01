// What a shared screen asks of the shell around it: a screen says "open the audit log" and never how to get
// there.
import { createContext, useCallback, useContext, useState } from "react";
import type { Persona } from "./world/types";

/** The screens beside the bots. */
export type Place = "accounts" | "servers" | "workshop" | "admin" | "profile" | "connection";
/** The parts of Admin. */
export type AdminPart = "people" | "machines" | "audit";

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
  /** Opens a script of the Workshop's, or one of Admin's machines, as a screen of its own. */
  openScript: (id: string) => void;
  openMachine: (name: string) => void;
  /**
   * Opens one of the screens under Servers, by its name there (d9/screens.ts). `instead`: in the place of
   * the one that's open, which is done with.
   */
  openServer: (screen: string, instead?: boolean) => void;
  /** "Add a bot". */
  openLink: () => void;
  /** Goes on with a bot that isn't set up yet. */
  openSetup: (bot: string) => void;
}

export const ShellContext = createContext<Shell>({
  openBot: () => {},
  openPlace: () => {},
  openScript: () => {},
  openMachine: () => {},
  openServer: () => {},
  openLink: () => {},
  openSetup: () => {},
});

/** The shell. */
export function useShell() {
  return useContext(ShellContext);
}

/** What a person set on a screen, as long as they can go back to it. */
export type Kept = Map<string, string>;

/** Where a screen keeps that; null where there's no going back. */
export const KeptContext = createContext<Kept | null>(null);

/** A value of a screen's that's still there when the person comes back to it. */
export function useKept(key: string, start: string): [string, (value: string) => void] {
  const kept = useContext(KeptContext);
  const [value, setValue] = useState(() => kept?.get(key) ?? start);
  const change = useCallback(
    (next: string) => {
      kept?.set(key, next);
      setValue(next);
    },
    [kept, key],
  );
  return [value, change];
}
