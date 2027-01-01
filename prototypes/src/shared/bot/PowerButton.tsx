// Start or Stop, whichever applies, the same control on a card and on the bot's page. While the bot is on
// its way the button is quiet and only says what's happening; a press still turns it around at once. In D6
// somebody may be playing as the bot: then Stop would end their game, and that's asked first. D7 has Restart
// beside it, which ends a game as well.
import { PlayIcon, RotateCwIcon, SquareIcon } from "lucide-react";
import { useAppWindow } from "../../frame/window";
import { NEXT_TRY, readNow, setNow } from "../../today/now";
import { useRefusedMeanwhile } from "../locked";
import { Become } from "../motion/Become";
import { Button } from "../ui";
import { isLost } from "../world/facts";
import type { Bot } from "../world/types";
import { useWorld } from "../world/world";
import { isOn, isOnline } from "./state";

/** D7: it leaves its server and joins again. While somebody plays, that's asked about first too. */
export function RestartButton({
  bot,
  asks,
}: {
  bot: Bot;
  asks: { isOpen: boolean; toggle: () => void };
}) {
  const { world, act } = useWorld();
  const { note } = useAppWindow();
  const refused = useRefusedMeanwhile(bot, "restart");
  const isPlayed = bot.state === "taken";
  return (
    <Button
      data-name="restart-button"
      variant="outline"
      size="icon"
      aria-label={`Restart ${bot.name}`}
      title={refused ?? "Restart: it leaves its server and joins again"}
      aria-disabled={refused !== null || undefined}
      aria-expanded={isPlayed && refused === null ? asks.isOpen : undefined}
      disabled={isLost(world) || !isOnline(bot)}
      onClick={() =>
        refused !== null
          ? note(refused)
          : isPlayed
            ? asks.toggle()
            : act({ type: "restart", bot: bot.name })
      }
    >
      <RotateCwIcon aria-hidden />
    </Button>
  );
}

export function PowerButton({
  bot,
  size = "default",
  quiet = false,
  asks,
}: {
  bot: Bot;
  size?: "default" | "sm";
  /** Start isn't the one thing to do here. */
  quiet?: boolean;
  /** Where Stop is asked about while somebody plays as the bot, and whether that's open. Only in D6. */
  asks?: { isOpen: boolean; toggle: () => void };
}) {
  const { world, act } = useWorld();
  const { note } = useAppWindow();
  const refused = useRefusedMeanwhile(bot, "stop");
  const on = isOn(bot);
  const busy =
    bot.state === "starting" ? "Starting…" : bot.state === "stopping" ? "Stopping…" : null;
  const Icon = on ? SquareIcon : PlayIcon;
  const does = on ? "Stop" : "Start";
  const isPlayed = asks !== undefined && bot.state === "taken";
  /** What the fleet answers: as a rule it just happens. */
  const press = () => {
    const { nextPress } = readNow();
    setNow({ nextPress: null });
    if (nextPress === "fast") {
      note(`That was pressed too often. You can press it again in ${NEXT_TRY} s.`);
    } else if (nextPress === "machine" && !on) {
      act({
        type: "bot-is",
        bot: bot.name,
        change: { state: "waiting", hitch: "machine-silent", since: world.clock },
        phrase: `started ${bot.name}`,
      });
    } else {
      act({ type: on ? "stop" : "start", bot: bot.name });
    }
  };
  return (
    <Button
      data-name="power-button"
      variant={on || quiet || busy !== null ? "outline" : "default"}
      size={size}
      className={busy === null ? undefined : "text-muted-foreground"}
      // It begins with the words that are seen.
      aria-label={busy === null ? `${does} ${bot.name}` : `${busy} ${does} ${bot.name} instead`}
      aria-disabled={refused !== null || undefined}
      title={refused ?? undefined}
      aria-expanded={isPlayed && refused === null ? asks.isOpen : undefined}
      disabled={isLost(world)}
      onClick={() => (refused !== null ? note(refused) : isPlayed ? asks.toggle() : press())}
    >
      <Become as={busy ?? does}>
        {busy === null ? <Icon aria-hidden /> : null}
        {busy ?? does}
      </Become>
    </Button>
  );
}
