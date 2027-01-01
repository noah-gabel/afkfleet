// On the page of a bot that somebody tries a job on: what goes on, and that its own job goes on afterwards.
import { FlaskConicalIcon } from "lucide-react";
import { useShell } from "../shared/shell";
import { Button } from "../shared/ui";
import type { Bot } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { endTrial, shelvedOf, useShelf } from "./shelf";

export function TrialNote({ bot }: { bot: Bot }) {
  const { world } = useWorld();
  const { openScript } = useShell();
  const { trial } = useShelf();
  if (trial === null || trial.endedAt !== null || trial.bot !== bot.name) {
    return null;
  }
  const by = shelvedOf(trial.id)?.by ?? "An admin";
  return (
    <div
      data-name="trial-note"
      role="status"
      className="flex items-start gap-2.5 surface-card pad-card"
    >
      <FlaskConicalIcon aria-hidden className="mt-0.5 size-4 shrink-0 text-info" />
      <div className="flex min-w-0 flex-1 flex-col gap-2">
        <p>
          {by === world.me ? "You're" : `${by} is`} trying “{trial.made.name}” on {bot.name}. Its
          own job goes on afterwards.
        </p>
        {world.persona === "admin" ? (
          <div className="flex flex-wrap gap-2">
            <Button size="sm" variant="outline" onClick={() => endTrial(world.clock)}>
              Stop trying
            </Button>
            <Button size="sm" variant="ghost" onClick={() => openScript(`${trial.id}/try`)}>
              Open the log
            </Button>
          </div>
        ) : null}
      </div>
    </div>
  );
}
