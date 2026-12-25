// The app inside the window for D9: D1's structure and D3's option A, both as they were decided, with server
// presets as they were decided (D9-1 to D9-5): what ships applies by itself, and people make their own.
import { Dock } from "../d1/e/Dock";
import { JOBS_ACTIVITY } from "../d3/a/JobCards";
import { type Activity, ActivityContext } from "../shared/activity";
import { FirstRun } from "../shared/screens/FirstRun";
import { useWorld } from "../shared/world/world";
import { Types } from "./Account";
import { HeldJob, NoneYet, PutItRight, UnsurePayout } from "./BotParts";
import { Maker } from "./Maker";
import { OwnScreen } from "./OwnScreen";
import { PresetLine, PresetNews } from "./PresetLine";
import { ServersList } from "./ServersList";
import { ShippedScreen } from "./ShippedScreen";
import { readScreen } from "./screens";
import { goByOwn, presetsOf } from "./words";

/** Servers, or one of the screens under it. */
function ServersScreen({ screen }: { screen: string | null }) {
  const { world } = useWorld();
  const at = readScreen(screen);
  const preset =
    at.at === "own" || at.at === "edit"
      ? presetsOf(world).own.find((one) => one.id === at.id)
      : undefined;
  const isMine = preset?.owner === world.me;
  switch (at.at) {
    case "shipped":
      return <ShippedScreen key={at.server} server={at.server} focus={at.focus} />;
    case "new":
      return <Maker key={`new ${at.server}`} from={{ what: "new", server: at.server }} />;
    case "copy":
      return <Maker key={`copy ${at.server}`} from={{ what: "copy", server: at.server }} />;
    case "edit":
      return preset !== undefined && isMine ? (
        <Maker key={at.id} from={{ what: "edit", id: at.id, focus: at.focus }} />
      ) : (
        <ServersList />
      );
    case "own": {
      // One that isn't shared shows to its owner, and to who may see a bot that goes by it.
      const shows =
        preset !== undefined && (isMine || preset.shared || goByOwn(world, preset.id).length > 0);
      return shows ? <OwnScreen key={preset.id} preset={preset} /> : <ServersList />;
    }
    default:
      return <ServersList />;
  }
}

const PRESETS_ACTIVITY: Activity = {
  ...JOBS_ACTIVITY,
  presets: {
    Screen: ServersScreen,
    Line: PresetLine,
    News: PresetNews,
    Held: HeldJob,
    Unsure: UnsurePayout,
    Types,
    Fix: PutItRight,
    NoneYet,
  },
};

export function D9App() {
  const { world } = useWorld();
  return (
    <ActivityContext value={PRESETS_ACTIVITY}>
      {world.ready ? <Dock /> : <FirstRun />}
    </ActivityContext>
  );
}
