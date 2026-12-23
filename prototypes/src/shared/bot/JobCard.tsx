// What the bot does. "Job" is a working name, and the list to change it from is a placeholder: both
// are D3's to decide.
import { useState } from "react";
import { Sheet } from "../Sheet";
import { Button, ChoiceCard, Panel } from "../ui";
import { JOBS, jobLine, jobOf } from "../world/jobs";
import type { Bot } from "../world/types";
import { useWorld } from "../world/world";
import { Problem } from "./Problem";

export function JobCard({ bot }: { bot: Bot }) {
  const { world, act } = useWorld();
  const [choosing, setChoosing] = useState(false);
  const job = jobOf(bot.job);
  return (
    <Panel
      name="job-card"
      title={`Job: ${job.name}`}
      aside={
        <Button
          data-name="change-job"
          variant="outline"
          size="sm"
          onClick={() => setChoosing(true)}
        >
          Change job
        </Button>
      }
    >
      <div className="flex flex-col gap-3">
        <p data-name="status-line">{jobLine(bot, world.clock)}</p>
        <dl className="flex flex-wrap gap-x-6 gap-y-2">
          {job.counters(bot, world.clock).map((counter) => (
            <div key={counter.label} data-name="counter">
              <dt className="text-[0.8rem] text-muted-foreground">{counter.label}</dt>
              <dd className="font-mono font-semibold">{counter.value}</dd>
            </div>
          ))}
        </dl>
        <Problem bot={bot} />
      </div>
      {choosing ? (
        <Sheet
          name="job-choices"
          title="Change job"
          mark="Placeholder until D3"
          onClose={() => setChoosing(false)}
        >
          <p className="text-muted-foreground">What should {bot.name} do?</p>
          <ul className="flex flex-col gap-2">
            {JOBS.map((one) => (
              <li key={one.id}>
                <ChoiceCard
                  title={one.name}
                  about={one.about}
                  chosen={one.id === bot.job}
                  onChoose={() => {
                    act({ type: "job", bot: bot.name, job: one.id });
                    setChoosing(false);
                  }}
                />
              </li>
            ))}
          </ul>
        </Sheet>
      ) : null}
    </Panel>
  );
}
