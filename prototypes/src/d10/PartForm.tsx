// The form of one part of a job: a setting, a quick action, a sentence or a number. Both options use it: one in a
// window of its own, the other beside the page that's being built.
import { CheckIcon, CopyIcon, MinusCircleIcon, PlusIcon } from "lucide-react";
import { type ReactNode, useState } from "react";
import { ControlField } from "../d3/a/Controls";
import { type Control, needsManage } from "../d3/a/declared";
import { PictureSlot } from "../d3/a/JobSlot";
import { Field, INPUT, NumberField } from "../d3/shared/fields";
import { ItemWindow } from "../d3/shared/ItemPicker";
import { copyText } from "../frame/copy";
import { Help } from "../shared/Help";
import { Button, ChoiceCard, cx, Segmented, Select, Switch } from "../shared/ui";
import type { Bot } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { KeyField, Line, TextField } from "./fields";
import { ACTION_ICONS } from "./icons";
import { gives, type Part, surelyGives, usesOf, withGaps, withoutWhile } from "./parts";
import { pickable, useShelf } from "./shelf";
import { type Action, type ActionIcon, type Gap, isTask, type Made, type Off } from "./types";
import { keyOf, WANTS } from "./words";

export interface FormOf {
  bot: Bot;
  made: Made;
  change: (change: (made: Made) => Made) => void;
}

export function PartForm({
  part,
  onPart,
  ...form
}: FormOf & { part: Part; onPart: (part: Part) => void }) {
  const { made } = form;
  switch (part.is) {
    case "basics":
      return <Basics {...form} />;
    case "setting": {
      const control = made.settings.find(({ key }) => key === part.key);
      return control === undefined ? null : (
        <SettingForm {...form} control={control} onKey={(key) => onPart({ is: "setting", key })} />
      );
    }
    case "action": {
      const action = made.actions.find(({ key }) => key === part.key);
      return action === undefined ? null : (
        <ActionForm {...form} action={action} onKey={(key) => onPart({ is: "action", key })} />
      );
    }
    case "says":
      return <SaysForm {...form} of={part.key} onKey={(key) => onPart({ is: "says", key })} />;
    case "counts":
      return <CountsForm {...form} of={part.key} onKey={(key) => onPart({ is: "counts", key })} />;
    case "tasks":
      return <TasksForm {...form} />;
  }
}

/** Its picture, name and sentence, and whether it has a spot; for a task, when its turn comes. */
export function Basics({ bot, made, change }: FormOf) {
  const [picking, setPicking] = useState(false);
  const spot = made.settings.find(({ kind }) => kind === "spot");
  const has = spot?.kind === "spot" ? (spot.block ? "block" : "stand") : "none";
  return (
    <div data-name="basics-form" className="flex flex-col gap-3">
      <div className="flex items-start gap-3">
        <button
          type="button"
          data-name="change-picture"
          aria-label={`Its picture: ${made.picture}. Change it`}
          onClick={() => setPicking(true)}
          className="mt-5 flex shrink-0 flex-col items-center gap-0.5 rounded-lg"
        >
          <PictureSlot item={made.picture} />
          <span className="text-note text-primary">Change</span>
        </button>
        <div className="flex min-w-0 flex-1 flex-col gap-2.5">
          <TextField
            name="name-field"
            label="Name"
            most={24}
            value={made.name}
            placeholder={isTask(made) ? "Drop junk" : "Collect stars"}
            onChange={(name) => change((one) => ({ ...one, name }))}
          />
          <TextField
            name="line-field"
            label="What it does, in one sentence"
            most={70}
            value={made.line}
            placeholder={
              isTask(made)
                ? "Throws away what you chose."
                : "Fetches what the star vendor has for you."
            }
            onChange={(line) => change((one) => ({ ...one, line }))}
          />
        </div>
      </div>
      {isTask(made) ? (
        <div className="flex flex-col gap-1.5">
          <span className="text-note font-semibold">When its turn comes</span>
          {WANTS.map((one) => (
            <ChoiceCard
              key={one.value}
              title={one.label}
              about={one.about}
              chosen={made.wants === one.value}
              onChoose={() => change((was) => withWants(was, one.value))}
            />
          ))}
        </div>
      ) : (
        <div className="flex flex-col gap-1.5">
          <span className="flex items-center gap-1 text-note font-semibold">
            Does it have a spot?
            <Help about="A job's spot">
              A spot is where the job belongs. When the bot is somewhere else, the job waits: it
              clicks, sells and sends nothing until it's back. The app fills it in with where the
              bot is.
            </Help>
          </span>
          <span className="self-start">
            <Segmented
              label="Does it have a spot?"
              values={[
                { value: "none", label: "None" },
                { value: "stand", label: "Where it stands" },
                { value: "block", label: "The block it looks at" },
              ]}
              value={has}
              onChange={(next) =>
                change((one) => ({
                  ...one,
                  settings: [
                    ...one.settings.filter(({ kind }) => kind !== "spot"),
                    ...(next === "none"
                      ? []
                      : [
                          {
                            key: "spot",
                            label: next === "block" ? "The block" : "Its spot",
                            kind: "spot" as const,
                            block: next === "block",
                          },
                        ]),
                  ],
                }))
              }
            />
          </span>
        </div>
      )}
      {picking ? (
        <ItemWindow
          bot={bot}
          title="Which picture?"
          picked={[made.picture]}
          single
          onDone={([picture]) => {
            setPicking(false);
            if (picture !== undefined) {
              change((one) => ({ ...one, picture }));
            }
          }}
        />
      ) : null}
    </div>
  );
}

/** What its person sets for that is a setting like every other, and always there. */
function withWants(made: Made, wants: Made["wants"]): Made {
  const rest = made.settings.filter(({ key }) => key !== "every" && key !== "at");
  const more: Control[] =
    wants === "every"
      ? [{ key: "every", label: "Every", kind: "duration", unit: "minutes" }]
      : wants === "time"
        ? [{ key: "at", label: "At", kind: "time", days: false }]
        : [];
  return {
    ...made,
    wants,
    settings: [...rest, ...more],
    starts: { at: { hour: 18, minute: 0, zone: "Europe/Berlin" }, every: 10, ...made.starts },
  };
}

/** What the script calls it, to copy. */
function InScript({ code, about }: { code: string; about?: string }) {
  const [copied, setCopied] = useState(false);
  return (
    <div className="flex items-center gap-2 surface-quiet px-3 py-2">
      <span className="flex min-w-0 flex-1 flex-col">
        <span className="text-note text-muted-foreground">In the script</span>
        <code className="truncate font-mono text-xs">{code}</code>
        {about === undefined ? null : (
          <span className="text-note text-muted-foreground">{about}</span>
        )}
      </span>
      <Button
        variant="ghost"
        size="icon-sm"
        aria-label={copied ? "Copied" : `Copy ${code}`}
        onClick={() => void copyText(code).then(setCopied)}
      >
        {copied ? <CheckIcon aria-hidden /> : <CopyIcon aria-hidden />}
      </Button>
    </div>
  );
}

/** How a setting's value comes to the script. */
function comesAs(control: Control): string {
  switch (control.kind) {
    case "item":
      return control.many ? "A list of item IDs" : "An item's ID";
    case "price":
      return "A map: each item's ID with its price";
    case "switch":
      return "true or false";
    case "duration":
      return "In milliseconds, whatever unit it's set in";
    case "time":
      return "A text like 18:00";
    case "choice":
      return control.options.map(({ value }) => `"${value}"`).join(" or ");
    case "number":
    case "amount":
      return "A whole number";
    case "player":
      return "A name; it goes into a message, never into the chat by itself";
    case "spot":
      return "The app looks after it";
  }
}

function SettingForm({
  bot,
  made,
  change,
  control,
  onKey,
}: FormOf & { control: Control; onKey: (key: string) => void }) {
  const { key } = control;
  const isTurn = isTask(made) && (key === "every" || key === "at");
  const set = (more: Partial<Record<string, unknown>>) =>
    change((one) => ({
      ...one,
      settings: one.settings.map((each) =>
        each.key === key ? ({ ...each, ...more } as Control) : each,
      ),
    }));
  const rename = (label: string) => {
    const taken = made.settings.filter((one) => one.key !== key).map((one) => one.key);
    const isUsed = usesOf(made, `settings.${key}`) > 0 || isTurn;
    const next = isUsed || label.trim() === "" ? key : keyOf(label, taken);
    change((one) => ({
      ...one,
      settings: one.settings.map((each) =>
        each.key === key
          ? { ...each, key: next, label }
          : each.while?.key === key
            ? { ...each, while: { ...each.while, key: next } }
            : each,
      ),
      starts: Object.fromEntries(
        Object.entries(one.starts).map(([of, value]) => [of === key ? next : of, value]),
      ),
      actions: one.actions.map((each) => ({
        ...each,
        off: each.off.map((off) =>
          "setting" in off && off.setting === key ? { ...off, setting: next } : off,
        ),
      })),
    }));
    if (next !== key) {
      onKey(next);
    }
  };
  const choices = made.settings.filter((one) => one.kind === "choice" && one.key !== key);
  const on = choices.find((one) => one.key === control.while?.key);
  const always = needsManage({ ...control, gives: undefined } as unknown as Control);
  return (
    <>
      <div data-name="setting-live" className="flex flex-col gap-1.5">
        <span className="text-note text-muted-foreground">
          What a friend sees. What you set here is what it begins with.
        </span>
        <div className="surface-card pad-card">
          <ControlField
            bot={bot}
            control={control}
            value={made.starts[key] ?? null}
            next="Next"
            onChange={(value) =>
              change((one) => ({ ...one, starts: { ...one.starts, [key]: value } }))
            }
          />
        </div>
      </div>
      <TextField label="Name" most={40} value={control.label} onChange={rename} />
      <TextField
        label="A short help text"
        most={120}
        value={control.kind === "switch" ? control.about : (control.hint ?? "")}
        placeholder="Only if the name doesn't say it all"
        onChange={(text) => set(control.kind === "switch" ? { about: text } : { hint: text })}
      />
      <KindFields control={control} set={set} />
      {choices.length === 0 || isTurn ? null : (
        <Line label="Shown" about="A setting nobody needs now isn't there.">
          <Select
            label="Shown"
            hideLabel
            value={control.while === undefined ? "" : `${control.while.key}=${control.while.is}`}
            onChange={({ target }) => {
              const [of, is] = target.value.split("=");
              if (of === undefined || is === undefined) {
                change((one) => ({
                  ...one,
                  settings: one.settings.map((each) =>
                    each.key === key ? withoutWhile(each) : each,
                  ),
                }));
              } else {
                set({ while: { key: of, is } });
              }
            }}
          >
            <option value="">Always</option>
            {choices.flatMap((one) =>
              one.kind === "choice"
                ? one.options.map((option) => (
                    <option key={`${one.key}=${option.value}`} value={`${one.key}=${option.value}`}>
                      Only with “{one.label}”: {option.label}
                    </option>
                  ))
                : [],
            )}
          </Select>
        </Line>
      )}
      {on?.kind === "choice" && on.options.every(({ value }) => value !== control.while?.is) ? (
        <p className="text-note tone-warning tone-word">That choice is gone, so nobody sees it.</p>
      ) : null}
      {isTurn ? null : (
        <Line
          label="Only its owner changes it"
          about={
            always
              ? "Always so for a player, an amount and prices: they say who gets what."
              : "For what says when or how much is given away."
          }
        >
          <Switch
            label="Only its owner changes it"
            on={needsManage(control)}
            disabled={always}
            onChange={(next) => set({ gives: next ? true : undefined })}
          />
        </Line>
      )}
      {made.does === "script" ? (
        <InScript code={`settings.${key}`} about={comesAs(control)} />
      ) : null}
    </>
  );
}

const SMALL = "w-24 font-mono";
/** A number without steps, for a limit. */
function Limit({
  label,
  value,
  onChange,
}: {
  label: string;
  value: number;
  onChange: (value: number) => void;
}) {
  const [draft, setDraft] = useState<string | null>(null);
  return (
    <Field name="limit-field" label={label}>
      {({ id }) => (
        <input
          id={id}
          type="text"
          inputMode="numeric"
          value={draft ?? String(value)}
          onChange={({ target }) => {
            const next = target.value.replace(/[^\d-]/g, "");
            setDraft(next);
            if (/^-?\d+$/.test(next)) {
              onChange(Number(next));
            }
          }}
          onBlur={() => setDraft(null)}
          className={cx(INPUT, SMALL)}
        />
      )}
    </Field>
  );
}

export { Limit };

/** What only this kind has: limits, a unit, its choices. */
function KindFields({
  control,
  set,
}: {
  control: Control;
  set: (more: Record<string, unknown>) => void;
}) {
  switch (control.kind) {
    case "number":
      return (
        <div className="flex flex-wrap gap-3">
          <Limit label="From" value={control.min} onChange={(min) => set({ min })} />
          <Limit label="To" value={control.max} onChange={(max) => set({ max })} />
          <div className="w-32">
            <TextField
              label="Unit"
              most={12}
              value={control.unit}
              placeholder="blocks"
              onChange={(unit) => set({ unit })}
            />
          </div>
        </div>
      );
    case "duration":
      return (
        <Line label="Counted in">
          <Segmented
            label="Counted in"
            values={[
              { value: "minutes", label: "minutes" },
              { value: "seconds", label: "seconds" },
              { value: "ms", label: "ms" },
            ]}
            value={control.unit}
            onChange={(unit) => set({ unit })}
          />
        </Line>
      );
    case "item":
      return (
        <>
          <TextField
            label="The question over the items"
            most={60}
            value={control.asks}
            onChange={(asks) => set({ asks })}
          />
          <Line label="How many">
            <Segmented
              label="How many"
              values={[
                { value: "many", label: "Several" },
                { value: "one", label: "One" },
              ]}
              value={control.many ? "many" : "one"}
              onChange={(next) => set({ many: next === "many" })}
            />
          </Line>
          <Line label="Only blocks" about="What a bot can mine or place.">
            <Switch
              label="Only blocks"
              on={control.blocks}
              onChange={(blocks) => set({ blocks })}
            />
          </Line>
          <Line label="It can't begin without one">
            <Switch
              label="It can't begin without one"
              on={control.needed}
              onChange={(needed) => set({ needed })}
            />
          </Line>
        </>
      );
    case "price":
      return (
        <TextField
          label="The question over the items"
          most={60}
          value={control.asks}
          onChange={(asks) => set({ asks })}
        />
      );
    case "time":
      return (
        <Line label="With its days" about="Every day, every few days, or on weekdays.">
          <Switch label="With its days" on={control.days} onChange={(days) => set({ days })} />
        </Line>
      );
    case "choice":
      return (
        <fieldset className="flex flex-col gap-1.5">
          <legend className="text-note font-semibold">What there is to choose</legend>
          {control.options.map((option, at) => (
            <span key={option.value} className="flex items-start gap-1.5">
              <span className="min-w-0 flex-1">
                <TextField
                  label={`Choice ${at + 1}`}
                  hideLabel
                  most={32}
                  value={option.label}
                  onChange={(label) =>
                    set({
                      options: control.options.map((one) =>
                        one.value === option.value ? { ...one, label } : one,
                      ),
                    })
                  }
                />
              </span>
              <code className="mt-2 w-20 truncate text-right font-mono text-xs text-muted-foreground">
                {option.value}
              </code>
              <Button
                variant="ghost"
                size="icon"
                aria-label={`Take “${option.label}” away`}
                disabled={control.options.length <= 2}
                onClick={() =>
                  set({ options: control.options.filter((one) => one.value !== option.value) })
                }
              >
                <MinusCircleIcon aria-hidden />
              </Button>
            </span>
          ))}
          {control.options.length >= 5 ? null : (
            <Button
              variant="ghost"
              size="sm"
              className="-ml-1 self-start"
              onClick={() =>
                set({
                  options: [
                    ...control.options,
                    {
                      value: keyOf(
                        "choice",
                        control.options.map(({ value }) => value),
                      ),
                      label: "",
                    },
                  ],
                })
              }
            >
              <PlusIcon aria-hidden />
              Another choice
            </Button>
          )}
        </fieldset>
      );
    default:
      return null;
  }
}

/** The ways a quick action can be out of reach, and which setting each is about. */
function OffFields({
  made,
  action,
  set,
}: {
  made: Made;
  action: Action;
  set: (more: Partial<Action>) => void;
}) {
  const items = made.settings.filter(({ kind }) => kind === "item" || kind === "price");
  const all = made.settings.filter(({ kind }) => ["item", "price", "player"].includes(kind));
  const find = (when: Off["when"]) => action.off.find((one) => one.when === when);
  const put = (when: Off["when"], next: Off | null) =>
    set({
      off: [...action.off.filter((one) => one.when !== when), ...(next === null ? [] : [next])],
    });
  const row = (when: Off["when"], label: string, first: Off | null, children?: ReactNode) =>
    first === null ? null : (
      <div key={when} className="flex flex-wrap items-center gap-2">
        <Switch
          label={label}
          on={find(when) !== undefined}
          onChange={(on) => put(when, on ? first : null)}
        />
        <span className="min-w-0 flex-1 basis-36">{label}</span>
        {find(when) === undefined ? null : children}
      </div>
    );
  const pick = (when: "without" | "unset", of: typeof items) => {
    const now = find(when);
    return of.length < 2 || now === undefined || !("setting" in now) ? null : (
      <Select
        label="Which setting"
        hideLabel
        value={now.setting}
        onChange={({ target }) => put(when, { when, setting: target.value })}
      >
        {of.map((one) => (
          <option key={one.key} value={one.key}>
            {one.label}
          </option>
        ))}
      </Select>
    );
  };
  const [item] = items;
  const [some] = all;
  const soon = find("soon");
  return (
    <fieldset className="flex flex-col gap-2">
      <legend className="mb-1.5 flex items-center gap-1 text-note font-semibold">
        When it can't be pressed
        <Help about="When it can't be pressed">
          While the bot isn't online, and while the action already runs, it never can. The button
          then says why.
        </Help>
      </legend>
      {row(
        "without",
        item === undefined ? "" : `It carries nothing of “${item.label}”`,
        item === undefined ? null : { when: "without", setting: item.key },
        pick("without", items),
      )}
      {row(
        "unset",
        some === undefined ? "" : `“${some.label}” isn't set`,
        some === undefined ? null : { when: "unset", setting: some.key },
        pick("unset", all),
      )}
      {row(
        "off-spot",
        "The bot isn't on its spot",
        made.settings.some(({ kind }) => kind === "spot") ? { when: "off-spot" } : null,
      )}
      {row(
        "soon",
        "It was just pressed",
        { when: "soon", seconds: 30 },
        soon?.when === "soon" ? (
          <NumberField
            label="For how long"
            hideLabel
            unit="seconds"
            value={soon.seconds}
            min={1}
            max={3_600}
            step={10}
            onChange={(seconds) => put("soon", { when: "soon", seconds })}
          />
        ) : null,
      )}
    </fieldset>
  );
}

const ICON_IDS = Object.keys(ACTION_ICONS) as ActionIcon[];

function ActionForm({
  made,
  change,
  action,
  onKey,
}: FormOf & { action: Action; onKey: (key: string) => void }) {
  const { world } = useWorld();
  useShelf();
  const set = (more: Partial<Action>) =>
    change((one) => ({
      ...one,
      actions: one.actions.map((each) => (each.key === action.key ? { ...each, ...more } : each)),
    }));
  const isUsed = usesOf(made, `"${action.key}"`) > 0;
  const tasks = [
    { id: "payout", name: "Pay out" },
    { id: "eat", name: "Eat" },
    { id: "stars", name: "Stars to spawners" },
    ...pickable(world.me, "task").map(({ now }) => ({ id: now.id as string, name: now.name })),
  ].filter(({ id }) => made.tasks.includes(id));
  const { runs } = action;
  const hasPart = /\bfn on_press\b/.test(made.script);
  return (
    <>
      <TextField
        label="What the button says"
        most={24}
        value={action.label}
        placeholder="Collect now"
        onChange={(label) => {
          const taken = made.actions.filter(({ key }) => key !== action.key).map(({ key }) => key);
          const key = isUsed || label.trim() === "" ? action.key : keyOf(label, taken);
          set({ label, key });
          if (key !== action.key) {
            onKey(key);
          }
        }}
      />
      <fieldset className="flex flex-col gap-1.5">
        <legend className="mb-1.5 text-note font-semibold">Its icon</legend>
        <span className="flex flex-wrap gap-1.5">
          {ICON_IDS.map((id) => {
            const { Icon, name } = ACTION_ICONS[id];
            return (
              <button
                key={id}
                type="button"
                aria-label={name}
                aria-pressed={action.icon === id}
                onClick={() => set({ icon: id })}
                className="flex size-9 items-center justify-center surface-choice"
              >
                <Icon aria-hidden className="size-4" />
              </button>
            );
          })}
        </span>
      </fieldset>
      <div className="flex flex-col gap-1.5">
        <span className="text-note font-semibold">What it runs</span>
        {made.does === "script" ? (
          <ChoiceCard
            title="A part of the script"
            about="You write what happens in on_press."
            chosen={runs.do === "part"}
            onChoose={() => set({ runs: { do: "part" } })}
          />
        ) : null}
        <ChoiceCard
          title="A message"
          about={
            made.messages.length === 0
              ? "The job has none yet. You write them under “What it does”."
              : "It types one of the job's messages."
          }
          chosen={runs.do === "message"}
          onChoose={() => set({ runs: { do: "message", key: made.messages[0]?.key ?? "" } })}
        />
        <ChoiceCard
          title="A background task, now"
          about={
            tasks.length === 0
              ? "None may run beside this job yet."
              : "It gets the bot's next turn."
          }
          chosen={runs.do === "task"}
          onChoose={() => set({ runs: { do: "task", id: tasks[0]?.id ?? "" } })}
        />
        {runs.do === "message" && made.messages.length > 0 ? (
          <Select
            label="Which message"
            value={runs.key}
            onChange={({ target }) => set({ runs: { do: "message", key: target.value } })}
          >
            {made.messages.map(({ key, text }) => (
              <option key={key} value={key}>
                {text}
              </option>
            ))}
          </Select>
        ) : null}
        {runs.do === "task" && tasks.length > 0 ? (
          <Select
            label="Which one"
            value={runs.id}
            onChange={({ target }) => set({ runs: { do: "task", id: target.value } })}
          >
            {tasks.map(({ id, name }) => (
              <option key={id} value={id}>
                {name}
              </option>
            ))}
          </Select>
        ) : null}
        {runs.do === "part" && made.does === "script" ? (
          hasPart ? (
            <InScript code={`fn on_press(key) { … "${action.key}" … }`} />
          ) : (
            <Button
              data-name="write-on-press"
              variant="outline"
              size="sm"
              className="self-start"
              onClick={() => change((one) => withPress(one, action))}
            >
              <PlusIcon aria-hidden />
              Put that part into the script
            </Button>
          )
        ) : null}
      </div>
      <OffFields made={made} action={action} set={set} />
      <Line
        label="It gives something away"
        about={
          surelyGives(made, action)
            ? "Always so here: it sends money or items. Only somebody with Manage may press it."
            : "Then only somebody with Manage may press it."
        }
      >
        <Switch
          label="It gives something away"
          on={gives(made, action)}
          disabled={surelyGives(made, action)}
          onChange={(gives) => set({ gives })}
        />
      </Line>
    </>
  );
}

const withPress = (made: Made, { key, label }: Action): Made => ({
  ...made,
  script: `${made.script.trimEnd()}\n\n// Somebody pressed a quick action.\nfn on_press(key) {\n    if key == "${key}" {\n        log.info("${label === "" ? key : label}");\n    }\n}\n`,
});

const GAPS: readonly { value: Gap; label: string }[] = [
  { value: "number", label: "Number" },
  { value: "money", label: "Money" },
  { value: "item", label: "Item" },
  { value: "down", label: "Time left" },
];

function SaysForm({
  made,
  change,
  of,
  onKey,
}: FormOf & { of: string; onKey: (key: string) => void }) {
  const one = made.says.find(({ key }) => key === of);
  if (one === undefined) {
    return null;
  }
  const set = (next: typeof one) =>
    change((was) => ({ ...was, says: was.says.map((each) => (each.key === of ? next : each)) }));
  const gaps = Object.entries(one.gaps);
  return (
    <>
      <TextField
        label="What the bot's page says"
        most={60}
        value={one.text}
        placeholder="Next round in {time}"
        hint="What changes stands in braces: {time}, {many}."
        onChange={(text) => set(withGaps(one, text))}
      />
      {gaps.map(([gap, is]) => (
        <Line
          key={gap}
          label={`{${gap}}`}
          about={is === "down" ? "The app counts it down by itself." : undefined}
        >
          <Segmented
            label={`What {${gap}} is`}
            values={GAPS}
            value={is}
            onChange={(next) => set({ ...one, gaps: { ...one.gaps, [gap]: next } })}
          />
        </Line>
      ))}
      <KeyField
        value={one.key}
        taken={made.says.filter(({ key }) => key !== of).map(({ key }) => key)}
        what={`status.show("${one.key}"${gaps.length === 0 ? "" : `, #{ ${gaps.map(([gap]) => `${gap}: …`).join(", ")} }`});`}
        onChange={(key) => {
          set({ ...one, key });
          onKey(key);
        }}
      />
    </>
  );
}

function CountsForm({
  made,
  change,
  of,
  onKey,
}: FormOf & { of: string; onKey: (key: string) => void }) {
  const one = made.counts.find(({ key }) => key === of);
  if (one === undefined) {
    return null;
  }
  const set = (next: typeof one) =>
    change((was) => ({
      ...was,
      counts: was.counts.map((each) => (each.key === of ? next : each)),
    }));
  return (
    <>
      <TextField
        label="What it's called"
        most={24}
        value={one.label}
        placeholder="Stars today"
        hint="It begins at 0 every day."
        onChange={(label) => set({ ...one, label })}
      />
      <Line label="It counts">
        <Segmented
          label="It counts"
          values={[
            { value: "count", label: "Things" },
            { value: "money", label: "Money" },
          ]}
          value={one.is}
          onChange={(is) => set({ ...one, is })}
        />
      </Line>
      <KeyField
        value={one.key}
        taken={made.counts.filter(({ key }) => key !== of).map(({ key }) => key)}
        what={`count.add("${one.key}", 1);`}
        onChange={(key) => {
          set({ ...one, key });
          onKey(key);
        }}
      />
    </>
  );
}

const OURS_BESIDE = [
  { id: "payout", name: "Pay out", item: "Emerald", line: "Sends the money to somebody." },
  { id: "eat", name: "Eat", item: "Bread", line: "Eats when it's hungry." },
  {
    id: "stars",
    name: "Stars to spawners",
    item: "Star shard",
    line: "Buys spawners for its stars.",
  },
] as const;

/** Which background tasks may run beside the job: ours, and those somebody made. */
export function TasksForm({ made, change }: FormOf) {
  const { world } = useWorld();
  useShelf();
  const all = [
    ...OURS_BESIDE.map((one) => ({ ...one, id: one.id as string })),
    ...pickable(world.me, "task").map(({ now }) => ({
      id: now.id as string,
      name: now.name,
      item: now.picture,
      line: now.line,
    })),
  ];
  return (
    <ul className="-my-1 rule-y">
      {all.map(({ id, name, item, line }) => (
        <li key={id} className="flex items-center gap-3 py-2">
          <PictureSlot item={item} />
          <span className="flex min-w-0 flex-1 flex-col">
            <span className="font-semibold">{name}</span>
            <span className="truncate text-note text-muted-foreground">{line}</span>
          </span>
          <Switch
            label={`${name} may run beside it`}
            on={made.tasks.includes(id)}
            onChange={(on) =>
              change((one) => ({
                ...one,
                tasks: on ? [...one.tasks, id] : one.tasks.filter((each) => each !== id),
              }))
            }
          />
        </li>
      ))}
    </ul>
  );
}
