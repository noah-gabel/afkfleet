// The prototype's own bar: which topic and option, which look and how dense, for whom, how large the window
// is, the theme, D3's preset switch and its time, the element names, the tuning panel, and Start over. It
// has a surface of its own, so nobody takes it for a part of the app.
import { ChevronsRightIcon, RotateCcwIcon, SlidersHorizontalIcon, TagIcon } from "lucide-react";
import { timeOfDay } from "../shared/format";
import { dateOf } from "../shared/world/events";
import { useWorld } from "../shared/world/world";
import { BarButton, Choice } from "./BarButton";
import {
  type Choices,
  DENSITIES,
  optionsOf,
  PACES,
  type Pace,
  PEOPLE,
  PRESETS,
  SIZES,
  THEMES,
  TOPICS,
} from "./choices";
import { LOOK_NAMES, type LookId } from "./looks";

export function Bar({
  choices,
  onChange,
  onLook,
  onStartOver,
}: {
  choices: Choices;
  onChange: (change: Partial<Choices>) => void;
  /** Another look: it brings its own values, so whoever changed some is asked first. */
  onLook: (look: LookId) => void;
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
      <Choice name="Look" values={LOOK_NAMES} value={choices.look} onChange={onLook} />
      <Choice
        name="Density"
        values={DENSITIES}
        value={choices.density}
        onChange={(density) => onChange({ density })}
      />
      <Choice
        name="Who"
        values={PEOPLE}
        value={choices.who}
        onChange={(who) => onChange({ who })}
      />
      {activity ? (
        <Choice
          name="HugoSMP preset"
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
        <BarButton
          title="Click a part of the app to copy its name; with Shift, the part around it. Or hold Alt"
          pressed={choices.names}
          onClick={() => onChange({ names: !choices.names })}
        >
          <TagIcon aria-hidden className="size-3" />
          Names
        </BarButton>
        <BarButton
          title="Change how the app moves and looks"
          pressed={choices.panel}
          onClick={() => onChange({ panel: !choices.panel })}
        >
          <SlidersHorizontalIcon aria-hidden className="size-3" />
          Tuning
        </BarButton>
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
