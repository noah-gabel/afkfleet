// The prototype's own bar: which topic and option, for whom, how large the window is, the theme, D3's
// preset switch and its time, and Start over. It has a surface of its own, so nobody takes it for a part
// of the app.
import { ChevronsRightIcon, RotateCcwIcon } from "lucide-react";
import { type ReactNode, useId } from "react";
import { timeOfDay } from "../shared/format";
import { dateOf } from "../shared/world/events";
import { useWorld } from "../shared/world/world";
import {
  type Choices,
  optionsOf,
  PACES,
  type Pace,
  PEOPLE,
  PRESETS,
  SIZES,
  THEMES,
  TOPICS,
  type Values,
} from "./choices";

export function Bar({
  choices,
  onChange,
  onStartOver,
}: {
  choices: Choices;
  onChange: (change: Partial<Choices>) => void;
  onStartOver: () => void;
}) {
  const activity = choices.topic === "d3";
  return (
    <header
      data-slot="prototype-bar"
      className="z-10 flex shrink-0 flex-wrap items-center gap-x-4 gap-y-1.5 bg-frame px-3 py-1.5 text-xs text-frame-foreground"
    >
      <p className="font-mono font-semibold">Prototype, fake data</p>
      {choices.only === null ? (
        <>
          <Choice
            name="Topic"
            values={TOPICS}
            value={choices.topic}
            onChange={(topic) => onChange({ topic })}
          />
          <Choice
            name="Option"
            values={optionsOf(choices.topic)}
            value={choices.option}
            onChange={(option) => onChange({ option })}
          />
        </>
      ) : null}
      <Choice
        name="Who"
        values={PEOPLE}
        value={choices.who}
        onChange={(who) => onChange({ who })}
      />
      {activity ? (
        <Choice
          name="Preset"
          values={PRESETS}
          value={choices.preset}
          onChange={(preset) => onChange({ preset })}
        />
      ) : null}
      <Choice
        name="Window"
        values={SIZES}
        value={choices.size}
        onChange={(size) => onChange({ size })}
      />
      <Choice
        name="Theme"
        values={THEMES}
        value={choices.theme}
        onChange={(theme) => onChange({ theme })}
      />
      {activity ? <Time pace={choices.time} onPace={(time) => onChange({ time })} /> : null}
      <span className="ml-auto flex gap-1.5">
        <BarButton onClick={onStartOver}>
          <RotateCcwIcon aria-hidden className="size-3" />
          Start over
        </BarButton>
      </span>
    </header>
  );
}

/** The fake world's clock: how fast it runs, what it shows, and a day more at once. */
function Time({ pace, onPace }: { pace: Pace; onPace: (pace: Pace) => void }) {
  const { world, act } = useWorld();
  return (
    <span className="flex items-center gap-1.5">
      <Choice name="Time" values={PACES} value={pace} onChange={onPace} />
      <BarButton
        title="Everything that comes due on the way happens"
        onClick={() => act({ type: "skip-day" })}
      >
        Skip a day
        <ChevronsRightIcon aria-hidden className="size-3" />
      </BarButton>
      <span className="font-mono whitespace-nowrap text-frame-muted">
        {dateOf(world.clock, 0, true)}, {timeOfDay(world.clock)}
      </span>
    </span>
  );
}

/** A button of the bar that does something, not one of a choice's. */
function BarButton({
  title,
  onClick,
  children,
}: {
  title?: string;
  onClick: () => void;
  children: ReactNode;
}) {
  return (
    <button
      type="button"
      title={title}
      onClick={onClick}
      className="inline-flex h-6 items-center gap-1.5 rounded-md border border-frame-muted px-2 font-semibold whitespace-nowrap hover:bg-frame-accent"
    >
      {children}
    </button>
  );
}

/** One choice: its name, then a button for each value. */
function Choice<T extends string>({
  name,
  values,
  value,
  onChange,
}: {
  name: string;
  values: Values<T>;
  value: T;
  onChange: (value: T) => void;
}) {
  const nameId = useId();
  return (
    <fieldset aria-labelledby={nameId} className="flex min-w-0 items-center gap-1.5">
      <span id={nameId} className="text-frame-muted">
        {name}
      </span>
      <span className="flex gap-0.5">
        {values.map((one) => (
          <button
            key={one.value}
            type="button"
            aria-pressed={one.value === value}
            onClick={() => onChange(one.value)}
            className="h-6 rounded-md px-2 whitespace-nowrap hover:bg-frame-accent aria-pressed:bg-frame-foreground aria-pressed:font-semibold aria-pressed:text-frame"
          >
            {one.label}
          </button>
        ))}
      </span>
    </fieldset>
  );
}
