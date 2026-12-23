// Start or Stop, whichever applies, the same control on a card and on the bot's page. While the bot is on
// its way the button says so, and a press turns it around at once.
import { PlayIcon, SquareIcon } from "lucide-react";
import { Become } from "../motion/Become";
import { Button } from "../ui";
import type { Bot } from "../world/types";
import { useWorld } from "../world/world";
import { isOn } from "./state";

export function PowerButton({ bot, size = "default" }: { bot: Bot; size?: "default" | "sm" }) {
  const { act } = useWorld();
  const on = isOn(bot);
  const busy = bot.state === "starting" || bot.state === "stopping";
  const Icon = on ? SquareIcon : PlayIcon;
  return (
    <Button
      data-name="power-button"
      variant={on ? "outline" : "default"}
      size={size}
      aria-label={`${on ? "Stop" : "Start"} ${bot.name}`}
      onClick={() => act({ type: on ? "stop" : "start", bot: bot.name })}
    >
      <Become as={busy ? bot.state : on ? "on" : "off"}>
        <Icon aria-hidden />
        {bot.state === "starting"
          ? "Starting…"
          : bot.state === "stopping"
            ? "Stopping…"
            : on
              ? "Stop"
              : "Start"}
      </Become>
    </Button>
  );
}
