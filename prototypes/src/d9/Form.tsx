// Option C: a server's details as a form. What's typed is a draft: nothing reaches a bot before it's saved,
// and saving says how many bots get it (D2-7). A value that isn't the preset's says so, with one step back.
// Where a preset's new version says something else than the fleet's own value, the admin decides.
import { type FocusEvent, useEffect, useRef, useState } from "react";
import { Field, INPUT } from "../d3/shared/fields";
import { useAppWindow } from "../frame/window";
import { plural } from "../shared/format";
import { useComing } from "../shared/motion/useComing";
import { useKept } from "../shared/shell";
import { Button, cx, Panel } from "../shared/ui";
import { serverOf } from "../shared/world/jobs";
import {
  allows,
  asFile,
  DETAIL_KEYS,
  DETAILS,
  type Detail,
  type DetailGroup,
  type DetailKey,
  type Details,
  detailOf,
  GROUPS,
  hasDetails,
  inWords,
  lacks,
  type Misfit,
  READINGS,
  shownValue,
  wrongIn,
} from "../shared/world/presets";
import type { Bot, ServerId } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { CopyOut } from "./CopyOut";
import { type Fit, fitOf, ranInto, type Seen, seenBy, TRIED } from "./seen";
import { TryIt } from "./TryIt";
import { botsOn, OWN_JOBS, presetsOf, stoppedOn, together } from "./words";

/** Something of the form's that's still there when the person comes back to it. */
function useKeptValue<T>(key: string, start: T): [T, (value: T) => void] {
  const [text, setText] = useKept(key, "");
  return [text === "" ? start : (JSON.parse(text) as T), (value) => setText(JSON.stringify(value))];
}

/** What the first bot that stopped here ran into and saw, so that an admin needn't open the menu again. */
function useStopped(server: ServerId): { bot: Bot; misfit: Misfit; saw: Seen } | null {
  const { world } = useWorld();
  const [first] = stoppedOn(world, server);
  const { real, runs } = presetsOf(world);
  const known = first === undefined ? undefined : runs[first.bot.name];
  if (first === undefined || known === undefined) {
    return null;
  }
  const { bot, misfit } = first;
  const was = { ...real[server], [misfit.key]: misfit.sees };
  const saw = seenBy(bot, was, known.details.sell, bot.turns?.fault?.at ?? 0);
  return { bot, misfit, saw };
}

export function Form({ server, focus }: { server: ServerId; focus: DetailKey | null }) {
  const { world, act } = useWorld();
  const { note } = useAppWindow();
  const { name } = serverOf(server);
  const copy = presetsOf(world).servers[server];
  const [changes, setChanges] = useKeptValue<Partial<Details>>("draft", {});
  const [tried, setTried] = useKeptValue<Seen | null>("seen", null);
  const stopped = useStopped(server);
  const seen =
    stopped !== null && (tried === null || stopped.saw.at > tried.at) ? stopped.saw : tried;
  const draft: Details = { ...copy.details, ...changes };
  const changed = DETAIL_KEYS.filter((key) => draft[key] !== copy.details[key]);
  const change = (values: Partial<Details>) => setChanges({ ...changes, ...values });
  const fitFor = (key: DetailKey) =>
    fitOf(key, draft, seen) ??
    (stopped?.misfit.key === key ? ranInto(stopped.misfit, stopped.bot, draft) : null);
  const group = (id: DetailGroup) => (
    <GroupPanel
      group={id}
      server={server}
      draft={draft}
      fitFor={fitFor}
      focus={focus}
      onChange={change}
    />
  );
  return (
    <div
      data-name="details-form"
      // What the keyboard reaches isn't left behind the bar at the window's bottom.
      className="@container flex flex-col gap-cards [&_:is(input,textarea,select,button)]:scroll-mb-36"
    >
      {hasDetails(copy) ? null : (
        <p>
          {name} has no preset. Fill in what you know of it: the jobs under “What works there” are
          then there for every bot on it.
        </p>
      )}
      <Asks server={server} />
      <div className="grid items-start gap-cards @2xl:grid-cols-[minmax(0,1fr)_22rem] @2xl:grid-rows-[auto_auto_auto_1fr]">
        {group("selling")}
        <div className="min-w-0 @2xl:sticky @2xl:top-0 @2xl:col-start-2 @2xl:row-span-4 @2xl:row-start-1">
          <TryIt server={server} draft={draft} seen={seen} onSeen={setTried} onUse={change} />
        </div>
        {group("commands")}
        {group("sidebar")}
        {group("elsewhere")}
      </div>
      <Works draft={draft} />
      <AsFile server={server} unsaved={changed.length > 0} />
      {changed.length === 0 ? null : (
        <SaveBar
          server={server}
          draft={draft}
          changed={changed}
          fitFor={fitFor}
          onDrop={() => setChanges({})}
          onSave={() => {
            act({ type: "save-details", server, details: draft });
            setChanges({});
            // A bot that goes on no longer says what it saw: the form remembers it.
            setTried(seen);
            const online = botsOn(world, server).filter((bot) => bot.state === "online").length;
            note(
              online === 0
                ? "Saved. A bot that starts there takes it with it."
                : `Saved. ${plural(online, "bot has", "bots have")} it now.`,
            );
          }}
        />
      )}
    </div>
  );
}

function GroupPanel({
  group,
  server,
  draft,
  fitFor,
  focus,
  onChange,
}: {
  group: DetailGroup;
  server: ServerId;
  draft: Details;
  /** How a value fits what a bot saw, where one did. */
  fitFor: (key: DetailKey) => Fit | null;
  focus: DetailKey | null;
  onChange: (values: Partial<Details>) => void;
}) {
  const { title, about } = GROUPS[group];
  return (
    <Panel name={`details-${group}`} title={title}>
      <p className="mb-3 text-note text-muted-foreground">{about}</p>
      <div className="flex flex-col gap-3">
        {DETAILS.filter((one) => one.group === group).map((detail) => (
          <DetailField
            key={detail.key}
            server={server}
            detail={detail}
            draft={draft}
            fit={fitFor(detail.key)}
            wanted={focus === detail.key}
            onChange={onChange}
          />
        ))}
      </div>
    </Panel>
  );
}

function DetailField({
  server,
  detail: { key, label, kind, example, hint },
  draft,
  fit,
  wanted,
  onChange,
}: {
  server: ServerId;
  detail: Detail;
  draft: Details;
  fit: Fit | null;
  /** The person came for this one. */
  wanted: boolean;
  onChange: (values: Partial<Details>) => void;
}) {
  const { world } = useWorld();
  const { preset } = presetsOf(world).servers[server];
  const value = draft[key];
  // While somebody types, half a command isn't a mistake yet.
  const [typing, setTyping] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (wanted) {
      const field = box.current?.querySelector<HTMLElement>("input, textarea, select");
      field?.scrollIntoView({ block: "center" });
      field?.focus({ preventScroll: true });
    }
  }, [wanted]);
  const handlers = {
    onFocus: () => setTyping(true),
    onBlur: (event: FocusEvent<HTMLInputElement | HTMLTextAreaElement>) => {
      setTyping(false);
      const tidy = event.target.value
        .split("\n")
        .map((line) => line.trim())
        .filter(Boolean)
        .join("\n");
      if (tidy !== value) {
        onChange({ [key]: tidy });
      }
    },
  };
  const isOwn = preset !== null && value !== preset.details[key];
  return (
    <div ref={box} className="flex flex-col gap-1.5">
      <Field
        name={`detail-${key}`}
        label={label}
        hint={hint}
        problem={typing ? null : wrongIn(key, value)}
      >
        {({ id, describedBy, invalid }) => {
          const shared = { id, "aria-describedby": describedBy, "aria-invalid": invalid };
          if (kind === "reading") {
            return (
              <select
                {...shared}
                value={value}
                onChange={(event) => onChange({ [key]: event.target.value })}
                className={cx(
                  INPUT,
                  "text-foreground [&_option]:bg-popover [&_option]:text-popover-foreground",
                )}
              >
                {READINGS.map((one) => (
                  <option key={one.value} value={one.value}>
                    {one.label}
                  </option>
                ))}
              </select>
            );
          }
          return kind === "texts" ? (
            <textarea
              {...shared}
              {...handlers}
              rows={Math.max(2, value.split("\n").length)}
              value={value}
              placeholder={example}
              onChange={(event) => onChange({ [key]: event.target.value })}
              className={cx(INPUT, "h-auto resize-y py-1.5 leading-5")}
            />
          ) : (
            <input
              {...shared}
              {...handlers}
              type="text"
              autoComplete="off"
              spellCheck={false}
              value={value}
              placeholder={example}
              onChange={(event) => onChange({ [key]: event.target.value })}
              className={cx(INPUT, "w-full", kind !== "text" && "font-mono text-xs")}
            />
          );
        }}
      </Field>
      {fit === null ? null : (
        <div
          data-name="fit"
          data-fits={String(fit.fits)}
          className="flex flex-wrap items-center gap-1.5 text-note"
        >
          <span
            className={cx(
              fit.fits === true && "tone-success tone-word",
              fit.fits === false && "tone-warning tone-word font-semibold",
            )}
          >
            {fit.fits === true ? "Fits. " : fit.fits === false ? "Doesn't fit. " : null}
            {fit.says}
          </span>
          {fit.uses.map(({ label: use, values }) => (
            <Button
              key={use}
              data-name="use-seen"
              variant="outline"
              size="sm"
              onClick={() => onChange(values)}
            >
              {use}
            </Button>
          ))}
        </div>
      )}
      {isOwn ? (
        <div data-name="own-value" className="flex flex-col items-start gap-1 surface-quiet p-2">
          <p className="text-note">
            <span className="font-semibold">Yours:</span> {shownValue(key, value)}.{" "}
            <span className="font-semibold">The preset says:</span>{" "}
            {shownValue(key, preset.details[key])}.
          </p>
          <Button
            data-name="back-to-preset"
            variant="link"
            size="sm"
            className="h-auto px-0!"
            onClick={() => onChange({ [key]: preset.details[key] })}
          >
            Take the preset's
          </Button>
        </div>
      ) : null}
    </div>
  );
}

/** A newer preset says something else than the fleet's own values: one answer for each. */
function Asks({ server }: { server: ServerId }) {
  const { world, act } = useWorld();
  const { asks, details, preset } = presetsOf(world).servers[server];
  if (preset === null || asks.length === 0) {
    return null;
  }
  return (
    <Panel
      name="preset-asks"
      title={`Version ${preset.version} says something else for ${plural(asks.length, "value")}`}
    >
      <p className="mb-2 text-muted-foreground">
        Your fleet has values of its own there, so they stay until you decide.
      </p>
      <ul className="rule-y">
        {asks.map((key) => (
          <li key={key} data-name="preset-ask" className="flex flex-col gap-2 py-2.5">
            <h3 className="font-semibold">{detailOf(key).label}</h3>
            <dl className="grid grid-cols-[auto_minmax(0,1fr)] gap-x-3 gap-y-1">
              <dt className="text-muted-foreground">Yours</dt>
              <dd>{shownValue(key, details[key])}</dd>
              <dt className="text-muted-foreground">The preset's</dt>
              <dd>{shownValue(key, preset.details[key])}</dd>
            </dl>
            <div className="flex flex-wrap gap-2">
              <Button
                data-name="keep-yours"
                variant="outline"
                size="sm"
                aria-label={`Keep yours: ${inWords(key)}`}
                onClick={() => act({ type: "decide", server, key, takes: false })}
              >
                Keep yours
              </Button>
              <Button
                data-name="take-presets"
                variant="outline"
                size="sm"
                aria-label={`Take the preset's: ${inWords(key)}`}
                onClick={() => act({ type: "decide", server, key, takes: true })}
              >
                Take the preset's
              </Button>
            </div>
          </li>
        ))}
      </ul>
    </Panel>
  );
}

/** Which jobs the values make possible, and what each of the others still needs. */
function Works({ draft }: { draft: Details }) {
  return (
    <Panel name="works-there" title="What works there">
      <ul className="-my-1 rule-y">
        {OWN_JOBS.map(({ group, name }) => {
          const works = allows(draft, group);
          return (
            <li key={group} className="flex flex-wrap items-baseline gap-x-3 py-1.5">
              <span className="font-semibold">{name}</span>
              <span className={works ? "tone-success tone-word" : "text-muted-foreground"}>
                {works ? "has all it needs" : `needs ${together(lacks(draft, group).map(inWords))}`}
              </span>
            </li>
          );
        })}
      </ul>
    </Panel>
  );
}

/** The saved values as the file a preset is. */
function AsFile({ server, unsaved }: { server: ServerId; unsaved: boolean }) {
  const { world } = useWorld();
  const copy = presetsOf(world).servers[server];
  const [open, setOpen] = useState(false);
  if (!hasDetails(copy)) {
    return null;
  }
  const text = asFile(serverOf(server), copy);
  return (
    <Panel name="as-file" title="Save as a file">
      <div className="flex flex-col gap-2.5">
        <p>
          The values as a preset's file, ready to propose as a preset. It holds nothing of a person:
          no account, no receiver, no place.
          {unsaved ? " What you haven't saved isn't in it." : ""}
        </p>
        <div className="flex flex-wrap items-center gap-2">
          <Button
            data-name="show-file"
            variant="outline"
            size="sm"
            aria-expanded={open}
            onClick={() => setOpen(!open)}
          >
            {open ? "Hide the file" : "Show the file"}
          </Button>
          {open ? <CopyOut key={text} name="copy-file" label="Copy it" text={text} shown /> : null}
        </div>
        {open ? (
          <pre
            data-name="file-text"
            className="rounded-md bg-console-bg p-3 font-mono text-xs leading-5 whitespace-pre-wrap text-console-fg select-text"
          >
            {text}
          </pre>
        ) : null}
      </div>
    </Panel>
  );
}

/** What isn't saved yet, at the window's bottom for as long as there is something. */
function SaveBar({
  server,
  draft,
  changed,
  fitFor,
  onDrop,
  onSave,
}: {
  server: ServerId;
  draft: Details;
  changed: readonly DetailKey[];
  fitFor: (key: DetailKey) => Fit | null;
  onDrop: () => void;
  onSave: () => void;
}) {
  const { world } = useWorld();
  const coming = useComing<HTMLElement>();
  const [asking, setAsking] = useState(false);
  const { name } = serverOf(server);
  const wrong = changed.filter((key) => wrongIn(key, draft[key]) !== null);
  const open = changed.filter(
    (key) => draft[key] !== "" && detailOf(key).kind !== "reading" && fitFor(key)?.fits !== true,
  );
  const untried = open.filter((key) => TRIED.includes(key));
  // No try can show these: they'd take a sale, a payment, or somebody's login.
  const later = open.filter((key) => !TRIED.includes(key));
  const bots = botsOn(world, server)
    .filter((bot) => bot.state === "online")
    .map((bot) => bot.name);
  return (
    <section
      ref={coming}
      data-name="save-bar"
      aria-label="Not saved yet"
      className="sticky -bottom-4 z-10 flex flex-col gap-2.5 surface-float p-3"
    >
      <p role="status">
        <span className="font-semibold">{plural(changed.length, "change")} not saved:</span>{" "}
        {together(changed.map(inWords))}.
        {wrong.length === 0 ? null : (
          <span className="tone-destructive tone-word">
            {" "}
            First put right {together(wrong.map(inWords))}.
          </span>
        )}
      </p>
      {asking && wrong.length === 0 ? (
        <p data-name="save-means">
          {bots.length === 0
            ? `No bot is online on ${name}. The next one that starts there takes it.`
            : `${together(bots)} ${bots.length === 1 ? "gets" : "get"} it at once.`}{" "}
          It's written in the audit log.
          {untried.length === 0 ? null : (
            <span className="font-semibold">
              {" "}
              No bot has seen yet that {together(untried.map(inWords))}{" "}
              {untried.length === 1 ? "fits" : "fit"}.
            </span>
          )}
          {later.length === 0
            ? null
            : ` Whether ${together(later.map(inWords))} ${later.length === 1 ? "fits" : "fit"} shows when a bot first needs ${later.length === 1 ? "it" : "them"}.`}
        </p>
      ) : null}
      <div className="flex flex-wrap gap-2">
        {asking && wrong.length === 0 ? (
          <>
            <Button data-name="save-for-bots" onClick={onSave}>
              {bots.length === 0 ? "Save it" : `Save it for ${plural(bots.length, "bot")}`}
            </Button>
            <Button variant="ghost" onClick={() => setAsking(false)}>
              Not yet
            </Button>
          </>
        ) : (
          <>
            <Button
              data-name="save-details"
              disabled={wrong.length > 0}
              onClick={() => setAsking(true)}
            >
              Save
            </Button>
            <Button variant="ghost" onClick={onDrop}>
              Drop {changed.length === 1 ? "the change" : "the changes"}
            </Button>
          </>
        )}
      </div>
    </section>
  );
}
