// Option C in the Workshop: a script declares its sentence, and becomes a line like every other one, with
// the same blanks, state and "Do it now".
import { SparklesIcon } from "lucide-react";
import { Button, Switch } from "../../shared/ui";
import { Declared } from "../shared/Declared";
import { newLine } from "./lines";
import { StillSentence } from "./Sentence";

export function RoutineExample() {
  const line = newLine("vendor", "example");
  return (
    <Declared
      declaration={{
        name: "Collect stars",
        about: "Clicks the star vendor, which has 12 stars an hour for you.",
        more: { label: "Sentence", value: "Collect stars at the vendor every [every]" },
        settings: [{ label: "every", kind: "minutes, at least 1", starts: "60" }],
        counters: ["stars today"],
      }}
    >
      <p className="text-[0.8rem] text-muted-foreground">Under “Add something it also does”:</p>
      <div className="flex flex-col gap-0.5 rounded-lg border bg-card p-3">
        <StillSentence line={line} />
        <span className="text-[0.8rem] text-muted-foreground">
          Clicks the star vendor, which has 12 stars an hour for you.
        </span>
      </div>
      <p className="text-[0.8rem] text-muted-foreground">In the bot's list, while it runs:</p>
      <div className="flex flex-col gap-1.5 rounded-lg border p-2.5">
        <div className="flex items-start gap-2.5">
          <SparklesIcon aria-hidden className="mt-1.5 size-4 shrink-0 text-muted-foreground" />
          <div className="min-w-0 flex-1">
            <StillSentence line={line} />
            <p className="text-[0.8rem] text-muted-foreground">next in 42:10 · 96 stars today</p>
          </div>
          <Switch label="Collect stars" on onChange={() => {}} />
        </div>
        <span className="pl-6.5">
          <Button variant="outline" size="sm">
            Do it now
          </Button>
        </span>
      </div>
    </Declared>
  );
}
