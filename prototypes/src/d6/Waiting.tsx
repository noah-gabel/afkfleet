// The person's own game on its way: what's shown while it's waited for, and what came of it. The sheet
// "Your Minecraft" and a bot's page say it in the same words.
import { botsVersion } from "../shared/world/jobs";
import { type GameRun, isDirect } from "../shared/world/setup";
import { useWorld } from "../shared/world/world";
import { EntryValues, OpenLauncher } from "./ServerEntry";
import { byHandLine, launchersAt } from "./words";

/** What the button and the sheet say while the game is on its way. */
export const phaseWords = ({ state, launcher }: GameRun, version: string): string =>
  state === "starting"
    ? `Starting ${launchersAt(version)[launcher].short}…`
    : "Waiting for your Minecraft…";

/** What the person does meanwhile, and how long that may take. */
export function Meanwhile({ game }: { game: GameRun }) {
  const { world } = useWorld();
  const direct = isDirect(game.launcher);
  return (
    <div data-name="meanwhile" className="flex flex-col items-start gap-2">
      <p>
        {direct
          ? "The game takes a minute to start. If it shows a welcome first, press Continue."
          : byHandLine(botsVersion(world))}
      </p>
      <OpenLauncher launcher={game.launcher} version={botsVersion(world)} />
      {direct ? null : (
        <div className="w-full">
          <EntryValues />
        </div>
      )}
      <p className="text-note text-muted-foreground">
        <span className="font-mono">{minutes(world.clock - game.since)}</span> of 3:00, then
        afkfleet stops waiting.
      </p>
    </div>
  );
}

/** Seconds as `1:05`. */
function minutes(seconds: number): string {
  const whole = Math.max(0, Math.min(180, Math.floor(seconds)));
  return `${Math.floor(whole / 60)}:${String(whole % 60).padStart(2, "0")}`;
}
