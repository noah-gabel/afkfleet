// The machines the bots run on, as an admin's page shows them (D8-8): whether one can run Bedrock bots, what that
// costs it, and how the part is doing that carries them. What it costs was measured (ADR-0067).
import type { Bot, World } from "./types";

export interface Machine {
  name: string;
  isOnline: boolean;
  /** Since when it's online, or when it was seen last, on the world's clock. */
  since: number;
  /** The afkfleet it runs. */
  version: string;
  /** Whether the part is there that carries Bedrock bots. */
  hasBedrock: boolean;
}

/** In megabytes: what the first Bedrock bot takes, and each one more. */
export const FIRST_TAKES = 740;
export const EACH_TAKES = 15;
/** How long that part takes to be back after it fell over, in seconds. */
export const BACK_IN = "about half a minute";

/** One came back yesterday at 06:12, and one went today at 09:41. */
const MACHINES: readonly Machine[] = [
  {
    name: "machine-1",
    isOnline: true,
    since: 6.2 * 3_600 - 24 * 3_600,
    version: "0.4.1",
    hasBedrock: true,
  },
  {
    name: "machine-2",
    isOnline: false,
    since: 9 * 3_600 + 41 * 60,
    version: "0.4.1",
    hasBedrock: false,
  },
];

/** Every machine of the fleet. A new fleet has one. */
export const machinesOf = ({ bots, people }: World): readonly Machine[] =>
  people.length === 1 && bots.every(({ agent }) => agent === "machine-1")
    ? MACHINES.slice(0, 1)
    : MACHINES;

export const botsOn = ({ bots }: World, { name }: Machine): readonly Bot[] =>
  bots.filter((bot) => bot.agent === name);

/** What the part that carries Bedrock bots is doing on `machine`: how many it has, and how many it lost just now. */
export function carriedOn(world: World, machine: Machine): { now: number; lost: number } {
  const bedrock = botsOn(world, machine).filter(({ edition }) => edition === "bedrock");
  const lost = bedrock.filter(
    ({ name }) => world.bedrock?.ended[name]?.how === "translator",
  ).length;
  const now = bedrock.filter(
    ({ state }) => state === "online" || state === "starting" || state === "reconnecting",
  ).length;
  return { now: now - lost, lost };
}

/** The memory `many` Bedrock bots take, as somebody reads it. */
export const takes = (many: number): string => {
  const mb = many === 0 ? 0 : FIRST_TAKES + (many - 1) * EACH_TAKES;
  return `about ${mb} MB`;
};
