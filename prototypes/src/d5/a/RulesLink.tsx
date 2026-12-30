// On the screen of a server's preset: that it says what the lines of its chat are, and the way there.

import { plural } from "../../shared/format";
import { useShell } from "../../shared/shell";
import { Button } from "../../shared/ui";
import { setOf } from "../../shared/world/room";
import type { ServerId } from "../../shared/world/types";
import { useWorld } from "../../shared/world/world";
import { rulesScreen } from "./screen";

export function RulesLink({ server }: { server: ServerId }) {
  const { world } = useWorld();
  const { openServer } = useShell();
  const { rules, classes } = setOf(world, server);
  return (
    <div
      data-key="chat-rules"
      data-name="preset-chat"
      className="flex flex-wrap items-center justify-between gap-3 surface-quiet p-3"
    >
      <p>
        <span className="font-semibold">Chat:</span> {plural(rules.length, "rule")} for what a line
        is, and {plural(classes.length, "class", "classes")}.
      </p>
      <Button
        data-name="open-chat-rules"
        variant="outline"
        size="sm"
        onClick={() => openServer?.(rulesScreen(server))}
      >
        Chat rules
      </Button>
    </div>
  );
}
