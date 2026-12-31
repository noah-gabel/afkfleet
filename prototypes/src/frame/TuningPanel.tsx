// The tuning panel, a part of the frame and not of the app: sliders beside the app window that change
// how the running app moves and looks, at once, over the look's own values. What it sets is in the URL's
// hash too, and goes into one line of text and back.
import { CheckIcon, ClipboardPasteIcon, CopyIcon, RotateCcwIcon, XIcon } from "lucide-react";
import { type ReactNode, useEffect, useId, useState } from "react";
import type { Visit } from "./alternatives";
import { BarButton, Choice } from "./BarButton";
import { ChatGroup } from "./ChatGroup";
import { CHAT_START } from "./chat";
import { type Choices, chatOption, DECIDED, known, THEMES, viewOption } from "./choices";
import { copyText } from "./copy";
import { designedOf, LOOK_NAMES } from "./looks";
import { Motions } from "./Motions";
import { PageGroup } from "./PageGroup";
import { Problems } from "./Problems";
import { PAGE_START } from "./page";
import {
  easingOf,
  RANGES,
  readSettings,
  type Slider,
  TINTS,
  type Tuning,
  writeSettings,
} from "./tuning";
import { ViewGroup } from "./ViewGroup";
import { VIEW_START } from "./view";

const factor = (value: number) => `${Number(value.toFixed(2))}×`;
/** A factor that has words for its ends. */
const strength = (none: string) => (value: number) => (value === 0 ? none : factor(value));

export function TuningPanel({
  choices,
  slow,
  onChange,
  onSlow,
  onVisit,
  onClose,
}: {
  choices: Choices;
  slow: number;
  onChange: (change: Partial<Choices>) => void;
  onSlow: (slow: number) => void;
  /** Opens the screen something shows on. */
  onVisit: (to: Visit) => void;
  onClose: () => void;
}) {
  const { look, moves, tuning, theme, alternatives, topic, page, chat, view, playing } = choices;
  const designed = designedOf(look);
  const set = (change: Partial<Tuning>) => onChange({ tuning: { ...tuning, ...change } });
  const row = { designed, tuning, onChange: set };
  return (
    <aside
      data-slot="tuning-panel"
      aria-label="Tuning"
      className="flex w-64 shrink-0 flex-col gap-4 overflow-y-auto border-l border-frame-accent bg-frame p-3 text-xs text-frame-foreground"
    >
      <div className="flex items-center justify-between">
        <h2 className="text-sm font-semibold">
          Tuning{" "}
          <span className="font-normal text-frame-muted">
            {LOOK_NAMES.find((one) => one.value === look)?.label}
          </span>
        </h2>
        <button
          type="button"
          aria-label="Close the tuning panel"
          onClick={onClose}
          className="inline-flex size-6 items-center justify-center rounded-md hover:bg-frame-accent"
        >
          <XIcon aria-hidden className="size-3.5" />
        </button>
      </div>

      <Settings
        text={writeSettings({
          look,
          moves,
          theme,
          tuning,
          alternatives,
          page,
          chat,
          view,
          playing,
        })}
        onReset={() =>
          onChange({
            ...DECIDED,
            tuning: designedOf(DECIDED.look),
            alternatives: [],
            page: PAGE_START,
            chat: CHAT_START,
            view: VIEW_START,
            playing: "page",
          })
        }
        onPaste={(text) => {
          const read = readSettings(text, { look, moves });
          if (read === null) {
            return "That isn't a settings text: it's one line from { to }.";
          }
          onChange({
            look: read.look,
            moves: read.moves,
            tuning: read.tuning,
            alternatives: read.alternatives,
            page: read.page,
            chat: read.chat,
            view: read.view,
            playing: read.playing,
            theme: known(THEMES, read.theme) ?? theme,
          });
          return read.skipped.length === 0
            ? "Taken over."
            : `Taken over, without what it doesn't know: ${read.skipped.join(", ")}.`;
        }}
      />

      {topic === "d4" ? (
        <Group title="The bot's page">
          <PageGroup page={page} onChange={(next) => onChange({ page: next })} />
        </Group>
      ) : null}

      {topic === "d5" ? (
        <Group title="Chat">
          <ChatGroup
            chat={chat}
            option={chatOption(choices.option)}
            onChange={(next) => onChange({ chat: next })}
          />
        </Group>
      ) : null}

      {topic === "d7"
        ? (["view", "playing"] as const).map((part) => (
            <Group key={part} title={part === "view" ? "View" : "Playing"}>
              <ViewGroup
                part={part}
                view={view}
                option={viewOption(choices.option)}
                onChange={(next) => onChange({ view: next })}
              />
            </Group>
          ))
        : null}

      <Group title="Problems and alternatives">
        <Problems
          topic={topic}
          on={alternatives}
          onChange={(next) => onChange({ alternatives: next })}
          onVisit={onVisit}
        />
      </Group>

      <Group title="Motions">
        <Motions slow={slow} onSlow={onSlow} />
      </Group>

      <Group title="How it moves">
        <Row
          of="speed"
          label="Time a motion takes"
          show={factor}
          ends={["quick", "slow"]}
          {...row}
        />
        <Row
          of="bounce"
          label="Spring: bounce"
          show={(value) => (value === 0 ? "none" : `${Math.round(value * 100)} %`)}
          ends={["none", "soft"]}
          {...row}
        />
        <Row
          of="stiffness"
          label="Spring: stiffness"
          show={factor}
          ends={["loose", "firm"]}
          {...row}
        />
        <Curve tuning={tuning} />
        <label className="flex items-center gap-2">
          <input
            type="checkbox"
            checked={tuning.reduceMotion}
            onChange={(event) => set({ reduceMotion: event.target.checked })}
            className="size-4 accent-frame-muted"
          />
          Reduce motion
        </label>
      </Group>

      <Group title="Room and size">
        <Row of="spacing" label="Spacing" show={factor} ends={["tight", "roomy"]} {...row} />
        <Row of="type" label="Type size" show={factor} ends={["small", "large"]} {...row} />
        <Row
          of="radius"
          label="Corners"
          show={(value) => (value === 0 ? "square" : `${value} px`)}
          ends={["square", "round"]}
          {...row}
        />
      </Group>

      <Group title="Depth">
        <Row
          of="shadow"
          label="Shadow"
          show={strength("none")}
          ends={["none", "strong"]}
          {...row}
        />
        <Row
          of="blur"
          label="Blur behind sheets"
          show={(value) => (value === 0 ? "off" : `${value} px`)}
          ends={["off", "strong"]}
          {...row}
        />
      </Group>

      <Group title="Colours">
        <Row of="state" label="State colours" show={factor} ends={["quiet", "strong"]} {...row} />
        <Row of="hue" label="Accent" show={(value) => `${value}°`} track="hue-strip" {...row} />
        <Choice
          name="Background"
          values={TINTS}
          value={tuning.tint}
          onChange={(tint) => set({ tint })}
        />
        <Choice
          name="Theme"
          values={THEMES}
          value={theme}
          onChange={(next) => onChange({ theme: next })}
        />
      </Group>
    </aside>
  );
}

function Group({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section aria-label={title} className="flex flex-col gap-2.5">
      <h3 className="border-b border-frame-accent pb-1 font-semibold text-frame-muted">{title}</h3>
      {children}
    </section>
  );
}

/** One slider: its name, its value, and the designed one beside it once it's another. */
function Row({
  of,
  label,
  designed: all,
  tuning,
  show,
  ends,
  track,
  onChange,
}: {
  of: Slider;
  label: string;
  designed: Tuning;
  tuning: Tuning;
  show: (value: number) => string;
  /** What the slider's two ends mean. */
  ends?: readonly [string, string];
  /** A strip over the slider that shows what it goes through. */
  track?: string;
  onChange: (change: Partial<Tuning>) => void;
}) {
  const id = useId();
  const value = tuning[of];
  const designed = all[of];
  return (
    <div className="flex flex-col gap-0.5">
      <span className="flex items-baseline justify-between gap-2">
        <label htmlFor={id}>{label}</label>
        <span className="font-mono whitespace-nowrap">
          {value === designed ? null : (
            <span title="As designed" className="text-frame-muted">
              {show(designed)} →{" "}
            </span>
          )}
          {show(value)}
        </span>
      </span>
      {track === undefined ? null : <span aria-hidden className={`h-1.5 rounded-full ${track}`} />}
      <input
        id={id}
        type="range"
        {...RANGES[of]}
        value={value}
        aria-valuetext={show(value)}
        onChange={(event) => onChange({ [of]: Number(event.target.value) })}
        className="h-4 w-full cursor-pointer accent-frame-muted"
      />
      {ends === undefined ? null : (
        <span aria-hidden className="flex justify-between text-[0.6875rem] text-frame-muted">
          <span>{ends[0]}</span>
          <span>{ends[1]}</span>
        </span>
      )}
    </div>
  );
}

/** The curve a motion follows, and a dot that follows it at every change and at a click. */
function Curve({ tuning }: { tuning: Tuning }) {
  const { css, stretch, points } = easingOf(tuning);
  const [there, setThere] = useState(false);
  const { speed } = tuning;
  // biome-ignore lint/correctness/useExhaustiveDependencies: another curve or time sends the dot off
  useEffect(() => setThere((now) => !now), [css, speed]);
  const line = points
    .map((point, at) => `${(at / (points.length - 1)) * 100},${44 - point * 32}`)
    .join(" ");
  return (
    <button
      type="button"
      aria-label="Show the motion again"
      onClick={() => setThere(!there)}
      className="flex flex-col gap-1.5 rounded-md border border-frame-accent p-2 hover:bg-frame-accent"
    >
      <svg
        viewBox="0 0 100 48"
        aria-hidden="true"
        className="h-12 w-full"
        preserveAspectRatio="none"
      >
        <title>The motion's curve</title>
        <path d="M0 12H100" className="stroke-frame-muted opacity-50" strokeDasharray="2 2" />
        <polyline
          points={line}
          fill="none"
          strokeWidth="2"
          vectorEffect="non-scaling-stroke"
          className="stroke-frame-foreground"
        />
      </svg>
      <span aria-hidden="true" className="relative block h-3 w-40">
        <span
          className="absolute top-0 left-0 size-3 rounded-full bg-frame-foreground"
          style={{
            transform: `translateX(${there ? "9rem" : "0"})`,
            // Twice a sheet's time or so: here one wants to see it.
            transition: tuning.reduceMotion
              ? "none"
              : `transform ${Math.round(300 * speed * stretch)}ms ${css}`,
          }}
        />
      </span>
    </button>
  );
}

/** Every value as one short text to paste into a chat, the way back in, and the way back to the decision. */
function Settings({
  text,
  onReset,
  onPaste,
}: {
  text: string;
  onReset: () => void;
  /** Takes a settings text over; the answer says how that went. */
  onPaste: (text: string) => string;
}) {
  const [copied, setCopied] = useState<{ text: string; worked: boolean } | null>(null);
  const [pasted, setPasted] = useState("");
  const [said, setSaid] = useState("");
  const now = copied?.text === text ? copied : null;
  return (
    <div className="flex flex-col gap-2">
      <span className="flex gap-1.5">
        <BarButton
          onClick={() => {
            void copyText(text).then((worked) => setCopied({ text, worked }));
          }}
        >
          {now?.worked === true ? (
            <CheckIcon aria-hidden className="size-3" />
          ) : (
            <CopyIcon aria-hidden className="size-3" />
          )}
          {now?.worked === true ? "Copied" : "Copy settings"}
        </BarButton>
        <BarButton
          title="Back to look 2 and motion 2, dark, as you decided, without an alternative"
          onClick={onReset}
        >
          <RotateCcwIcon aria-hidden className="size-3" />
          Reset
        </BarButton>
      </span>
      <output className="rounded-md bg-frame-accent p-2 font-mono text-[0.6875rem] break-words select-all">
        {text}
      </output>
      {now?.worked === false ? <p>The browser didn't copy it: mark the text and copy it.</p> : null}
      <form
        className="flex gap-1.5"
        onSubmit={(event) => {
          event.preventDefault();
          setSaid(onPaste(pasted));
        }}
      >
        <input
          type="text"
          aria-label="Paste settings"
          placeholder="Paste settings"
          value={pasted}
          onChange={(event) => {
            setPasted(event.target.value);
            setSaid("");
          }}
          className="h-6 min-w-0 flex-1 rounded-md border border-frame-muted bg-frame px-2 font-mono text-[0.6875rem] placeholder:text-frame-muted"
        />
        <BarButton submits>
          <ClipboardPasteIcon aria-hidden className="size-3" />
          Apply
        </BarButton>
      </form>
      <output className="empty:hidden">{said}</output>
    </div>
  );
}
