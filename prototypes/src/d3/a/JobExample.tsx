// Option A in the Workshop: a script becomes a "custom job", which has the same plain form and the same
// plain running view as every other one, since nobody drew a setup for it.
import { SparklesIcon } from "lucide-react";
import { Button } from "../../shared/ui";
import { Declared } from "../shared/Declared";
import { Counters } from "../shared/Doing";
import { NumberField } from "../shared/fields";

export function JobExample() {
  return (
    <Declared
      declaration={{
        name: "Collect stars",
        about: "Clicks the star vendor every hour.",
        settings: [
          { label: "Vendor's spot", kind: "a position", starts: "not set" },
          { label: "Every", kind: "minutes", starts: "60" },
        ],
        counters: ["Stars today"],
      }}
    >
      <p className="text-[0.8rem] text-muted-foreground">Under “Change job”, after the six:</p>
      <div className="flex items-center gap-3 rounded-lg border bg-card p-2.5">
        <span className="inline-flex h-14 w-20 shrink-0 items-center justify-center rounded-lg border bg-secondary">
          <SparklesIcon aria-hidden className="size-5 text-muted-foreground" />
        </span>
        <span className="flex min-w-0 flex-col gap-0.5">
          <span className="font-semibold">Collect stars</span>
          <span className="text-muted-foreground">Clicks the star vendor every hour.</span>
          <span className="text-[0.8rem] text-muted-foreground">Custom job by alex</span>
        </span>
      </div>
      <p className="text-[0.8rem] text-muted-foreground">Its setup is one step for all settings:</p>
      <div className="flex flex-col gap-3 rounded-lg border p-3">
        <div className="flex flex-col items-start gap-1">
          <span className="text-[0.8rem] font-semibold">Vendor's spot</span>
          <Button size="sm">Use current position</Button>
        </div>
        <NumberField
          label="Every"
          unit="minutes"
          value={60}
          min={1}
          max={720}
          onChange={() => {}}
        />
      </div>
      <p className="text-[0.8rem] text-muted-foreground">On the bot's page, while it runs:</p>
      <div className="flex flex-col gap-2 rounded-lg border p-3">
        <span className="font-semibold">Job: Collect stars</span>
        <span>Next in 42:10</span>
        <Counters all={[{ label: "Stars today", value: "96" }]} />
      </div>
    </Declared>
  );
}
