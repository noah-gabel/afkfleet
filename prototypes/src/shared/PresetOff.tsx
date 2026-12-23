// Why something isn't offered: the person has the server's preset switched off, which one click leads
// to, or the server has none, which nobody here can change.
import { useShell } from "./shell";
import { Button } from "./ui";
import { serverOf } from "./world/jobs";
import type { Bot } from "./world/types";

/** The preset is off for this person. `why`: "to sell and pay out". */
export function PresetOff({ why }: { why: string }) {
  const { openPlace } = useShell();
  return (
    <div data-name="preset-off" className="flex flex-wrap items-center gap-x-3 gap-y-2">
      <p className="min-w-0 flex-1 basis-48 text-muted-foreground">
        Switch on the HugoSMP preset under Servers {why}.
      </p>
      <Button variant="outline" size="sm" onClick={() => openPlace("servers")}>
        Open Servers
      </Button>
    </div>
  );
}

/** The bot's server has no preset. `what`: "Selling, payouts and the auction". */
export function NoPreset({ bot, what }: { bot: Bot; what: string }) {
  return (
    <p data-name="no-preset" className="text-muted-foreground">
      {what} need a preset, and {serverOf(bot.server).name} has none.
    </p>
  );
}
