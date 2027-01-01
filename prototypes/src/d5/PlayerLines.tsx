// Servers → "How a player's line looks" (D5-7), for admins: the forms by which the app knows that a player wrote a
// line. Before one is added or taken away it shows which of the lines kept here would change. It's the one thing
// about the chat that isn't only a look: a player's line never counts as the server's own.
import { ChevronRightIcon, PlusIcon } from "lucide-react";
import { useMemo, useRef, useState } from "react";
import { Field, INPUT } from "../d3/shared/fields";
import { linesScreen } from "../d9/screens";
import { count } from "../shared/format";
import { Sheet } from "../shared/Sheet";
import { useShell } from "../shared/shell";
import { Button, cx, Empty, Panel, Rows, ScreenHead } from "../shared/ui";
import {
  BLANKS_OF,
  type ChatRule,
  guessedForm,
  inWords,
  playersIn,
  type Read,
  type RoomLine,
  type RuleSet,
  readAll,
  rulesOfKind,
  wrongInPattern,
} from "../shared/world/chatRules";
import { nameAt } from "../shared/world/jobs";
import { setOf } from "../shared/world/room";
import type { Bot, ServerId } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { ShownLine } from "./kinds/KindParts";
import { useKinds } from "./kinds/useKinds";
import { readerOf, useStored } from "./reads";

/** The way there from a server's preset. */
export function ToPlayerLines({ server }: { server: ServerId }) {
  const { world } = useWorld();
  const { openServer } = useShell();
  const forms = rulesOfKind(setOf(world, server), "form").length;
  return world.persona !== "admin" ? null : (
    <button
      type="button"
      data-name="to-player-lines"
      data-key="to-player-lines"
      onClick={() => openServer(linesScreen(server))}
      className="flex w-full items-center gap-3 surface-choice p-3 text-left"
    >
      <span className="flex min-w-0 flex-1 flex-col gap-0.5">
        <span className="font-semibold">How a player's line looks</span>
        <span className="text-note text-muted-foreground">
          {forms === 1 ? "One form is known here." : `${forms} forms are known here.`} So nobody can
          fake a message of the server's by typing it.
        </span>
      </span>
      <ChevronRightIcon aria-hidden className="size-4 shrink-0 text-muted-foreground" />
    </button>
  );
}

/** So many forms a server can have; the first that fits names the player. */
const MOST_FORMS = 8;

type Asked = { is: "add"; pattern: string } | { is: "remove"; rule: ChatRule };

export function PlayerLines({ server }: { server: ServerId }) {
  const { world } = useWorld();
  const reader = readerOf(world, server);
  const name = nameAt(server, world.bots);
  return (
    <div data-name="player-lines" className="flex flex-col gap-cards">
      <ScreenHead title="How a player's line looks" />
      <p>
        When a player writes on {name}, the game nearly always says so. Some plugins don't: then
        afkfleet knows a player's line only by its form. Such a line never counts as the server's
        own, so nobody can fake a payment by typing it.
      </p>
      {reader === undefined ? (
        <Empty title="No line of this server's yet">
          Once a bot has been online on {name}, its chat shows here what each form fits.
        </Empty>
      ) : (
        <Forms server={server} bot={reader} />
      )}
    </div>
  );
}

const lastOf = (reads: readonly Read[], rule: ChatRule): Read | undefined =>
  reads.findLast((one) => one.rule?.id === rule.id);

function Forms({ server, bot }: { server: ServerId; bot: Bot }) {
  const { world } = useWorld();
  const set = setOf(world, server);
  const { lines, reads } = useStored(bot);
  const [asked, setAsked] = useState<Asked | null>(null);
  const forms = rulesOfKind(set, "form");
  const maybe = useMemo(() => proposed(reads, bot.name), [reads, bot.name]);
  return (
    <>
      <Panel
        name="forms"
        title="Known forms"
        aside={
          <Button
            data-name="add-form"
            variant="outline"
            size="sm"
            disabled={forms.length >= MOST_FORMS}
            onClick={() => setAsked({ is: "add", pattern: "" })}
          >
            <PlusIcon aria-hidden />
            Add a form
          </Button>
        }
      >
        {forms.length === 0 ? (
          <p className="text-muted-foreground">
            None yet. Nobody needs one while the game says it.
          </p>
        ) : (
          <Rows within>
            {forms.map((rule) => (
              <li
                key={rule.id}
                data-key={rule.id}
                data-name="form-row"
                className="flex flex-wrap items-center gap-x-3 gap-y-2 p-3"
              >
                <span className="flex min-w-0 flex-1 basis-60 flex-col gap-0.5">
                  <span className="font-mono font-semibold">{inWords(rule.pattern)} …</span>
                  <span className="truncate text-note text-muted-foreground">
                    {lastOf(reads, rule) === undefined
                      ? "No line here fits it"
                      : `The last: ${lastOf(reads, rule)?.text}`}
                  </span>
                </span>
                <Button
                  data-name="remove-form"
                  variant="outline"
                  size="sm"
                  aria-label={`Remove the form ${inWords(rule.pattern)}`}
                  onClick={() => setAsked({ is: "remove", rule })}
                >
                  Remove
                </Button>
              </li>
            ))}
          </Rows>
        )}
      </Panel>
      <TryLine server={server} bot={bot} />
      {maybe.length === 0 ? null : (
        <Panel name="maybe-forms" title="These may be players' lines too">
          <p className="mb-2 text-muted-foreground">
            They begin with the name of a player, and the game doesn't say who wrote them.
          </p>
          <Rows within>
            {maybe.map(({ pattern, many, last }) => (
              <li
                key={pattern}
                data-key={pattern}
                data-name="maybe-row"
                className="flex flex-wrap items-center gap-x-3 gap-y-2 p-3"
              >
                <span className="flex min-w-0 flex-1 basis-60 flex-col gap-0.5">
                  <span className="truncate font-mono">{last}</span>
                  <span className="text-note text-muted-foreground">
                    {many === 1 ? "One line" : `${count(many)} lines`} of this form
                  </span>
                </span>
                <Button
                  data-name="take-form"
                  variant="outline"
                  size="sm"
                  onClick={() => setAsked({ is: "add", pattern })}
                >
                  Look at it
                </Button>
              </li>
            ))}
          </Rows>
        </Panel>
      )}
      {asked === null ? null : (
        <FormSheet
          server={server}
          bot={bot}
          asked={asked}
          lines={lines}
          reads={reads}
          onClose={() => setAsked(null)}
        />
      )}
    </>
  );
}

/** Any line, pasted in: who afkfleet takes for its writer, and by which form. */
function TryLine({ server, bot }: { server: ServerId; bot: Bot }) {
  const { world } = useWorld();
  const [typed, setTyped] = useState("");
  const set = setOf(world, server);
  const text = typed.trim();
  const [read] = readAll([{ id: -1, at: 0, real: 0, time: "", kind: "system", from: null, text }], {
    set,
    edition: bot.edition,
    bot: bot.name,
  });
  return (
    <Panel name="try-line" title="Try a line">
      <div className="flex flex-col gap-2">
        <label htmlFor="try-line-field" className="text-muted-foreground">
          Paste one from the server's chat, and see who counts as its writer.
        </label>
        <input
          id="try-line-field"
          data-name="try-line-field"
          autoComplete="off"
          spellCheck={false}
          value={typed}
          placeholder="(Trade) Pebble: anyone got glass?"
          onChange={({ currentTarget }) => setTyped(currentTarget.value)}
          className={cx(INPUT, "font-mono")}
        />
        <output data-name="try-line-says" className="min-h-[1lh]">
          {text === "" || read === undefined ? null : read.writer === "form" &&
            read.rule !== null ? (
            <>
              <span className="font-semibold">{read.sender ?? "A player"}</span> wrote it, by the
              form <span className="font-mono">{inWords(read.rule.pattern)} …</span>
            </>
          ) : (
            "No form fits: it counts as the server's own, unless the game says who wrote it."
          )}
        </output>
      </div>
    </Panel>
  );
}

/** Forms that lines nobody is named for seem to have, each with its newest line. */
function proposed(reads: readonly Read[], bot: string) {
  const names = playersIn(reads, bot);
  const found = new Map<string, { many: number; last: string }>();
  for (const { writer, rule, text } of reads) {
    const pattern = writer === "nobody" && rule === null ? guessedForm(text, names) : null;
    if (pattern !== null) {
      found.set(pattern, { many: (found.get(pattern)?.many ?? 0) + 1, last: text });
    }
  }
  return [...found].map(([pattern, one]) => ({ pattern, ...one }));
}

/** At most so many of the lines that change are shown, the newest ones. */
const SHOWN = 6;

function FormSheet({
  server,
  bot,
  asked,
  lines,
  reads,
  onClose,
}: {
  server: ServerId;
  bot: Bot;
  asked: Asked;
  lines: readonly RoomLine[];
  reads: readonly Read[];
  onClose: () => void;
}) {
  const { world, act } = useWorld();
  const set = setOf(world, server);
  const [typed, setTyped] = useState(asked.is === "add" ? asked.pattern : asked.rule.pattern);
  const field = useRef<HTMLInputElement>(null);
  const isAdding = asked.is === "add";
  const wrong = isAdding ? wrongInPattern("form", typed) : null;
  const isKnown = isAdding && rulesOfKind(set, "form").some(({ pattern }) => pattern === typed);
  const next = useMemo<RuleSet>(
    () => ({
      ...set,
      rules: isAdding
        ? wrong === null
          ? [...set.rules, { id: "new", how: "form", pattern: typed, gives: "players" }]
          : set.rules
        : set.rules.filter(({ id }) => id !== asked.rule.id),
    }),
    [set, isAdding, wrong, typed, asked],
  );
  const changed = useMemo(() => {
    const after = readAll(lines, { set: next, edition: bot.edition, bot: bot.name });
    return after.flatMap((read, at) => {
      const before = reads[at];
      return before === undefined || (before.writer === "nobody") === (read.writer === "nobody")
        ? []
        : [{ before, after: read }];
    });
  }, [lines, reads, next, bot.edition, bot.name]);
  const insert = (blank: string) => {
    const at = field.current?.selectionStart ?? typed.length;
    setTyped(`${typed.slice(0, at)}{${blank}}${typed.slice(field.current?.selectionEnd ?? at)}`);
    field.current?.focus();
  };
  const canSave = isAdding ? wrong === null && !isKnown : true;
  const save = () => {
    act({
      type: "chat",
      step: isAdding
        ? { do: "add-form", server, pattern: typed }
        : { do: "remove-form", server, id: asked.rule.id },
    });
    onClose();
  };
  return (
    <Sheet
      name="form-sheet"
      title={isAdding ? "Add a form" : "Remove this form?"}
      wide
      onClose={onClose}
      footer={
        <>
          <Button data-name="cancel" variant="outline" onClick={onClose}>
            Cancel
          </Button>
          <Button data-name="keep-form" className="flex-1" disabled={!canSave} onClick={save}>
            {isAdding ? "These are players' lines" : "Remove it"}
          </Button>
        </>
      }
    >
      {isAdding ? (
        <Field
          name="form-field"
          label="How such a line begins"
          hint="Copy it from the chat, and put a blank where the player's name stands."
          problem={
            isKnown ? "This form is known already." : wrong === "" || wrong === null ? null : wrong
          }
        >
          {({ id, describedBy, invalid }) => (
            <>
              <input
                ref={field}
                id={id}
                aria-describedby={describedBy}
                aria-invalid={invalid}
                autoComplete="off"
                spellCheck={false}
                value={typed}
                placeholder="(Trade) {sender}: "
                onChange={({ currentTarget }) => setTyped(currentTarget.value)}
                className={cx(INPUT, "font-mono")}
              />
              <span className="flex flex-wrap gap-1.5">
                {BLANKS_OF.form.map(({ id: blank, label }) => (
                  <Button
                    key={blank}
                    data-name={`blank-${blank}`}
                    variant="outline"
                    size="sm"
                    onClick={() => insert(blank)}
                  >
                    {label}
                  </Button>
                ))}
              </span>
            </>
          )}
        </Field>
      ) : (
        <p className="font-mono font-semibold">{inWords(asked.rule.pattern)} …</p>
      )}
      <WhatChanges
        bot={bot}
        changed={changed}
        many={lines.length}
        isAdding={isAdding}
        isReady={wrong === null}
      />
    </Sheet>
  );
}

/** Which of the lines kept here would be read in another way, the newest at the end. */
function WhatChanges({
  bot,
  changed,
  many,
  isAdding,
  isReady,
}: {
  bot: Bot;
  changed: readonly { before: Read; after: Read }[];
  many: number;
  isAdding: boolean;
  isReady: boolean;
}) {
  const { kindOf } = useKinds(bot.server);
  if (!isReady) {
    return null;
  }
  const lines = changed.length === 1 ? "line" : "lines";
  return (
    <section data-name="what-changes" aria-label="What changes" className="flex flex-col gap-2">
      <p>
        {changed.length === 0 ? (
          `None of the ${count(many)} lines kept here changes.`
        ) : (
          <>
            <span className="font-semibold">
              {count(changed.length)} of the {count(many)} {lines} kept here
            </span>{" "}
            {isAdding ? "would count as a player's:" : "would no longer count as a player's:"}
          </>
        )}
      </p>
      {changed.length === 0 ? null : (
        <div className="flex flex-col gap-0.5 rounded-md bg-console-bg p-1.5 font-mono text-xs leading-5">
          {changed.slice(-SHOWN).map(({ after }) => (
            <ShownLine key={after.id} read={after} kind={kindOf(after)} bot={bot.name} />
          ))}
        </div>
      )}
      <p className="text-note text-muted-foreground">
        {isAdding
          ? "Jobs and scripts then never take such a line for the server's own."
          : "Jobs and scripts could then take such a line for the server's own, although a player typed it."}
      </p>
    </section>
  );
}
