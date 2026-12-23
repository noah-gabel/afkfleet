// Start or Stop, whichever applies, the same control on a card and on the bot's page.
import { PlayIcon, SquareIcon } from "lucide-react";
import { Button } from "../ui";
import type { Bot } from "../world/types";
import { useWorld } from "../world/world";
import { isOn } from "./state";

export function PowerButton({ bot, size = "default" }: { bot: Bot; size?: "default" | "sm" }) {
  const { act } = useWorld();
  const on = isOn(bot);
  // Not `disabled`: that would drop the keyboard's focus while the bot is on its way.
  const busy = bot.state === "starting" || bot.state === "stopping";
  const Icon = on ? SquareIcon : PlayIcon;
  return (
    <Button
      data-name="power-button"
      variant={on ? "outline" : "default"}
      size={size}
      aria-label={`${on ? "Stop" : "Start"} ${bot.name}`}
      aria-disabled={busy}
      onClick={() => {
        if (!busy) {
          act({ type: on ? "stop" : "start", bot: bot.name });
        }
      }}
      className={busy ? "opacity-60" : undefined}
    >
      <Icon aria-hidden />
      {bot.state === "starting"
        ? "Starting…"
        : bot.state === "stopping"
          ? "Stopping…"
          : on
            ? "Stop"
            : "Start"}
    </Button>
  );
}
