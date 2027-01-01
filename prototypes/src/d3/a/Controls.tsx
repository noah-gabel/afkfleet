// The ten controls a job may ask for (D3-4, D3-10), one component each, and nothing else: a declaration
// says which and with what words, and this draws them. What gives something away is shown to somebody
// without Manage as set by the owner, and without its value.
import { LockIcon } from "lucide-react";
import { useState } from "react";
import { useManages } from "../../frame/rights";
import { listed } from "../../shared/format";
import { TimePicker } from "../../shared/time/TimePicker";
import { Button, Segmented, Switch } from "../../shared/ui";
import type { Schedule, TimeOfDay } from "../../shared/world/schedule";
import type { Post } from "../../shared/world/turnTypes";
import type { Bot } from "../../shared/world/types";
import type { JobSetup } from "../own";
import { AmountField, IntervalField, NumberField, PlayerField } from "../shared/fields";
import { ItemPicker, ItemWindow } from "../shared/ItemPicker";
import { PriceList } from "../shared/Prices";
import {
  type Control,
  type ControlOf,
  type Group,
  needsManage,
  settingOf,
  shownOf,
  withSetting,
} from "./declared";
import { PictureSlot } from "./JobSlot";
import { NextLine, ScheduleField } from "./ScheduleField";
import { SpotField } from "./SpotField";

/** Every setting of `group` that says something now, in the order it's declared. */
export function Controls({
  bot,
  setup,
  group,
  next,
  only,
  onChange,
}: {
  bot: Bot;
  setup: JobSetup;
  group: Group;
  /** What a time of day is for, before its next time: "Next payout". */
  next: string;
  /** Leaves out what stands elsewhere. */
  only?: (control: Control) => boolean;
  onChange: (setup: JobSetup) => void;
}) {
  const manages = useManages()(bot);
  const locked = (control: Control) => !manages && needsManage(control);
  const all = shownOf(setup, group).filter((control) => only?.(control) ?? true);
  // What hangs on a choice that's hidden would give it away.
  const hidden = all.filter(locked).map((control) => control.key);
  return all
    .filter((control) => control.while === undefined || !hidden.includes(control.while.key))
    .map((control) =>
      locked(control) ? (
        <Locked key={control.key} setup={setup} group={group} control={control} />
      ) : (
        <ControlField
          key={control.key}
          bot={bot}
          control={control}
          value={settingOf(setup, group, control.key)}
          next={next}
          onChange={(value) => onChange(withSetting(setup, group, control.key, value))}
        />
      ),
    );
}

/** A setting that's the owner's to change and to see. */
function Locked({ setup, group, control }: { setup: JobSetup; group: Group; control: Control }) {
  const value = settingOf(setup, group, control.key);
  const items = control.kind === "price" ? listed(Object.keys(value as object)) : "";
  return (
    <div data-name="set-by-owner" className="flex flex-col gap-1">
      <span className="text-note font-semibold">{control.label}</span>
      <span className="flex items-center gap-1.5 text-muted-foreground">
        <LockIcon aria-hidden className="size-3.5 shrink-0" />
        {items === "" ? "Set by its owner" : `${items}, each price set by its owner`}
      </span>
    </div>
  );
}

/** One control with its value. The value is what its kind says; `as` is where that's known. */
export function ControlField({
  bot,
  control,
  value,
  next,
  onChange,
}: {
  bot: Bot;
  control: Control;
  value: unknown;
  next: string;
  onChange: (value: unknown) => void;
}) {
  const { label, hint } = control;
  switch (control.kind) {
    case "switch":
      return (
        <SwitchRow label={label} about={control.about} on={value === true} onChange={onChange} />
      );
    case "number":
      return (
        <NumberField
          label={label}
          unit={control.unit}
          value={value as number}
          min={control.min}
          max={control.max}
          hint={hint}
          {...(control.step === undefined ? {} : { step: control.step })}
          {...(control.tooLow === undefined ? {} : { tooLow: control.tooLow })}
          onChange={onChange}
        />
      );
    case "amount":
      return <AmountField label={label} hint={hint} value={value as number} onChange={onChange} />;
    case "item":
      return <ItemField bot={bot} control={control} picked={namesOf(value)} onChange={onChange} />;
    case "price":
      return (
        <div className="flex flex-col gap-1.5">
          <span className="text-note font-semibold">{label}</span>
          <PriceList
            bot={bot}
            prices={value as Readonly<Record<string, number>>}
            onChange={onChange}
          />
          <p className="text-note text-muted-foreground empty:hidden">{hint}</p>
        </div>
      );
    case "time":
      return control.days ? (
        <ScheduleField label={label} what={next} schedule={value as Schedule} onChange={onChange} />
      ) : (
        <div className="flex flex-col items-start gap-3">
          <TimePicker label={label} value={value as TimeOfDay} onChange={onChange} />
          <NextLine
            what={next}
            schedule={{ days: "every", apart: 1, since: 0, chosen: [], at: value as TimeOfDay }}
          />
        </div>
      );
    case "duration":
      return (
        <DurationField
          label={label}
          hint={hint}
          unit={control.unit}
          value={value as number}
          onChange={onChange}
        />
      );
    case "choice":
      return (
        <div className="flex flex-col gap-1.5">
          <span className="text-note font-semibold">{label}</span>
          <span className="self-start">
            <Segmented
              label={label}
              values={control.options}
              value={value as string | null}
              onChange={onChange}
            />
          </span>
          <p className="text-note text-muted-foreground empty:hidden">{hint}</p>
        </div>
      );
    case "player":
      return <PlayerField label={label} hint={hint} value={value as string} onChange={onChange} />;
    case "spot":
      return (
        <SpotField
          bot={bot}
          label={label}
          block={control.block}
          post={value as Post | null}
          onChange={onChange}
        />
      );
  }
}

/** What an item control holds, one or several, as a list. */
const namesOf = (value: unknown): readonly string[] =>
  Array.isArray(value) ? value : typeof value === "string" ? [value] : [];

/** What `control` keeps for `names`. */
const keptOf = (control: ControlOf<"item">, names: readonly string[]) =>
  control.many ? names : (names.at(-1) ?? null);

/** The items that are picked, in slots, and the item window to change them. */
function ItemField({
  bot,
  control,
  picked,
  onChange,
}: {
  bot: Bot;
  control: ControlOf<"item">;
  picked: readonly string[];
  onChange: (value: unknown) => void;
}) {
  const [open, setOpen] = useState(false);
  return (
    <div data-name="item-field" className="flex flex-col gap-1.5">
      <span className="text-note font-semibold">{control.label}</span>
      <div className="flex flex-wrap items-center gap-2">
        {picked.slice(0, 4).map((name) => (
          <PictureSlot key={name} item={name} />
        ))}
        <span className="min-w-0 flex-1 basis-28">
          {picked.length === 0
            ? control.needed
              ? "Nothing yet"
              : "Whatever is in front of it"
            : picked.join(", ")}
        </span>
        <Button variant="outline" size="sm" onClick={() => setOpen(true)}>
          {picked.length === 0 ? "Pick" : "Change"}
        </Button>
      </div>
      {open ? (
        <ItemWindow
          bot={bot}
          title={control.asks.replace(/\bit\b/, bot.name)}
          picked={picked}
          single={!control.many}
          blocks={control.blocks}
          onDone={(names) => {
            setOpen(false);
            onChange(keptOf(control, names));
          }}
        />
      ) : null}
    </div>
  );
}

/** The same with the whole item window in the page: a step of a setup that's about nothing else. */
export function ItemStep({
  bot,
  control,
  value,
  onChange,
}: {
  bot: Bot;
  control: ControlOf<"item">;
  value: unknown;
  onChange: (value: unknown) => void;
}) {
  return (
    <ItemPicker
      bot={bot}
      blocks={control.blocks}
      picked={namesOf(value)}
      onChange={(names, last) => onChange(control.many ? names : last)}
    />
  );
}

/** How long, in the unit the setting has: minutes with hours and days, seconds, or milliseconds. */
function DurationField({
  label,
  hint,
  unit,
  value,
  onChange,
}: {
  label: string;
  hint: string | undefined;
  unit: "minutes" | "seconds" | "ms";
  value: number;
  onChange: (value: number) => void;
}) {
  switch (unit) {
    case "minutes":
      return (
        <IntervalField
          label={label}
          hint={hint}
          minutes={value}
          tooLow="At least 1 minute, so the bot gets on with its job."
          onChange={onChange}
        />
      );
    case "seconds":
      return (
        <NumberField
          label={label}
          hint={hint}
          unit={value === 1 ? "second" : "seconds"}
          value={value}
          min={1}
          max={3_600}
          onChange={onChange}
        />
      );
    case "ms":
      return (
        <NumberField
          label={label}
          hint={hint}
          unit="ms"
          value={value}
          min={50}
          max={60_000}
          step={100}
          onChange={onChange}
        />
      );
  }
}

/** A switch with its name and what it does. */
function SwitchRow({
  label,
  about,
  on,
  onChange,
}: {
  label: string;
  about: string;
  on: boolean;
  onChange: (on: boolean) => void;
}) {
  return (
    <div className="flex items-center gap-3 surface-card pad-card">
      <span className="flex min-w-0 flex-1 flex-col gap-0.5">
        <span className="font-semibold">{label}</span>
        <span className="text-note text-muted-foreground">{about}</span>
      </span>
      <Switch label={label} on={on} onChange={onChange} />
    </div>
  );
}
