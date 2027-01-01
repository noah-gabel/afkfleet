// The prototype's own bar: which topic and option, which look and motion, for whom and with which right
// on a shared bot, D6's new friend and PC, where D7 says that somebody plays, how large the window is, the theme, D3's preset switch, the time in both and what
// can be made to happen, the element names, the tuning panel, and Start over. It has a surface of its own,
// so nobody takes it for a part of the app.
import {
  ChevronsRightIcon,
  ClipboardPasteIcon,
  FlaskConicalIcon,
  RotateCcwIcon,
  SkipForwardIcon,
  SlidersHorizontalIcon,
  TagIcon,
} from "lucide-react";
import { timeOfDay } from "../shared/format";
import type { MovesId } from "../shared/motion/styles";
import { HAS_TEXTURES } from "../shared/pictures/Pixels";
import { dateOf } from "../shared/world/events";
import { pastedText } from "../shared/world/invitation";
import { nextPayout } from "../shared/world/pass";
import { useWorld } from "../shared/world/world";
import { BarButton, Choice } from "./BarButton";
import {
  asViewer,
  type Choices,
  hasPresets,
  known,
  MOVES,
  optionsOf,
  PACES,
  type Pace,
  PCS,
  PRESETS,
  peopleOf,
  ROLES,
  rightsOf,
  SIZES,
  THEMES,
  TOPICS,
  VIEWERS,
  viewerOf,
} from "./choices";
import { LOOK_NAMES, type LookId } from "./looks";
import { MakeItHappen } from "./MakeItHappen";

export function Bar({
  choices,
  onChange,
  onLook,
  onMoves,
  onStartOver,
}: {
  choices: Choices;
  onChange: (change: Partial<Choices>) => void;
  /** Another look: it brings its own values, so whoever changed some is asked first. */
  onLook: (look: LookId) => void;
  /** Another style of motion. */
  onMoves: (moves: MovesId) => void;
  onStartOver: () => void;
}) {
  const activity = choices.topic !== "d1";
  const options = optionsOf(choices.topic);
  return (
    <header
      data-slot="prototype-bar"
      className="z-10 flex shrink-0 flex-wrap items-center gap-x-4 gap-y-1.5 bg-frame px-3 py-1.5 text-xs text-frame-foreground"
    >
      <p className="font-mono font-semibold">Prototype, fake data</p>
      {HAS_TEXTURES ? (
        <p className="rounded-md bg-frame-accent px-2 py-0.5 font-semibold">
          Mojang's textures: this file is yours alone, don't pass it on
        </p>
      ) : null}
      {choices.only === null ? (
        <>
          <Choice
            name="Topic"
            values={TOPICS}
            value={choices.topic}
            onChange={(topic) => onChange({ topic })}
          />
          {options.length === 0 ? null : (
            <Choice
              name="Option"
              values={options}
              value={choices.option}
              onChange={(option) => onChange({ option })}
            />
          )}
        </>
      ) : null}
      <Choice name="Look" values={LOOK_NAMES} value={choices.look} onChange={onLook} />
      <Choice name="Motion" values={MOVES} value={choices.moves} onChange={onMoves} />
      <BarButton
        title="The same six moments in all three styles, beside each other"
        pressed={choices.lab}
        onClick={() => onChange({ lab: !choices.lab })}
      >
        <FlaskConicalIcon aria-hidden className="size-3" />
        Motion lab
      </BarButton>
      {choices.topic === "d8" ? (
        <BarButton
          title="The early version: only the fleet's owner and its admins link a Bedrock account (D8-8)"
          pressed={choices.early}
          onClick={() => onChange({ early: !choices.early })}
        >
          Early version: admins alone
        </BarButton>
      ) : null}
      {choices.topic === "d7" ? (
        <Choice
          name="Your right"
          values={VIEWERS}
          value={viewerOf(choices)}
          onChange={(viewer) => onChange(asViewer(viewer, choices.view))}
        />
      ) : (
        <Choice
          // In the chat it's about what the person may do, with the same bots.
          name={choices.topic === "d5" ? "Your right" : "Who"}
          values={peopleOf(choices.topic)}
          value={choices.who}
          onChange={(who) => onChange({ who })}
        />
      )}
      {choices.topic === "d6" ? <FirstRunChoices choices={choices} onChange={onChange} /> : null}
      {choices.topic === "d3" ? (
        <Choice
          name="HugoSMP preset"
          values={PRESETS}
          value={choices.preset}
          onChange={(preset) => onChange({ preset })}
        />
      ) : null}
      {/* Who has a bot somebody else shared: the admin, and with D9's presets the normal user too. */}
      {activity &&
      choices.topic !== "d5" &&
      choices.topic !== "d7" &&
      (choices.who === "admin" || (hasPresets(choices.topic) && choices.who === "user")) ? (
        <Choice
          name="Right on a shared bot"
          values={rightsOf(choices.topic)}
          value={choices.right}
          onChange={(right) => onChange({ right })}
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
      {activity ? (
        <>
          <Time pace={choices.time} onPace={(time) => onChange({ time })} />
          <MakeItHappen
            servers={hasPresets(choices.topic)}
            suggests={choices.option === "b" && choices.chat.who === "everyone"}
            choices={choices}
            onChange={onChange}
          />
        </>
      ) : null}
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

/** D6: who the new friend is, what their PC has, and the invitation they'd have in their clipboard. */
function FirstRunChoices({
  choices,
  onChange,
}: {
  choices: Choices;
  onChange: (change: Partial<Choices>) => void;
}) {
  const { world, act } = useWorld();
  const atDoor = !world.ready && world.setup?.door.step === "connect";
  // The Owner was never invited: what they know is their server's address. The first screens ask for that
  // alone from everybody who says they have a sign-in.
  const isOwner = world.setup?.role === "Owner" || world.setup?.door.way === "sign-in";
  return (
    <>
      {choices.who === "new" ? (
        <Choice
          name="As"
          values={ROLES}
          value={choices.role}
          onChange={(role) => onChange({ role })}
        />
      ) : null}
      <label className="flex items-center gap-1.5">
        <span className="text-frame-muted">This PC has</span>
        <select
          data-slot="this-pc-has"
          value={choices.pc}
          onChange={(event) => onChange({ pc: known(PCS, event.target.value) ?? choices.pc })}
          className="h-6 rounded-md border border-frame-muted bg-frame px-1 font-semibold [&_option]:bg-frame"
        >
          {PCS.map(({ value, label }) => (
            <option key={value} value={value}>
              {label}
            </option>
          ))}
        </select>
      </label>
      {atDoor ? (
        <BarButton
          title={
            isOwner
              ? "The address of the server the sign-in is on"
              : "What the friend has in the clipboard: the message their admin sent"
          }
          onClick={() =>
            act({
              type: "setup",
              step: {
                do: "door",
                change: { text: pastedText(isOwner ? "address" : "good", world.clock), file: null },
              },
            })
          }
        >
          <ClipboardPasteIcon aria-hidden className="size-3" />
          {isOwner ? "Paste the address" : "Paste the invitation"}
        </BarButton>
      ) : null}
    </>
  );
}

/** The fake world's clock: how fast it runs, what it shows, and a day or the way to a payout at once. */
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
      <span className="font-mono whitespace-nowrap text-frame-muted">
        {dateOf(world.clock, 0, true)}, {timeOfDay(world.clock)}
      </span>
    </span>
  );
}
