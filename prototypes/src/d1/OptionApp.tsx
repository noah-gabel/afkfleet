// The app inside the window: the first run while it isn't over, then the chosen option of D1.
import type { OptionId } from "../frame/choices";
import { FirstRun } from "../shared/screens/FirstRun";
import { useWorld } from "../shared/world/world";
import { BotsHome } from "./a/BotsHome";
import { BotRail } from "./b/BotRail";
import { ServerBoard } from "./c/ServerBoard";
import { BotsList } from "./d/BotsList";
import { Dock } from "./e/Dock";

export function OptionApp({ option }: { option: OptionId }) {
  const { world } = useWorld();
  if (!world.ready) {
    return <FirstRun />;
  }
  switch (option) {
    case "a":
      return <BotsHome />;
    case "b":
      return <BotRail />;
    case "c":
      return <ServerBoard />;
    case "d":
      return <BotsList />;
    case "e":
      return <Dock />;
  }
}
