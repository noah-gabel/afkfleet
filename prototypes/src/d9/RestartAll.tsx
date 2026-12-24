// Restarts the bots that still run with an older version, so they take the newest at once.
import { RotateCwIcon } from "lucide-react";
import { Button } from "../shared/ui";
import { useWorld } from "../shared/world/world";

export function RestartAll({
  names,
  main = false,
}: {
  names: readonly string[];
  /** It's the one thing to do here. */
  main?: boolean;
}) {
  const { act } = useWorld();
  const [only, ...others] = names;
  return only === undefined ? null : (
    <Button
      data-name="restart"
      variant={main ? "default" : "outline"}
      size={main ? "default" : "sm"}
      onClick={() => {
        for (const bot of names) {
          act({ type: "restart", bot });
        }
      }}
    >
      <RotateCwIcon aria-hidden />
      Restart {others.length === 0 ? only : `${names.length} bots`}
    </Button>
  );
}
