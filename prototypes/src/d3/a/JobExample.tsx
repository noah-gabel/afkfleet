// Option A in the Workshop: a script says what the app shows of it, and becomes a job that looks like
// every other one, since every job is drawn from what it says (D3-4).
import { PlusIcon } from "lucide-react";
import { Switch } from "../../shared/ui";
import { Declared } from "../shared/Declared";
import { Counters } from "../shared/Doing";
import { NumberField } from "../shared/fields";
import { PictureSlot } from "./JobSlot";

export function JobExample() {
  return (
    <Declared
      declaration={{
        name: "Collect stars",
        about: "Clicks the star vendor every hour.",
        more: { label: "Picture", value: "Star shard" },
        settings: [
          { label: "The block", kind: "a spot", starts: "where it looks" },
          { label: "Every", kind: "a duration", starts: "60 minutes" },
        ],
        offers: { tasks: ["Eat"], actions: [] },
        counters: ["Stars today"],
      }}
    >
      <p className="text-note text-muted-foreground">Under “Change job”, after the six:</p>
      <div className="flex items-center gap-3 surface-card pad-card">
        <PictureSlot item="Star shard" />
        <span className="flex min-w-0 flex-col gap-0.5">
          <span className="font-semibold">Collect stars</span>
          <span className="text-muted-foreground">Clicks the star vendor every hour.</span>
          <span className="text-note text-muted-foreground">Custom job by alex</span>
        </span>
      </div>
      <p className="text-note text-muted-foreground">
        Its settings, from the app's ten controls. The block is filled in already:
      </p>
      <div className="flex flex-col gap-3 surface-nest p-3">
        <NumberField label="Every" unit="minutes" value={60} min={1} max={720} onChange={noop} />
      </div>
      <p className="text-note text-muted-foreground">On the bot's page, while it runs:</p>
      <div className="flex flex-col gap-2 surface-nest p-3">
        <span className="font-semibold">Job: Collect stars</span>
        <span>Next in 42:10</span>
        <Counters all={[{ label: "Stars today", value: "96" }]} />
      </div>
      <div className="flex items-center gap-3 surface-nest p-3">
        <Switch label="Eat" on onChange={noop} />
        <span className="font-semibold">Eat</span>
      </div>
      <p className="flex items-start gap-1.5 text-note text-muted-foreground">
        <PlusIcon aria-hidden className="mt-0.5 size-3.5 shrink-0" />
        It names no payout and no quick action, so neither is there.
      </p>
    </Declared>
  );
}

const noop = () => {};
