// What a script may send, read and write, and what holds it back: each list in a window, and each entry of it in
// one of its own. A script can send nothing that isn't here (D3's rule for what leaves the bot).
import { useState } from "react";
import { PictureSlot } from "../d3/a/JobSlot";
import { NumberField } from "../d3/shared/fields";
import { ItemWindow } from "../d3/shared/ItemPicker";
import { Help } from "../shared/Help";
import { Sheet } from "../shared/Sheet";
import { Button, ChoiceCard, Segmented, Select } from "../shared/ui";
import { AddButton, KeyField, Line, Nothing, Ordered, TextField, WordsField } from "./fields";
import { type FormOf, Limit } from "./PartForm";
import { usesOf } from "./parts";
import type { Capture, Made, Message, Reply, Sign, Value } from "./types";
import { gapsOf, keyOf, newCapture, newValue, withText } from "./words";

export type Declared = "messages" | "replies" | "signs" | "safety";
const TITLES = {
  messages: "Messages it may send",
  replies: "Lines it reads in the chat",
  signs: "Signs it may write",
  safety: "What holds it back",
} as const;
const ABOUT = {
  messages:
    "Everything this job may type: commands and chat. The script picks one and fills its gaps, and can send nothing else.",
  replies:
    "What the server answers. The script waits for one of these lines and gets what changes in it.",
  signs: "What it may write on a sign, line by line.",
} as const;

export function DeclaredSheet({
  of,
  onClose,
  ...form
}: FormOf & { of: Declared; onClose: () => void }) {
  const { made, change } = form;
  const [open, setOpen] = useState<string | null>(null);
  const footer = (
    <Button className="flex-1" onClick={onClose}>
      Done
    </Button>
  );
  if (of === "safety") {
    return (
      <Sheet name="safety" title={TITLES.safety} onClose={onClose} footer={footer}>
        <Safety {...form} />
      </Sheet>
    );
  }
  const all: readonly (Message | Reply | Sign)[] = made[of];
  const begin = () => {
    const key = keyOf(
      { messages: "message", replies: "reply", signs: "sign" }[of],
      all.map((one) => one.key),
    );
    change((one) =>
      of === "messages"
        ? { ...one, messages: [...one.messages, { key, text: "", values: [] }] }
        : of === "replies"
          ? { ...one, replies: [...one.replies, { key, text: "", always: false, captures: [] }] }
          : { ...one, signs: [...one.signs, { key, lines: ["", "", "", ""], values: [] }] },
    );
    setOpen(key);
  };
  const shown = all.find(({ key }) => key === open);
  return (
    <Sheet name={`declared-${of}`} title={TITLES[of]} onClose={onClose} footer={footer}>
      <p className="text-muted-foreground">{ABOUT[of]}</p>
      <div className="flex flex-col gap-1">
        {all.length === 0 ? (
          <Nothing>None yet.</Nothing>
        ) : (
          <Ordered
            rows={all.map((one) => {
              const text = "lines" in one ? one.lines.filter(Boolean).join(" / ") : one.text;
              return {
                key: one.key,
                title: text === "" ? "Nothing in it yet" : text,
                value: one.key,
              };
            })}
            onOpen={setOpen}
            onOrder={(keys) =>
              change((one) => ({
                ...one,
                [of]: (one[of] as readonly { key: string }[]).toSorted(
                  (a, b) => keys.indexOf(a.key) - keys.indexOf(b.key),
                ),
              }))
            }
          />
        )}
        <AddButton name={`add-${of}`} onClick={begin}>
          {of === "messages" ? "Add a message" : of === "replies" ? "Add a line" : "Add a sign"}
        </AddButton>
      </div>
      {shown === undefined ? null : (
        <Sheet
          name="declared-entry"
          title={{ messages: "A message", replies: "A line it reads", signs: "A sign" }[of]}
          onClose={() => setOpen(null)}
          footer={
            <>
              <Button
                variant="destructive"
                onClick={() => {
                  setOpen(null);
                  change((one) => ({
                    ...one,
                    [of]: (one[of] as readonly { key: string }[]).filter(
                      ({ key }) => key !== shown.key,
                    ),
                  }));
                }}
              >
                Remove
              </Button>
              <Button className="flex-1" onClick={() => setOpen(null)}>
                Done
              </Button>
            </>
          }
        >
          <Entry {...form} of={of} one={shown} onKey={setOpen} />
        </Sheet>
      )}
    </Sheet>
  );
}

/** Commands the fleet calls harmless: whoever has Control may pick a job that sends them. */
const HARMLESS = /^\/(?:sell|balance|bal|home|spawn|stars|ah|auction|shop|menu)\b/;

function Entry({
  made,
  change,
  of,
  one,
  onKey,
}: FormOf & {
  of: Exclude<Declared, "safety">;
  one: Message | Reply | Sign;
  onKey: (key: string) => void;
}) {
  const set = (next: Message | Reply | Sign) => {
    change((was) => ({
      ...was,
      [of]: (was[of] as readonly { key: string }[]).map((each) =>
        each.key === one.key ? next : each,
      ),
    }));
    if (next.key !== one.key) {
      onKey(next.key);
    }
  };
  const taken = (made[of] as readonly { key: string }[])
    .filter(({ key }) => key !== one.key)
    .map(({ key }) => key);
  const call = { messages: "chat.send", replies: "chat.expect", signs: "sign.write" }[of];
  const gaps = "captures" in one ? [] : one.values.filter(({ is }) => is !== "setting");
  const key = (
    <KeyField
      value={one.key}
      taken={taken}
      what={`${call}("${one.key}"${of === "replies" ? ", 10000" : gaps.length === 0 ? "" : `, #{ ${gaps.map(({ name }) => `${name}: …`).join(", ")} }`});${usesOf(made, `"${one.key}"`) === 0 ? "  not used yet" : ""}`}
      onChange={(next) => set({ ...one, key: next })}
    />
  );
  if ("lines" in one) {
    const { lines } = one;
    return (
      <>
        <div className="flex flex-col gap-1.5">
          <span className="text-note font-semibold">What's on the sign</span>
          {lines.map((line, at) => (
            <TextField
              // biome-ignore lint/suspicious/noArrayIndexKey: a sign has four lines, each at its place
              key={at}
              label={`Line ${at + 1}`}
              hideLabel
              mono
              most={15}
              value={line}
              placeholder={`Line ${at + 1}`}
              onChange={(text) => {
                const next = lines.map((each, n) =>
                  n === at ? text : each,
                ) as unknown as Sign["lines"];
                set({
                  ...one,
                  lines: next,
                  values: gapsOf(next.join(" ")).map(
                    (name) => one.values.find((each) => each.name === name) ?? newValue(name),
                  ),
                });
              }}
            />
          ))}
          <span className="text-note text-muted-foreground">
            What changes stands in braces: {"{price}"}.
          </span>
        </div>
        <ValuesFields
          made={made}
          values={one.values}
          onChange={(values) => set({ ...one, values })}
        />
        {key}
      </>
    );
  }
  if ("captures" in one) {
    return (
      <>
        <TextField
          label="The line, as the server writes it"
          mono
          most={120}
          value={one.text}
          placeholder="You sold {many} items for {money}"
          hint="Put a name in braces where something changes: {money}."
          onChange={(text) =>
            set({
              ...one,
              text,
              captures: gapsOf(text).map(
                (name) => one.captures.find((each) => each.name === name) ?? newCapture(name),
              ),
            })
          }
        />
        <CaptureFields captures={one.captures} onChange={(captures) => set({ ...one, captures })} />
        <div className="flex flex-col gap-1.5">
          <span className="flex items-center gap-1 text-note font-semibold">
            When it counts
            <Help about="When a line counts">
              Any player can write a line that looks like the server's. Right after the bot asked,
              there's hardly time for that. At any time, somebody can try it again and again.
            </Help>
          </span>
          <ChoiceCard
            title="Only right after it asked"
            about="The script sends a command and waits for it."
            chosen={!one.always}
            onChoose={() => set({ ...one, always: false })}
          />
          <ChoiceCard
            title="At any time"
            about="A player could write it too. Never let it start a payment."
            chosen={one.always}
            onChoose={() => set({ ...one, always: true })}
          />
        </div>
        <TryLine reply={one} />
        {key}
      </>
    );
  }
  const isCommand = one.text.startsWith("/");
  return (
    <>
      <TextField
        label="What it types"
        mono
        most={200}
        value={one.text}
        placeholder="/sell all"
        hint="What changes stands in braces: {amount}."
        onChange={(text) => set(withText(one, text))}
      />
      {isCommand && !HARMLESS.test(one.text) ? (
        <p data-name="needs-manage" className="text-note tone-warning tone-word">
          This command isn't on the fleet's list of harmless ones, so only somebody with Manage can
          give a bot this job.
        </p>
      ) : null}
      <ValuesFields
        made={made}
        values={one.values}
        onChange={(values) => set({ ...one, values })}
      />
      {key}
    </>
  );
}

/** What may stand in each gap of a message or a sign. */
function ValuesFields({
  made,
  values,
  onChange,
}: {
  made: Made;
  values: readonly Value[];
  onChange: (values: readonly Value[]) => void;
}) {
  const settings = made.settings.filter(({ kind }) =>
    ["player", "amount", "number", "choice"].includes(kind),
  );
  return values.map((value) => {
    const set = (more: Partial<Value>) =>
      onChange(values.map((one) => (one.name === value.name ? { ...one, ...more } : one)));
    return (
      <fieldset key={value.name} className="flex flex-col gap-2 surface-quiet p-3">
        <legend className="sr-only">{value.name}</legend>
        <Line label={`{${value.name}}`}>
          <Select
            label={`What {${value.name}} is`}
            hideLabel
            value={value.is === "setting" ? `setting ${value.setting}` : value.is}
            onChange={({ target }) => {
              const [is, setting] = target.value.split(" ");
              set(
                is === "setting"
                  ? { is, setting: setting ?? "" }
                  : { is: is as Value["is"], setting: "" },
              );
            }}
          >
            <option value="whole">A whole number</option>
            <option value="decimal">A number with decimals</option>
            <option value="word">One of a few words</option>
            {settings.map(({ key, label }) => (
              <option key={key} value={`setting ${key}`}>
                The setting “{label}”
              </option>
            ))}
          </Select>
        </Line>
        {value.is === "whole" || value.is === "decimal" ? (
          <div className="flex flex-wrap gap-3">
            <Limit label="From" value={value.from} onChange={(from) => set({ from })} />
            <Limit label="To" value={value.to} onChange={(to) => set({ to })} />
            {value.is === "decimal" ? (
              <Limit
                label="Decimals"
                value={value.places}
                onChange={(places) => set({ places: Math.min(6, Math.max(1, places)) })}
              />
            ) : null}
          </div>
        ) : value.is === "word" ? (
          <WordsField
            label="Which words"
            words={value.words}
            onChange={(words) => set({ words })}
          />
        ) : (
          <p className="text-note text-muted-foreground">
            The app puts in what the bot's person set. The script neither reads nor changes it.
          </p>
        )}
      </fieldset>
    );
  });
}

function CaptureFields({
  captures,
  onChange,
}: {
  captures: readonly Capture[];
  onChange: (captures: readonly Capture[]) => void;
}) {
  return captures.map((capture) => {
    const set = (more: Partial<Capture>) =>
      onChange(captures.map((one) => (one.name === capture.name ? { ...one, ...more } : one)));
    return (
      <fieldset key={capture.name} className="flex flex-col gap-2 surface-quiet p-3">
        <legend className="sr-only">{capture.name}</legend>
        <Line label={`{${capture.name}}`}>
          <Select
            label={`What {${capture.name}} is`}
            hideLabel
            value={capture.is}
            onChange={({ target }) => set({ is: target.value as Capture["is"] })}
          >
            <option value="whole">A whole number</option>
            <option value="amount">An amount, like 1.5M</option>
            <option value="word">One of a few words</option>
          </Select>
        </Line>
        {capture.is === "word" ? (
          <WordsField
            label="Which words"
            words={capture.words}
            onChange={(words) => set({ words })}
          />
        ) : (
          <div className="flex flex-wrap items-end gap-3">
            <Limit label="From" value={capture.from} onChange={(from) => set({ from })} />
            <Limit label="To" value={capture.to} onChange={(to) => set({ to })} />
            {capture.is === "amount" ? (
              <Segmented
                label="How decimals are written"
                values={[
                  { value: ".", label: "1.5M" },
                  { value: ",", label: "1,5M" },
                ]}
                value={capture.mark}
                onChange={(mark) => set({ mark })}
              />
            ) : null}
          </div>
        )}
      </fieldset>
    );
  });
}

const PATTERN = { whole: "-?[\\d.,]+", amount: "-?[\\d.,]+\\s?[KMBkmb]?", word: "\\w+" } as const;
/** Whether a real line of the server's fits, and what comes out of it. */
function TryLine({ reply }: { reply: Reply }) {
  const [line, setLine] = useState("");
  const names: string[] = [];
  const pattern = reply.text.replace(/\{(\w+)\}|[.*+?^${}()|[\]\\]/g, (all, name?: string) => {
    if (name === undefined) {
      return `\\${all}`;
    }
    names.push(name);
    return `(${PATTERN[reply.captures.find((one) => one.name === name)?.is ?? "word"]})`;
  });
  const match = line.trim() === "" ? null : new RegExp(`^${pattern}$`).exec(line.trim());
  return (
    <TextField
      name="try-line"
      label="Try a line"
      mono
      most={200}
      value={line}
      placeholder="Paste one from the chat"
      problem={line.trim() !== "" && match === null ? "It doesn't fit." : null}
      hint={
        match === null
          ? "See whether it's recognised before the bot has to."
          : `It fits${names.length === 0 ? "." : `: ${names.map((name, at) => `${name} is ${match[at + 1]}`).join(", ")}.`}`
      }
      onChange={setLine}
    />
  );
}

function Safety({ bot, made, change }: FormOf) {
  const [picking, setPicking] = useState(false);
  const { leash, tool, blocks } = made.safety;
  const set = (more: Partial<Made["safety"]>) =>
    change((one) => ({ ...one, safety: { ...one.safety, ...more } }));
  return (
    <>
      <p className="text-muted-foreground">
        The app keeps to these, whatever the script says. Then the job stops and the bot's page says
        why.
      </p>
      <NumberField
        label="How far it may get from where it began"
        unit="blocks"
        value={leash}
        min={1}
        max={64}
        onChange={(next) => set({ leash: next })}
      />
      <NumberField
        label="Put a tool away with so many uses left"
        unit="uses"
        value={tool}
        min={0}
        max={500}
        hint={tool === 0 ? "0 is off: it may use a tool up." : "So no tool breaks."}
        onChange={(next) => set({ tool: next })}
      />
      <div data-name="may-mine" className="flex flex-col gap-1.5">
        <span className="text-note font-semibold">Which blocks it may mine</span>
        <span className="flex flex-wrap items-center gap-2">
          {blocks.slice(0, 5).map((name) => (
            <PictureSlot key={name} item={name} />
          ))}
          <span className="min-w-0 flex-1 basis-28">
            {blocks.length === 0 ? "Whatever is in front of it" : blocks.join(", ")}
          </span>
          <Button variant="outline" size="sm" onClick={() => setPicking(true)}>
            {blocks.length === 0 ? "Only some" : "Change"}
          </Button>
        </span>
      </div>
      {picking ? (
        <ItemWindow
          bot={bot}
          title="Which blocks may it mine?"
          picked={blocks}
          blocks
          onDone={(next) => {
            setPicking(false);
            set({ blocks: next });
          }}
        />
      ) : null}
    </>
  );
}
