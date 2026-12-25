// Who sees what's in a preset (D9-9): one that ships or is shared shows to everyone who may see a bot that
// goes by it. Of any other, whoever doesn't manage the bot gets its name and nothing more.
import { useManages } from "../frame/rights";
import { goesBy } from "../shared/world/known";
import type { Bot } from "../shared/world/types";
import { useWorld } from "../shared/world/world";

/** Whether the person sees what's in the preset `bot` goes by. A deleted one isn't shared any more. */
export function useSeesInside(): (bot: Bot) => boolean {
  const manages = useManages();
  const { world } = useWorld();
  return (bot) => {
    const by = goesBy(world, bot);
    switch (by.what) {
      case "own":
        return by.preset.shared || by.preset.owner === world.me || manages(bot);
      case "deleted":
        return manages(bot);
      default:
        return true;
    }
  };
}

/** Why there's only a name. */
export const ONLY_THE_NAME = "Only people who manage this bot see what's in it.";
