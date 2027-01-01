// What a job somebody made did on a bot, step by step: for whoever may change the job, on the bot's page. Everybody
// else has the job's own line and its numbers, and the timeline.
import { EyeIcon, PencilLineIcon } from "lucide-react";
import { useState } from "react";
import type { JobSetup } from "../d3/own";
import { logOf } from "../d10/running";
import { Log } from "../d10/TryIt";
import { timeOfDay } from "../shared/format";
import { Sheet } from "../shared/Sheet";
import { useShell } from "../shared/shell";
import { Button } from "../shared/ui";
import { isLost } from "../shared/world/facts";
import type { Bot } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { Sees } from "./Sees";

export function JobLog({ bot, setup }: { bot: Bot; setup: JobSetup }) {
  const { world } = useWorld();
  const { openScript } = useShell();
  const [open, setOpen] = useState<"log" | "sees" | null>(null);
  if (world.persona !== "admin") {
    return null;
  }
  const log = open === "log" ? logOf(bot, setup, world.clock) : null;
  return (
    <>
      <Button data-name="job-log" variant="ghost" size="sm" onClick={() => setOpen("log")}>
        What it did
      </Button>
      {log !== null ? (
        <Sheet
          name="job-log-sheet"
          title={`What “${log.made.name}” did`}
          wide
          local
          onClose={() => setOpen(null)}
          footer={
            <>
              <Button variant="outline" onClick={() => setOpen("sees")}>
                <EyeIcon aria-hidden />
                What {bot.name} sees
              </Button>
              <Button className="flex-1" onClick={() => openScript(setup.job)}>
                <PencilLineIcon aria-hidden />
                Open the job
              </Button>
            </>
          }
        >
          <p className="text-note text-muted-foreground">
            {isLost(world)
              ? "As far as it was known when the connection dropped."
              : bot.state === "online"
                ? `On ${bot.name}, since ${timeOfDay(log.since)}. The newest stands last.`
                : `${bot.name} isn't online, so nothing new comes.`}
          </p>
          <Log moments={log.moments} tall />
        </Sheet>
      ) : null}
      {open === "sees" ? <Sees bot={bot.name} onClose={() => setOpen("log")} /> : null}
    </>
  );
}
