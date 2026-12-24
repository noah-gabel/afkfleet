// Why something isn't offered: the person has the server's preset switched off, which one click leads
// to, or the server has none. What can be done about that is D9's to say.
import { useActivity } from "./activity";
import { useShell } from "./shell";
import { Button } from "./ui";
import { serverOf } from "./world/jobs";
import type { Bot } from "./world/types";

/** The preset of `bot`'s server is off for this person. `why`: "to sell and pay out". */
export function PresetOff({ bot, why }: { bot: Bot; why: string }) {
  const { openPlace, openServer } = useShell();
  const hasScreen = useActivity()?.presets !== undefined && openServer !== undefined;
  const { name } = serverOf(bot.server);
  return (
    <div data-name="preset-off" className="flex flex-wrap items-center gap-x-3 gap-y-2">
      <p className="min-w-0 flex-1 basis-48 text-muted-foreground">
        Switch on the {name} preset {hasScreen ? null : "under Servers "}
        {why}.
      </p>
      <Button
        variant="outline"
        size="sm"
        onClick={() => (hasScreen ? openServer(bot.server) : openPlace("servers"))}
      >
        {hasScreen ? "See the preset" : "Open Servers"}
      </Button>
    </div>
  );
}

/** The bot's server has no preset. `what`: "Selling, payouts and the auction". */
export function NoPreset({ bot, what }: { bot: Bot; what: string }) {
  const presets = useActivity()?.presets;
  const words = (
    <p data-name="no-preset" className="text-muted-foreground">
      {what} need a preset, and {serverOf(bot.server).name} has none.
    </p>
  );
  return presets === undefined ? (
    words
  ) : (
    <div className="flex flex-col items-start gap-2">
      {words}
      <presets.NoneYet server={bot.server} />
    </div>
  );
}
