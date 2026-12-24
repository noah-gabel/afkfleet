// The app inside the window for D9: D1's structure and D3's option A, both as they were decided, with one
// of the three ways a preset can be. Which one is in the world, since it decides what an admin can change.
import { Dock } from "../d1/e/Dock";
import { JOBS_ACTIVITY } from "../d3/a/JobCards";
import { type Activity, ActivityContext } from "../shared/activity";
import { FirstRun } from "../shared/screens/FirstRun";
import { useWorld } from "../shared/world/world";
import { MisfitAlert, MisfitFix, NoneYet, PresetLine } from "./BotParts";
import { DetailsScreen } from "./Details";
import { Introduce } from "./Introduce";
import { JobScreen } from "./JobScreen";
import { PresetScreen } from "./PresetScreen";
import { ServersList } from "./ServersList";
import { readScreen } from "./screens";

/** Servers, or one of the screens under it. The details are an admin's alone. */
function ServersScreen({ screen }: { screen: string | null }) {
  const { world } = useWorld();
  const at = readScreen(screen);
  const admin = world.persona === "admin";
  switch (at.at) {
    case "preset":
      return <PresetScreen server={at.server} />;
    case "details":
      return admin ? (
        <DetailsScreen key={at.server} server={at.server} focus={at.focus} />
      ) : (
        <PresetScreen server={at.server} />
      );
    case "job":
      return admin ? (
        <JobScreen server={at.server} group={at.group} />
      ) : (
        <PresetScreen server={at.server} />
      );
    default:
      return <ServersList />;
  }
}

const PRESETS_ACTIVITY: Activity = {
  ...JOBS_ACTIVITY,
  presets: {
    Screen: ServersScreen,
    Line: PresetLine,
    Misfit: MisfitAlert,
    Fix: MisfitFix,
    NoneYet,
    Introduce,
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
