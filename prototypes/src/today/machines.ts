// The fleet's machines as they are now: the world's own, with what an admin did to them, and the ones that joined.
import { type Machine, machinesOf } from "../shared/world/machines";
import { useWorld } from "../shared/world/world";
import { type Now, useNow } from "./now";

/** `off`: for good, and its bots still belong to it. `released`: it has none any more. */
export type MachineState = "online" | "offline" | "off" | "released" | "expired";

export interface NowMachine extends Machine {
  state: MachineState;
  /** Who added it, and when. */
  by: string;
  addedOn: string;
  /** How many bots have room on it. */
  room: number;
  /** When its certificate ends; `soon`: in how many days, once that's near. */
  until: string;
  soon: number | null;
}

/** From so many days before its end on, a certificate that didn't renew is worth a word. */
const SOON = 9;

export function machinesNow(world: Parameters<typeof machinesOf>[0], now: Now): NowMachine[] {
  if (now.hasNoMachine) {
    return [];
  }
  const joined: readonly Machine[] = now.joined.map(({ name, since }) => ({
    name,
    since,
    isOnline: true,
    version: now.version,
    hasBedrock: false,
  }));
  return [...machinesOf(world), ...joined].map((machine) => {
    const isNew = joined.includes(machine);
    const state = now.machines[machine.name] ?? (machine.isOnline ? "online" : "offline");
    const isOld = state === "expired";
    const soon = now.endsSoon === machine.name ? SOON : null;
    return {
      ...machine,
      state,
      isOnline: state === "online",
      by: isNew ? world.me : "sam",
      addedOn: isNew ? "23 December" : machine.name === "machine-1" ? "18 December" : "20 December",
      room: 20,
      until: isNew
        ? "21 February"
        : isOld
          ? "23 December"
          : soon === null
            ? "16 February"
            : "1 January",
      soon,
    };
  });
}

export function useMachines(): NowMachine[] {
  const { world } = useWorld();
  return machinesNow(world, useNow());
}

/** What's the matter with it, in the list's one line; null if nothing is. */
export const newsOf = ({ state, soon }: NowMachine): string | null =>
  state === "online" && soon !== null ? `Its certificate ends in ${soon} days` : null;
