// Whether a bot's edition says something (D4): always, as in every other topic, or only where the fleet has
// both of them. This fleet is all Java, so then nothing is shown anywhere.
import { usePageSwitches } from "../../frame/page";
import { useWorld } from "../world/world";

export function useShowsEdition(): boolean {
  const { world } = useWorld();
  const isAlways = usePageSwitches()?.editions !== "both";
  return isAlways || new Set(world.bots.map((bot) => bot.edition)).size > 1;
}
