// The app inside the window for D3: D1's structure, option E, with one of D3's three ways to say what a
// bot does in the places where D1 had its placeholder job.
import { Dock } from "../d1/e/Dock";
import type { ActivityOption } from "../frame/choices";
import { type Activity, ActivityContext } from "../shared/activity";
import { FirstRun } from "../shared/screens/FirstRun";
import { useWorld } from "../shared/world/world";
import { JOBS_ACTIVITY } from "./a/JobCards";
import { TEMPLATES_ACTIVITY } from "./b/TemplateCards";
import { ROUTINE_ACTIVITY } from "./c/Routine";

const ACTIVITIES: Record<ActivityOption, Activity> = {
  a: JOBS_ACTIVITY,
  b: TEMPLATES_ACTIVITY,
  c: ROUTINE_ACTIVITY,
};

export function D3App({ option }: { option: ActivityOption }) {
  const { world } = useWorld();
  return (
    <ActivityContext value={ACTIVITIES[option]}>
      {world.ready ? <Dock /> : <FirstRun />}
    </ActivityContext>
  );
}
