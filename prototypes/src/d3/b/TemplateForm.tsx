// A template's settings as one form, drawn from what the template declares: a control for each type of
// field, under the label its author chose. The app adds nothing of its own to it, for better or worse.
import { PackageIcon } from "lucide-react";
import { useState } from "react";
import { listed } from "../../shared/format";
import { Sheet } from "../../shared/Sheet";
import { Button, Segmented, Switch } from "../../shared/ui";
import type { Bot } from "../../shared/world/types";
import type { FieldValue, Values } from "../own";
import { AmountField, IntervalField, NumberField, PlayerField } from "../shared/fields";
import { ItemWindow } from "../shared/ItemPicker";
import { PriceList } from "../shared/Prices";
import { spotWords } from "../shared/Spot";
import { lower } from "../shared/words";
import { type Field, isMissing, isSpot, itemsIn, pricesIn, type Template } from "./templates";

/** The template's author, as a remark: "by alex", "HugoSMP preset". */
export function authorMark(template: Template): string {
  return template.author === "alex" ? "by alex" : template.author;
}

export function TemplateForm({
  bot,
  template,
  values,
  submit,
  onSubmit,
  onBack,
  onRemove,
  onClose,
}: {
  bot: Bot;
  template: Template;
  values: Values;
  /** What the button that ends the form says. */
  submit: string;
  onSubmit: (values: Values) => void;
  onBack?: (() => void) | undefined;
  onRemove?: (() => void) | undefined;
  onClose: () => void;
}) {
  const [draft, setDraft] = useState(values);
  const [tried, setTried] = useState(false);
  const missing = template.fields.filter((field) => isMissing(field, draft));
  return (
    <Sheet
      name="template-form"
      title={`${template.name} for ${bot.name}`}
      mark={authorMark(template)}
      wide
      onClose={onClose}
      footer={
        <>
          {onBack === undefined ? null : (
            <Button variant="outline" onClick={onBack}>
              Back
            </Button>
          )}
          {onRemove === undefined ? null : (
            <Button variant="destructive" onClick={onRemove}>
              Remove
            </Button>
          )}
          <Button
            className="flex-1"
            onClick={() => {
              if (missing.length > 0) {
                setTried(true);
              } else {
                onSubmit(draft);
              }
            }}
          >
            {submit}
          </Button>
        </>
      }
    >
      <p className="text-muted-foreground">{template.about}</p>
      {template.fields.length === 0 ? <p>There's nothing to set.</p> : null}
      <Fields
        bot={bot}
        fields={template.fields}
        values={draft}
        missing={tried ? missing : []}
        onChange={(id, value) => setDraft((now) => ({ ...now, [id]: value }))}
      />
      {tried && missing.length > 0 ? (
        <p role="alert" className="tone-destructive tone-word">
          Still needed: {missing.map((field) => field.label).join(", ")}.
        </p>
      ) : null}
    </Sheet>
  );
}

export function Fields({
  bot,
  fields,
  values,
  missing,
  onChange,
}: {
  bot: Bot;
  fields: readonly Field[];
  values: Values;
  missing: readonly Field[];
  onChange: (id: string, value: FieldValue) => void;
}) {
  return (
    <div className="flex flex-col gap-4">
      {fields.map((field) => (
        <div
          data-name="form-field"
          key={field.id}
          className={
            missing.includes(field) ? "rounded-lg border border-destructive p-2.5" : undefined
          }
        >
          <FieldControl
            bot={bot}
            field={field}
            value={values[field.id]}
            onChange={(value) => onChange(field.id, value)}
          />
        </div>
      ))}
    </div>
  );
}

function FieldControl({
  bot,
  field,
  value,
  onChange,
}: {
  bot: Bot;
  field: Field;
  value: FieldValue | undefined;
  onChange: (value: FieldValue) => void;
}) {
  switch (field.type) {
    case "items":
      return <ItemsField bot={bot} field={field} value={value} onChange={onChange} />;
    case "prices":
      return (
        <Labelled field={field}>
          <PriceList bot={bot} prices={pricesIn(value)} onChange={onChange} />
        </Labelled>
      );
    case "position":
      return (
        <Labelled field={field}>
          <div className="flex flex-wrap items-center gap-2">
            <span className={isSpot(value) ? "font-mono" : "text-muted-foreground"}>
              {isSpot(value) ? spotWords(value) : "Not set"}
            </span>
            <Button
              variant="outline"
              size="sm"
              aria-label={`Use current position, ${field.label}`}
              onClick={() => onChange(bot.turns?.at ?? null)}
            >
              Use current position
            </Button>
          </div>
          <p className="text-note text-muted-foreground">
            So it can find its way back if it's pushed.
          </p>
        </Labelled>
      );
    case "interval":
      return (
        <IntervalField
          label={field.label}
          minutes={typeof value === "number" ? value : 1}
          hint={field.hint}
          onChange={onChange}
        />
      );
    case "number":
      return (
        <NumberField
          label={field.label}
          unit={field.unit}
          value={typeof value === "number" ? value : field.min}
          min={field.min}
          max={field.max}
          hint={field.hint}
          onChange={onChange}
        />
      );
    case "player":
      return (
        <PlayerField
          label={field.label}
          hint={field.hint}
          value={typeof value === "string" ? value : ""}
          onChange={onChange}
        />
      );
    case "amount":
      return (
        <AmountField
          label={field.label}
          hint={field.hint}
          value={typeof value === "number" ? value : 1}
          onChange={onChange}
        />
      );
    case "switch":
      return (
        <div className="flex items-center gap-3">
          <Switch label={field.label} on={value === true} onChange={onChange} />
          <span className="flex min-w-0 flex-col">
            <span className="text-note font-semibold">{field.label}</span>
            {field.hint === undefined ? null : (
              <span className="text-note text-muted-foreground">{field.hint}</span>
            )}
          </span>
        </div>
      );
    case "choice":
      return (
        <Labelled field={field}>
          <span className="self-start">
            <Segmented
              label={field.label}
              values={field.values}
              value={typeof value === "string" ? value : ""}
              onChange={onChange}
            />
          </span>
        </Labelled>
      );
  }
}

/** A label over a control that isn't one input. */
function Labelled({ field, children }: { field: Field; children: React.ReactNode }) {
  return (
    <div className="flex flex-col gap-1">
      <span className="text-note font-semibold">{field.label}</span>
      {children}
      {field.hint === undefined ? null : (
        <p className="text-note text-muted-foreground">{field.hint}</p>
      )}
    </div>
  );
}

function ItemsField({
  bot,
  field,
  value,
  onChange,
}: {
  bot: Bot;
  field: Field;
  value: FieldValue | undefined;
  onChange: (value: FieldValue) => void;
}) {
  const [picking, setPicking] = useState(false);
  const picked = itemsIn(value);
  return (
    <Labelled field={field}>
      <Button
        variant="outline"
        data-name="item-button"
        className="self-start"
        aria-label={`${field.label}: ${picked.length === 0 ? "none picked" : listed(picked)}`}
        onClick={() => setPicking(true)}
      >
        <PackageIcon aria-hidden />
        {picked.length === 0 ? "Pick items" : listed(picked)}
      </Button>
      {picking ? (
        <ItemWindow
          bot={bot}
          title={`${bot.name}: ${lower(field.label)}`}
          picked={picked}
          onDone={(next) => {
            onChange(next);
            setPicking(false);
          }}
        />
      ) : null}
    </Labelled>
  );
}
