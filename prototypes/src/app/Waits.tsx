// What a screen shows while what it's about isn't there: still on its way, each part as a quiet block of its own
// size and never as a 0, or not come at all, with the one button that asks again. The names a screen has by itself
// stand there at once, so nothing moves when the rest comes.
import { CloudOffIcon } from "lucide-react";
import type { ReactNode } from "react";
import { useData } from "../frame/data";
import { Button, cx, ScreenHead } from "../shared/ui";

/** One value or picture that isn't there yet. */
function Bone({ className }: { className: string }) {
  return <span aria-hidden className={cx("block shrink-0 rounded-md bg-muted", className)} />;
}

function Loads({ name, children }: { name: string; children: ReactNode }) {
  return (
    <div
      data-name="loading"
      role="status"
      aria-label={`Loading ${name}`}
      className="flex flex-col gap-cards"
    >
      {children}
    </div>
  );
}

const FOUR = [1, 2, 3, 4];

/** A bot's row in the column. */
export function ColumnLoads() {
  return FOUR.map((one) => (
    <li key={one} className="flex items-center gap-2.5 p-1.5">
      <Bone className="size-9 rounded-lg" />
      <span className="flex min-w-0 flex-1 fold-name flex-col gap-1.5">
        <Bone className="h-3 w-20" />
        <Bone className="h-2.5 w-28" />
      </span>
    </li>
  ));
}

export function HomeLoads() {
  return (
    <div className="@container/home">
      <Loads name="your bots">
        <ScreenHead title="Bots" />
        <div className="flex gap-6 surface-card pad-card">
          <Bone className="h-6 w-28" />
          <Bone className="h-6 w-36" />
        </div>
        <div className="grid gap-cards @min-[34rem]/home:grid-cols-2 @min-[62rem]/home:grid-cols-3">
          {FOUR.map((one) => (
            <div key={one} className="flex flex-col gap-4 surface-card pad-card">
              <div className="flex gap-3">
                <Bone className="size-11 rounded-lg" />
                <div className="flex flex-1 flex-col gap-2">
                  <Bone className="h-4 w-28" />
                  <Bone className="h-3.5 w-36" />
                </div>
              </div>
              <Bone className="h-4 w-4/5" />
              <div className="flex items-end justify-between">
                <div className="flex flex-col gap-1.5">
                  <Bone className="h-4 w-40" />
                  <Bone className="h-4 w-40" />
                </div>
                <Bone className="h-7 w-20" />
              </div>
              <Bone className="h-7 w-32" />
            </div>
          ))}
        </div>
      </Loads>
    </div>
  );
}

export function BotLoads({ bot }: { bot: string }) {
  return (
    <Loads name={bot}>
      <div className="flex items-center gap-3 surface-card pad-card">
        <Bone className="size-14 rounded-lg" />
        <div className="flex flex-1 flex-col gap-2">
          <p className="font-mono text-lg">{bot}</p>
          <Bone className="h-3.5 w-44" />
        </div>
        <Bone className="h-8 w-20" />
      </div>
      <div className="flex flex-wrap items-center justify-between gap-4 surface-card pad-card">
        <div className="flex flex-col gap-2">
          <Bone className="h-4 w-56" />
          <Bone className="h-4 w-56" />
          <Bone className="h-3.5 w-64" />
        </div>
        <Bone className="h-9 w-80 max-w-full" />
      </div>
      <Bone className="h-8 w-72 rounded-lg" />
      <div className="grid grid-cols-2 gap-cards">
        {[1, 2].map((one) => (
          <div key={one} className="flex flex-col gap-3 surface-card pad-card">
            <Bone className="h-5 w-24" />
            <Bone className="h-4 w-4/5" />
            <Bone className="h-4 w-3/5" />
            <Bone className="h-4 w-2/3" />
          </div>
        ))}
      </div>
    </Loads>
  );
}

/** Any other screen: its name, and rows as most of them have. */
export function PlaceLoads({ title }: { title: string }) {
  return (
    <Loads name={title}>
      <ScreenHead title={title} />
      <ul className="overflow-hidden rule-y surface-list">
        {FOUR.map((one) => (
          <li key={one} className="flex items-center gap-3 p-3">
            <Bone className="size-9 rounded-lg" />
            <div className="flex flex-1 flex-col gap-2">
              <Bone className="h-4 w-36" />
              <Bone className="h-3 w-56" />
            </div>
            <Bone className="h-7 w-20" />
          </li>
        ))}
      </ul>
    </Loads>
  );
}

/** It didn't come. Said once, in the middle of the screen it's missing on. */
export function Failed({ title }: { title: string }) {
  const { again } = useData();
  return (
    <div data-name="failed" role="alert" className="flex flex-col gap-cards">
      <ScreenHead title={title} />
      <div className="flex flex-col items-center gap-3 surface-card px-6 py-12 text-center">
        <CloudOffIcon aria-hidden className="size-8 text-muted-foreground" />
        <p className="type-section">This didn't load</p>
        <p className="max-w-sm text-muted-foreground">
          The fleet's server didn't answer. Your bots go on without this app.
        </p>
        <Button data-name="try-again" onClick={again}>
          Try again
        </Button>
      </div>
    </div>
  );
}
