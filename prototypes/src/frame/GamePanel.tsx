// D7: the person's own Minecraft, pretended. The prototype starts no game, so what the person would do in
// theirs is pressed here, outside the app, and really changes the made-up world. It's always there and as
// high, so nothing in the app moves when a game begins.
import { Gamepad2Icon } from "lucide-react";
import { cannotPlay, type GameStep } from "../shared/world/viewing";
import { useWorld } from "../shared/world/world";
import { BarButton } from "./BarButton";

const STEPS: readonly { what: GameStep; label: string }[] = [
  { what: "joins", label: "Your Minecraft joins" },
  { what: "walk", label: "Walk 40 blocks away" },
  { what: "walk-back", label: "Walk back onto its spot" },
  { what: "lobby", label: "Go to the lobby" },
  { what: "empty", label: "Take the berries out of its first slot" },
  { what: "die", label: "Die" },
  { what: "respawn", label: "Respawn" },
  { what: "leave", label: "Leave the game" },
  { what: "stall", label: "The connection stalls" },
];

export function GamePanel() {
  const { world, act } = useWorld();
  return (
    <section
      data-slot="pretended-game"
      aria-label="Your game, pretended"
      className="flex shrink-0 flex-wrap items-center gap-1.5 border-t border-frame-accent bg-frame px-3 py-1.5 text-xs text-frame-foreground"
    >
      <span className="mr-1 inline-flex items-center gap-1.5 font-semibold">
        <Gamepad2Icon aria-hidden className="size-3.5" />
        Your game, pretended:
      </span>
      {STEPS.map(({ what, label }) => {
        const why = cannotPlay(world, what);
        return (
          <BarButton
            key={what}
            title={why ?? "As if you did it in your own Minecraft"}
            disabled={why !== null}
            onClick={() => act({ type: "view", step: { do: "game", what } })}
          >
            {label}
          </BarButton>
        );
      })}
    </section>
  );
}
