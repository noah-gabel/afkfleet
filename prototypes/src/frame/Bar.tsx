// The prototype's own bar: who looks at the app, the tasks to try, the window's size, the theme and Start over,
// and behind "Tools" everything that's for whoever designs it. It has a surface of its own, so nobody takes it
// for a part of the app.
import {
  ChevronsRightIcon,
  ListChecksIcon,
  RotateCcwIcon,
  SkipForwardIcon,
  SlidersHorizontalIcon,
  TagIcon,
  WrenchIcon,
} from "lucide-react";
import { timeOfDay } from "../shared/format";
import { HAS_TEXTURES } from "../shared/pictures/Pixels";
import { dateOf } from "../shared/world/events";
import { nextPayout } from "../shared/world/pass";
import { useWorld } from "../shared/world/world";
import { BarButton, Choice } from "./BarButton";
import {
  type Choices,
  DATA,
  DRAWS,
  known,
  MAKINGS,
  PACES,
  type Pace,
  PCS,
  PEOPLE,
  RIGHTS,
  ROLES,
  SIZES,
  THEMES,
} from "./choices";
import { MakeItHappen } from "./MakeItHappen";

interface Change {
  choices: Choices;
  onChange: (change: Partial<Choices>) => void;
}

export function Bar({
  choices,
  onChange,
  onStartOver,
}: Change & {
  /** Starts the app anew for the person who's looking. */
  onStartOver: () => void;
}) {
  return (
    <header
      data-slot="prototype-bar"
      className="z-10 flex shrink-0 flex-col gap-1.5 bg-frame px-3 py-1.5 text-xs text-frame-foreground"
    >
      <div className="flex flex-wrap items-center gap-x-4 gap-y-1.5">
        <p className="font-semibold">A prototype: everything in it is made up</p>
        {HAS_TEXTURES ? (
          <p className="rounded-md bg-frame-accent px-2 py-0.5 font-semibold">
            Mojang's textures: this file is yours alone, don't pass it on
          </p>
        ) : null}
        <Choice
          name="You are"
          values={PEOPLE}
          value={choices.who}
          onChange={(who) => onChange({ who, task: null })}
        />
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
        {choices.who === "admin" ? (
          <Choice
            name="Making a job"
            values={MAKINGS}
            value={choices.make}
            onChange={(make) => onChange({ make })}
          />
        ) : null}
        <span className="ml-auto flex gap-1.5">
          {choices.task === null ? (
            <BarButton title="Five short things to try" onClick={() => onChange({ task: "1" })}>
              <ListChecksIcon aria-hidden className="size-3" />
              Tasks
            </BarButton>
          ) : null}
          <BarButton title="The app starts anew, as at first" onClick={onStartOver}>
            <RotateCcwIcon aria-hidden className="size-3" />
            Start over
          </BarButton>
          <BarButton
            title="For whoever designs it: rights, time, what happens, names and tuning"
            pressed={choices.tools}
            onClick={() => onChange({ tools: !choices.tools })}
          >
            <WrenchIcon aria-hidden className="size-3" />
            Tools
          </BarButton>
        </span>
      </div>
      {choices.tools ? <Tools choices={choices} onChange={onChange} /> : null}
    </header>
  );
}

function Tools({ choices, onChange }: Change) {
  return (
    <div
      data-slot="tools"
      className="flex flex-wrap items-center gap-x-4 gap-y-1.5 border-t border-frame-accent pt-1.5"
    >
      {choices.who === "new" ? (
        <Choice
          name="Invited as"
          values={ROLES}
          value={choices.role}
          onChange={(role) => onChange({ role })}
        />
      ) : (
        <Choice
          name="Right on a shared bot"
          values={RIGHTS}
          value={choices.right}
          onChange={(right) => onChange({ right })}
        />
      )}
      <Select
        name="This PC has"
        slot="this-pc-has"
        values={PCS}
        value={choices.pc}
        onChange={(pc) => onChange({ pc })}
      />
      <Select
        name="It draws the view"
        slot="this-pc-draws"
        values={DRAWS}
        value={choices.draws}
        onChange={(draws) => onChange({ draws })}
      />
      <Choice
        name="Data"
        values={DATA}
        value={choices.data}
        onChange={(data) => onChange({ data })}
      />
      <Time pace={choices.time} onPace={(time) => onChange({ time })} />
      <MakeItHappen choices={choices} onChange={onChange} />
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
      </span>
    </div>
  );
}

function Select<T extends string>({
  name,
  slot,
  values,
  value,
  onChange,
}: {
  name: string;
  slot: string;
  values: readonly { value: T; label: string }[];
  value: T;
  onChange: (value: T) => void;
}) {
  return (
    <label className="flex items-center gap-1.5">
      <span className="text-frame-muted">{name}</span>
      <select
        data-slot={slot}
        value={value}
        onChange={(event) => onChange(known(values, event.target.value) ?? value)}
        className="h-6 rounded-md border border-frame-muted bg-frame px-1 font-semibold [&_option]:bg-frame"
      >
        {values.map((one) => (
          <option key={one.value} value={one.value}>
            {one.label}
          </option>
        ))}
      </select>
    </label>
  );
}

/** The made-up world's clock: how fast it runs, what it shows, and a day or the way to a payout at once. */
function Time({ pace, onPace }: { pace: Pace; onPace: (pace: Pace) => void }) {
  const { world, act } = useWorld();
  const { open } = world;
  const payout = open === null ? null : nextPayout(world, open);
  const isOn = world.bots.some((one) => one.name === open && one.state === "online");
  const why =
    open === null
      ? "Open a bot's page first: it goes to that bot's next payout"
      : payout === null
        ? `${open} has no payout set up`
        : payout.rests
          ? `${open}'s job has no payout. What was set up waits for a job that has`
          : isOn
            ? null
            : `${open} isn't online`;
  return (
    <span className="flex items-center gap-1.5">
      <Choice name="Time" values={PACES} value={pace} onChange={onPace} />
      <span className="font-mono whitespace-nowrap text-frame-muted">
        {dateOf(world.clock, 0, true)}, {timeOfDay(world.clock)}
      </span>
      <BarButton
        title="Everything that comes due on the way happens"
        onClick={() => act({ type: "skip-day" })}
      >
        Skip a day
        <ChevronsRightIcon aria-hidden className="size-3" />
      </BarButton>
      <BarButton
        title={
          why ?? `To just before ${open} pays out. Everything that comes due on the way happens`
        }
        disabled={why !== null}
        onClick={() => {
          if (open !== null) {
            act({ type: "skip-to-payout", bot: open });
          }
        }}
      >
        Skip to the next payout
        <SkipForwardIcon aria-hidden className="size-3" />
      </BarButton>
    </span>
  );
}
