// A page in small with the button a sheet comes from. The sheet is the app's own, in a window as large as
// the stage.
import { useMemo, useRef, useState } from "react";
import { AppWindowContext, type AppWindowTools } from "../frame/window";
import { BotTile, HeadsContext } from "../shared/icons";
import { Sheet } from "../shared/Sheet";
import { Button, StatusLine } from "../shared/ui";
import type { StageProps } from "./stage";

const JOBS = [
  { name: "AFK", about: "Stays online and does nothing else." },
  { name: "Sell", about: "Sells your items at the shop." },
  { name: "Mine", about: "Mines what's in front of it." },
];

export function SheetStage({ name, there, onPress, onThere }: StageProps) {
  const [layer, setLayer] = useState<HTMLElement | null>(null);
  const page = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLDivElement>(null);
  const tools = useMemo<AppWindowTools>(
    () => ({
      layer,
      page,
      stage: button,
      hold: () => () => {},
      showTip: () => {},
      hideTip: () => {},
      note: () => {},
    }),
    [layer],
  );
  return (
    <AppWindowContext value={tools}>
      <div ref={page} className="flex h-full flex-col gap-3 bg-background p-4">
        <div className="flex items-center gap-3 surface-card pad-card">
          <HeadsContext value={true}>
            <BotTile name="BerryBot" colour={1} />
          </HeadsContext>
          <span className="flex flex-col">
            <span className="font-mono font-semibold">BerryBot</span>
            <StatusLine tone="success">Online</StatusLine>
          </span>
        </div>
        <div className="flex flex-col items-start gap-2 surface-card pad-card">
          <span className="text-muted-foreground">Farming sweet berries</span>
          <span ref={button} className="inline-flex">
            <Button variant="outline" size="sm" onClick={onPress}>
              Change job
            </Button>
          </span>
        </div>
      </div>
      <div ref={setLayer} className="pointer-events-none absolute inset-0 z-40" />
      {there ? (
        <Sheet name={`${name}-sheet`} title="BerryBot's job" onClose={() => onThere(false)}>
          <ul className="flex flex-col gap-2">
            {JOBS.map((job) => (
              <li key={job.name}>
                <button
                  type="button"
                  aria-current={job.name === "Sell" ? "true" : undefined}
                  onClick={() => onThere(false)}
                  className="flex w-full flex-col surface-choice px-3 py-1.5 text-left"
                >
                  <span className="font-semibold">{job.name}</span>
                  <span className="text-note text-muted-foreground">{job.about}</span>
                </button>
              </li>
            ))}
          </ul>
        </Sheet>
      ) : null}
    </AppWindowContext>
  );
}
