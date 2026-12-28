// The tuning panel's part "The bot's page", in D4 alone: what the user has to say about the page, each as a
// switch in the running app. The three options read the same ones.
import { useId } from "react";
import {
  inSidebar,
  type PageSwitches,
  SWITCHES,
  type SwitchId,
  VALUE_IDS,
  VALUE_NAMES,
  type ValueId,
} from "./page";

/** Each switch with its question, and what each of its values is called. */
const QUESTIONS: { readonly [K in SwitchId]: { title: string; names: Record<string, string> } } = {
  editions: {
    title: "The edition's badge",
    names: { always: "Always", both: "Only with both editions" },
  },
  moving: { title: "Moving an item needs", names: { control: "Control", manage: "Manage" } },
  busy: {
    title: "When the job is using the inventory",
    names: {
      wait: "The move waits",
      refuse: "The move is refused",
      pause: "The job is paused",
    },
  },
  place: {
    title: "Where it stands",
    names: { sight: "Always in sight", asked: "Behind a button" },
  },
  stopped: {
    title: "A stopped bot shows",
    names: { gone: "That it isn't online", last: "What it last carried" },
  },
  viewers: {
    title: "The live view on a shared bot",
    names: { manage: "Needs Manage", everyone: "For everyone who sees the bot" },
  },
  view: { title: "The live view opens", names: { off: "Off", on: "On" } },
  ground: {
    title: "The view's ground",
    names: { moving: "Moving", dark: "Dark", bright: "Bright" },
  },
  vitals: { title: "Health and hunger on the cards", names: { on: "On", off: "Off" } },
};

export function PageGroup({
  page,
  onChange,
}: {
  page: PageSwitches;
  onChange: (page: PageSwitches) => void;
}) {
  const one = <K extends SwitchId>(key: K) => (
    <Switch
      key={key}
      title={QUESTIONS[key].title}
      names={QUESTIONS[key].names}
      values={SWITCHES[key]}
      value={page[key]}
      onChange={(value) => onChange({ ...page, [key]: value })}
    />
  );
  return (
    <>
      <Values
        title="Values on the page"
        on={page.values}
        onChange={(values) => onChange({ ...page, values })}
      />
      <Values
        title="Values on a card of the overview"
        on={page.cards}
        onChange={(cards) => onChange({ ...page, cards })}
      />
      {(Object.keys(QUESTIONS) as SwitchId[]).map(one)}
    </>
  );
}

function Values({
  title,
  on,
  onChange,
}: {
  title: string;
  on: readonly ValueId[];
  onChange: (on: readonly ValueId[]) => void;
}) {
  const id = useId();
  return (
    <fieldset aria-labelledby={id} className="flex flex-col gap-1">
      <span id={id} className="text-frame-muted">
        {title}
      </span>
      <span className="grid grid-cols-3 gap-x-2 gap-y-1">
        {VALUE_IDS.map((value) => (
          <label key={value} className="flex items-center gap-1.5 whitespace-nowrap">
            <input
              type="checkbox"
              data-value={value}
              checked={on.includes(value)}
              onChange={(event) =>
                onChange(
                  inSidebar(
                    event.target.checked ? [...on, value] : on.filter((one) => one !== value),
                  ),
                )
              }
              className="size-3.5 accent-frame-muted"
            />
            {VALUE_NAMES[value]}
          </label>
        ))}
      </span>
    </fieldset>
  );
}

/** A question with a few answers, each a button. `disabled`: it changes nothing where one is now. */
export function Switch({
  title,
  names,
  values,
  value,
  disabled = false,
  onChange,
}: {
  title: string;
  names: Record<string, string>;
  values: readonly string[];
  value: string;
  disabled?: boolean;
  onChange: (value: string) => void;
}) {
  const id = useId();
  return (
    <fieldset
      aria-labelledby={id}
      disabled={disabled}
      className="flex flex-col gap-1 disabled:opacity-60"
    >
      <span id={id} className="text-frame-muted">
        {title}
      </span>
      <span className="flex flex-wrap gap-0.5">
        {values.map((one) => (
          <button
            key={one}
            type="button"
            aria-pressed={one === value}
            onClick={() => onChange(one)}
            className="h-6 rounded-md px-2 whitespace-nowrap enabled:hover:bg-frame-accent aria-pressed:bg-frame-foreground aria-pressed:font-semibold aria-pressed:text-frame"
          >
            {names[one]}
          </button>
        ))}
      </span>
    </fieldset>
  );
}
