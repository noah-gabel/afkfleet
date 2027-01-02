// The parts somebody fills in, switches or picks.
import { useState } from "react";

import { Card } from "../../parts/Card";
import { Choice, Segments, Switch, Tick } from "../../parts/choices";
import { Field } from "../../parts/Field";
import { PasswordInput, TextArea, TextInput } from "../../parts/inputs";
import { Select } from "../../parts/Select";

/** Every field: empty, filled in, wrong, switched off, and on a quiet ground. */
export function Fields() {
  return (
    <Card title="Fields">
      <div className="flex flex-col gap-3">
        <Field label="Name" hint="What your friends see.">
          {(props) => <TextInput {...props} placeholder="A player's name" />}
        </Field>
        <Field label="Wrong name" error="A name has 3 to 16 letters, digits or _.">
          {(props) => <TextInput {...props} defaultValue="Af" className="font-mono" />}
        </Field>
        <Field label="Password">
          {(props) => <PasswordInput {...props} toggleLabel="Show password" autoComplete="off" />}
        </Field>
        <Field label="Server">
          {(props) => (
            <Select {...props} defaultValue="survival">
              <option value="survival">Survival</option>
              <option value="skyblock">Skyblock</option>
            </Select>
          )}
        </Field>
        <Field label="Message">
          {(props) => <TextArea {...props} placeholder="What it says when it's back" />}
        </Field>
        <Field label="Switched off">
          {(props) => <TextInput {...props} disabled defaultValue="mc.example.com" />}
        </Field>
        <div className="surface-quiet p-3">
          <Field label="On a quiet ground">
            {(props) => <TextInput {...props} placeholder="Search" />}
          </Field>
        </div>
      </div>
    </Card>
  );
}

type Often = "minutes" | "hours" | "days";

/** Switches, ticks, and one of a few short values. */
export function Switches() {
  const [on, setOn] = useState(true);
  const [often, setOften] = useState<Often>("hours");
  return (
    <Card title="Switches">
      <div className="flex flex-col items-start gap-3">
        <div className="flex items-center gap-4">
          <Switch label="Eat by itself" on={on} onChange={setOn} />
          <Switch label="Sell by itself" on={!on} onChange={(next) => setOn(!next)} />
          <Switch label="Fish by itself" on={false} onChange={() => {}} disabled />
          <Switch label="Farm by itself" on onChange={() => {}} disabled />
        </div>
        <Tick defaultChecked>I've saved the codes</Tick>
        <Tick>Tell me when it's done</Tick>
        <Tick disabled>Not now</Tick>
        <Segments
          label="How often"
          values={[
            { value: "minutes", label: "Minutes" },
            { value: "hours", label: "Hours" },
            { value: "days", label: "Days" },
          ]}
          value={often}
          onChange={setOften}
        />
      </div>
    </Card>
  );
}

/** One of a few that say what they mean: they stand on the page, as a card's ground would hide them. */
export function Choices() {
  const [who, setWho] = useState<"me" | "all">("me");
  return (
    <fieldset aria-label="Who sees this bot" className="grid gap-2">
      <Choice
        title="Only me"
        about="Nobody else sees this bot."
        chosen={who === "me"}
        onChoose={() => setWho("me")}
      />
      <Choice
        title="Everybody in the fleet"
        about="They see it, and only you can change it."
        chosen={who === "all"}
        onChoose={() => setWho("all")}
      />
      <Choice title="A list of people" chosen={false} onChoose={() => {}} disabled />
    </fieldset>
  );
}
