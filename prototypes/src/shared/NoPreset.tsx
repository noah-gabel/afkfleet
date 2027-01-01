// Why something isn't offered: the bot goes by no preset. What can be done about that is D9's to say.
import { useActivity } from "./activity";
import { serverNameOf } from "./world/jobs";
import type { Bot } from "./world/types";

/** The bot goes by no preset. `what`: "Selling, payouts and the auction". */
export function NoPreset({ bot, what }: { bot: Bot; what: string }) {
  const { presets } = useActivity();
  return (
    <div className="flex flex-col items-start gap-2">
      <p data-name="no-preset" className="text-muted-foreground">
        {what} need a preset, and {serverNameOf(bot)} has none.
      </p>
      <presets.NoneYet bot={bot} />
    </div>
  );
}
