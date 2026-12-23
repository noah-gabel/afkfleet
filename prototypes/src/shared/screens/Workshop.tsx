// The Workshop: the scripts and custom jobs, for who writes them. Opening one only reads it; the
// editor is the app's of today and isn't rebuilt here. The scripts' text is made up.
import { ChevronRightIcon, CodeXmlIcon, EyeIcon, WorkflowIcon } from "lucide-react";
import { useState } from "react";
import { NOT_HERE, useAppWindow } from "../../frame/window";
import { useActivity } from "../activity";
import { useShell } from "../shell";
import { BackButton, Badge, Button, Panel, Rows, ScreenHead } from "../ui";

interface Script {
  id: string;
  name: string;
  kind: "Script" | "Custom job";
  by: string;
  about: string;
  used: string;
  text: string;
}

const SCRIPTS: readonly Script[] = [
  {
    id: "collect-stars",
    name: "Collect stars",
    kind: "Script",
    by: "alex",
    about: "Clicks the star vendor every hour and counts what it got.",
    used: "Tried by StarCollector, changed yesterday",
    text: `// Collect stars, made up for the prototype.
let every = minutes(60);

fn on_start() {
    say("ready, next round in " + every);
    after(every, "round");
}

fn round() {
    look_at("star vendor");
    click();
    after(every, "round");
}`,
  },
  {
    id: "sell-when-full",
    name: "Sell when full",
    kind: "Script",
    by: "sam",
    about: "Sells once the inventory has no free slot, instead of by the clock.",
    used: "Used by no bot",
    text: `// Sell when full, made up for the prototype.
fn on_tick() {
    if free_slots() == 0 {
        run("sell");
        wait(seconds(5));
    }
}`,
  },
  {
    id: "night-shift",
    name: "Night shift",
    kind: "Custom job",
    by: "alex",
    about: "Mines by day, goes AFK from 23:00 to 07:00.",
    used: "Used by no bot",
    text: `// Night shift, made up for the prototype.
from 07:00 do mine
from 23:00 do afk
on restart: continue`,
  },
  {
    id: "berry-round",
    name: "Berry round",
    kind: "Custom job",
    by: "alex",
    about: "Sells for 50 minutes, then lists the rest at the auction house.",
    used: "Used by no bot",
    text: `// Berry round, made up for the prototype.
repeat {
    sell for 50 min
    auction for 10 min
}`,
  },
];

/** The example of how a script reaches a friend, beside the scripts' own IDs. */
const EXAMPLE = "example";

export function Workshop({ script: opened }: { script: string | null }) {
  const { note } = useAppWindow();
  const { openScript } = useShell();
  const [own, setOwn] = useState<string | null>(null);
  const open = openScript === undefined ? own : opened;
  const setOpen = openScript ?? setOwn;
  const back =
    openScript === undefined ? <BackButton to="Workshop" onClick={() => setOwn(null)} /> : null;
  const activity = useActivity();
  if (activity !== null && open === EXAMPLE) {
    const { row, about, Example } = activity.workshop;
    return (
      <div data-name="script-example" key={EXAMPLE} className="flex flex-col gap-3">
        {back}
        <ScreenHead title={row}>
          <Badge>Example, read-only</Badge>
        </ScreenHead>
        <p className="text-muted-foreground">{about}</p>
        <Example />
      </div>
    );
  }
  const script = SCRIPTS.find((one) => one.id === open);
  if (script !== undefined) {
    return (
      // Keyed, so the heading takes the focus as on any new screen.
      <div data-name="script" key={script.id} className="flex flex-col gap-3">
        {back}
        <ScreenHead title={script.name}>
          <Badge>{script.kind}</Badge>
        </ScreenHead>
        <p className="text-muted-foreground">
          {script.about} By {script.by}.
        </p>
        <Panel
          name="script-text"
          title="Text"
          aside={<span className="text-note text-muted-foreground">Read-only</span>}
        >
          <pre className="rounded-md bg-console-bg p-3 font-mono text-xs leading-5 whitespace-pre-wrap text-console-fg">
            {script.text}
          </pre>
        </Panel>
        <p className="text-muted-foreground">
          The editor is today's; it's not part of this prototype.
        </p>
      </div>
    );
  }
  return (
    <div data-name="workshop" key="list" className="flex flex-col gap-3">
      <ScreenHead title="Workshop">
        <Button onClick={() => note(`A new script: ${NOT_HERE.toLowerCase()}`)}>New script</Button>
      </ScreenHead>
      <p className="text-muted-foreground">
        {activity === null
          ? "Scripts and custom jobs. What you make here can be chosen as a bot's job."
          : activity.workshop.intro}
      </p>
      {activity?.workshop.Faults === undefined ? null : <activity.workshop.Faults />}
      {activity === null ? null : (
        <button
          type="button"
          data-name="script-example-row"
          onClick={() => setOpen(EXAMPLE)}
          className="flex w-full items-center gap-3 surface-choice p-3 text-left"
        >
          <EyeIcon aria-hidden className="size-4.5 shrink-0 text-primary" />
          <span className="flex min-w-0 flex-1 flex-col gap-0.5">
            <span className="font-semibold">{activity.workshop.row}</span>
            <span className="text-note text-muted-foreground">
              An example: what you declare, and what a friend sees
            </span>
          </span>
          <ChevronRightIcon aria-hidden className="size-4 shrink-0 text-muted-foreground" />
        </button>
      )}
      <Rows>
        {SCRIPTS.map((one) => {
          const Icon = one.kind === "Script" ? CodeXmlIcon : WorkflowIcon;
          return (
            <li key={one.id}>
              <button
                type="button"
                data-name="script-row"
                onClick={() => setOpen(one.id)}
                className="flex w-full items-center gap-3 p-3 text-left -outline-offset-2 hover:bg-accent"
              >
                <Icon aria-hidden className="size-4.5 shrink-0 text-muted-foreground" />
                <span className="flex min-w-0 flex-1 flex-col gap-0.5">
                  <span className="flex flex-wrap items-center gap-2">
                    <span className="font-semibold">{one.name}</span>
                    <Badge>{one.kind}</Badge>
                    <span className="text-note text-muted-foreground">by {one.by}</span>
                  </span>
                  <span className="text-note text-muted-foreground">{one.used}</span>
                </span>
                <ChevronRightIcon aria-hidden className="size-4 shrink-0 text-muted-foreground" />
              </button>
            </li>
          );
        })}
      </Rows>
    </div>
  );
}
