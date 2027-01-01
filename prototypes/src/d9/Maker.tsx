// A preset of one's own, filled in: from scratch for any server, as a copy of the one that ships, or changed
// later. What a server shows is filled in by pointing at it (D9-5): the person chooses which of their bots to
// look through, and a click on a line, a button or an answer fills the value in. Every value can be typed too.
import { MousePointerClickIcon } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { Field, INPUT } from "../d3/shared/fields";
import { useManages } from "../frame/rights";
import { useAppWindow } from "../frame/window";
import { BotTile, ServerMark } from "../shared/icons";
import { arrive } from "../shared/motion/acts";
import { Moves } from "../shared/motion/Moves";
import { useComing } from "../shared/motion/useComing";
import { useKept, useShell } from "../shared/shell";
import { Button, cx, Panel, ScreenHead, Select } from "../shared/ui";
import { nameAt, SERVERS } from "../shared/world/jobs";
import { ownerOf } from "../shared/world/known";
import {
  BLANKS,
  DETAILS,
  type Detail,
  type DetailGroup,
  type DetailKey,
  type Details,
  differs,
  GROUPS,
  inWords,
  NO_DETAILS,
  READINGS,
  readAs,
  sidebarOf,
  tidied,
  withAnswer,
  withCorrections,
  wrongIn,
} from "../shared/world/presets";
import type { Draft } from "../shared/world/servers";
import type { Bot, ServerId, World } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { AnswersSheet, MenuSheet, pickLabel, pointedAt, SidebarSheet } from "./Looks";
import { SeenInstead } from "./SeenInstead";
import { ownScreen } from "./screens";
import { Value } from "./Value";
import { goByOwn, presetsOf, together } from "./words";

/** What the form starts from. */
export type From =
  | { what: "new"; server: ServerId | null }
  | { what: "copy"; server: ServerId }
  | { what: "edit"; id: string; focus: DetailKey | null };

/** What's filled in, and which bot is looked through. */
interface Filled extends Draft {
  bot: string | null;
}

function startOf(world: World, from: From): Filled {
  const presets = presetsOf(world);
  if (from.what === "edit") {
    const preset = presets.own.find((one) => one.id === from.id);
    if (preset !== undefined) {
      const { id, name, server, details, copied } = preset;
      return { id, name, server, details, copied, bot: null };
    }
  }
  const server = from.what === "edit" ? "hugo" : (from.server ?? world.playsOn);
  const shipped = from.what === "copy" ? presets.shipped[server] : undefined;
  const details = shipped === undefined ? NO_DETAILS : withCorrections(shipped);
  return {
    id: `own-${Date.now()}`,
    name: shipped === undefined ? "" : `My ${nameAt(server, world.bots)}`,
    server,
    details,
    copied: shipped === undefined ? null : { version: shipped.version, details },
    bot: null,
  };
}

/** The sheet that's open over the form. */
type Pointing =
  | { at: "sidebar"; key: "money" | "starsLine" }
  | { at: "menu" }
  | { at: "answers"; key: "reply" | "paid" };

export function Maker({ from }: { from: From }) {
  const { world, act } = useWorld();
  const { openServer } = useShell();
  const { note } = useAppWindow();
  const manages = useManages();
  const [kept, keep] = useKept("draft", "");
  // What's typed is still there when the person comes back to the form.
  const [start] = useState(() =>
    kept === "" ? startOf(world, from) : (JSON.parse(kept) as Filled),
  );
  const [filled, setFilled] = useState<Filled>(start);
  const [pointing, setPointing] = useState<Pointing | null>(null);
  /** What the last click filled in: those arrive in their fields. */
  const [came, setCame] = useState<{ keys: readonly DetailKey[]; nth: number }>({
    keys: [],
    nth: 0,
  });
  const change = (more: Partial<Filled>) => {
    const next = { ...filled, ...more };
    setFilled(next);
    keep(JSON.stringify(next));
  };
  const fill = (values: Partial<Details>) => {
    change({ details: { ...filled.details, ...values } });
    setCame((now) => ({ keys: Object.keys(values) as DetailKey[], nth: now.nth + 1 }));
  };
  const before = presetsOf(world).own.find((one) => one.id === filled.id);
  const isNew = before === undefined;
  const serverName = nameAt(filled.server, world.bots);
  const there = world.bots.filter((bot) => bot.server === filled.server);
  const able = there.filter((bot) => manages(bot) && bot.state === "online");
  // With only one there's nothing to choose.
  const bot =
    able.find((one) => one.name === filled.bot) ?? (able.length === 1 ? able[0] : undefined);
  const wrong = DETAILS.filter(({ key }) => wrongIn(key, filled.details[key]) !== null);
  const changed = isNew
    ? null
    : differs(filled.details, before.details).length > 0 || filled.name !== before.name;
  const focus = from.what === "edit" ? from.focus : null;
  const field = (detail: Detail) => (
    <ValueField
      key={detail.key}
      detail={detail}
      details={filled.details}
      bot={bot}
      came={came.keys.includes(detail.key) ? came.nth : 0}
      focused={detail.key === focus}
      presetId={filled.id}
      onChange={(value) => change({ details: { ...filled.details, [detail.key]: value } })}
      onFill={fill}
      onPoint={() => {
        const { key } = detail;
        setPointing(
          key === "money" || key === "starsLine"
            ? { at: "sidebar", key }
            : key === "reply" || key === "paid"
              ? { at: "answers", key }
              : { at: "menu" },
        );
      }}
    />
  );
  const name = filled.name.trim();
  const save = () => {
    const { bot: _bot, ...draft } = filled;
    const details = { ...draft.details, paid: tidied("paid", draft.details.paid) };
    act({ type: "keep-preset", preset: { ...draft, name, details } });
    note(isNew ? `“${name}” is made. Put it on a bot to use it.` : `“${name}” is changed.`);
    openServer(ownScreen(filled.id), true);
  };
  const whole = useTabInView();
  return (
    // What the Tab key reaches stands above the bar at the bottom, not behind it.
    <div
      ref={whole}
      data-name="preset-maker"
      className="[&_:is(button,input,select,textarea)]:scroll-mb-20"
    >
      <Moves className="flex flex-col gap-3">
        <ScreenHead
          title={
            isNew
              ? filled.copied === null
                ? "New preset"
                : "Your own copy"
              : `Change “${before.name}”`
          }
        />
        <p data-name="own-responsibility">
          {isNew && filled.copied !== null
            ? `Everything in it is as the ${serverName} preset has it now, and you can change all of it. `
            : null}
          It's your own preset and your own responsibility: the commands in it are what your bots
          type. It holds nothing of a person: no receiver, no amount, no place.
        </p>
        <Panel name="preset-head" title="What it's for">
          <div className="flex flex-wrap items-start gap-x-6 gap-y-3">
            <Field name="preset-name" label="Its name">
              {({ id, describedBy }) => (
                <input
                  id={id}
                  aria-describedby={describedBy}
                  type="text"
                  maxLength={40}
                  autoComplete="off"
                  placeholder={`My ${serverName}`}
                  value={filled.name}
                  onChange={(event) => change({ name: event.target.value })}
                  className={cx(INPUT, "w-64 max-w-full")}
                />
              )}
            </Field>
            {isNew && filled.copied === null ? (
              <div className="flex flex-col gap-1">
                <span className="text-note font-semibold">Its server</span>
                <Select
                  label="Its server"
                  hideLabel
                  value={filled.server}
                  onChange={(event) =>
                    change({ server: event.target.value as ServerId, bot: null })
                  }
                >
                  {SERVERS.map((one) => (
                    <option key={one.id} value={one.id}>
                      {one.name}
                    </option>
                  ))}
                </Select>
              </div>
            ) : (
              <div className="flex flex-col gap-1">
                <span className="text-note font-semibold">Its server</span>
                <span className="flex h-8 items-center gap-2">
                  <ServerMark id={filled.server} size="size-6" />
                  {serverName}
                </span>
              </div>
            )}
          </div>
        </Panel>
        <LookThrough
          bots={there}
          server={serverName}
          chosen={bot}
          onChoose={(one) => change({ bot: one })}
        />
        <div className="grid items-start gap-cards @min-[44rem]:grid-cols-2">
          <Fields of="selling" field={field} />
          <Fields of="sidebar" field={field} />
          <Fields of="paying" field={field} />
          <div className="flex min-w-0 flex-col gap-cards">
            <Fields of="commands" field={field} />
            <Fields of="elsewhere" field={field} />
          </div>
        </div>
        <SaveBar
          isNew={isNew}
          why={
            name === ""
              ? "Give it a name first."
              : wrong.length > 0
                ? `Put right first: ${together(wrong.map(({ key }) => inWords(key)))}.`
                : changed === false
                  ? "Nothing is changed yet."
                  : null
          }
          means={isNew ? "No bot goes by it until you put it on one." : <Reaches id={filled.id} />}
          onSave={save}
        />
      </Moves>
      {pointing === null || bot === undefined ? null : pointing.at === "sidebar" ? (
        <SidebarSheet
          bot={bot}
          line={pointing.key}
          now={filled.details[pointing.key]}
          onPick={(label, kind) => {
            setPointing(null);
            fill({
              [pointing.key]: label,
              [pointing.key === "money" ? "moneyKind" : "starsKind"]: kind,
            });
          }}
          onClose={() => setPointing(null)}
        />
      ) : pointing.at === "menu" ? (
        <MenuSheet
          bot={bot}
          command={filled.details.sell}
          now={filled.details.button}
          onPick={(title, button) => {
            setPointing(null);
            fill({ title, button });
          }}
          onClose={() => setPointing(null)}
        />
      ) : (
        <AnswersSheet
          bot={bot}
          of={pointing.key}
          onPick={(pattern) => {
            setPointing(null);
            fill({
              [pointing.key]:
                pointing.key === "paid" ? withAnswer(filled.details.paid, pattern) : pattern,
            });
          }}
          onClose={() => setPointing(null)}
        />
      )}
    </div>
  );
}

/** Which bots have the change at once, and which wait for a yes. */
function Reaches({ id }: { id: string }) {
  const { world } = useWorld();
  const preset = presetsOf(world).own.find((one) => one.id === id);
  const own = goByOwn(world, id).filter((bot) => ownerOf(world, bot) === preset?.owner);
  const here =
    own.length === 0
      ? ""
      : `${together(own.map((bot) => bot.name))} ${own.length === 1 ? "goes" : "go"} by the new values at once. `;
  return (
    <>
      {here}
      {preset?.shared === true
        ? "Bots of others keep the old ones until someone with Manage on them accepts."
        : ""}
    </>
  );
}

/** Which bot is looked through: one the person manages, and that's online. */
function LookThrough({
  bots,
  server,
  chosen,
  onChoose,
}: {
  bots: readonly Bot[];
  server: string;
  chosen: Bot | undefined;
  onChoose: (name: string) => void;
}) {
  const manages = useManages();
  const able = bots.filter((bot) => manages(bot) && bot.state === "online");
  const others = bots.filter((bot) => !able.includes(bot));
  const whyNot = (bot: Bot) =>
    manages(bot)
      ? "It isn't online, so it sees nothing."
      : `You need Manage to look through it. ${bot.sharedBy} can give you that right.`;
  return (
    <Panel name="look-through" title="Which bot do you look through?">
      <div className="flex flex-col gap-2.5">
        <p className="text-muted-foreground">
          {able.length === 0
            ? bots.length === 0
              ? `None of your bots plays on ${server}, so there's nothing to point at. You can type every value.`
              : `None you can look through is online on ${server}, so there's nothing to point at. You can type every value.`
            : `${chosen === undefined ? "Choose one: it" : "It"} shows you what it sees on the server right now, and you point at what's meant. Every value can be typed too.`}
        </p>
        {able.length === 0 ? null : (
          <div className="flex flex-wrap gap-2">
            {able.map((bot) => (
              <button
                key={bot.name}
                type="button"
                data-name="look-through-bot"
                aria-pressed={bot === chosen}
                onClick={() => onChoose(bot.name)}
                className="flex items-center gap-2 surface-choice bg-muted px-2.5 py-1.5"
              >
                <BotTile name={bot.name} colour={bot.tile} size="sm" />
                <span className="font-mono font-semibold">{bot.name}</span>
              </button>
            ))}
          </div>
        )}
        {others.length === 0 ? null : (
          <ul className="flex flex-col gap-0.5 text-note text-muted-foreground">
            {others.map((bot) => (
              <li key={bot.name} data-name="not-through-it">
                <span className="font-mono">{bot.name}</span>: {whyNot(bot)}
              </li>
            ))}
          </ul>
        )}
      </div>
    </Panel>
  );
}

/** One part of the preset, with its fields. */
function Fields({ of, field }: { of: DetailGroup; field: (detail: Detail) => React.ReactNode }) {
  const { title, about } = GROUPS[of];
  return (
    <Panel name={`values-${of}`} title={title}>
      <div className="flex flex-col gap-3">
        <p className="text-note text-muted-foreground">{about}</p>
        {DETAILS.filter((one) => one.group === of).map(field)}
      </div>
    </Panel>
  );
}

function ValueField({
  detail,
  details,
  bot,
  came,
  focused,
  presetId,
  onChange,
  onFill,
  onPoint,
}: {
  detail: Detail;
  details: Details;
  /** The bot that's looked through; without one everything is typed. */
  bot: Bot | undefined;
  /** Another number each time a click filled this value in. */
  came: number;
  focused: boolean;
  presetId: string;
  onChange: (value: string) => void;
  onFill: (values: Partial<Details>) => void;
  onPoint: () => void;
}) {
  const { key, label, kind, example, hint } = detail;
  const value = details[key];
  const box = useRef<HTMLDivElement>(null);
  const wrong = wrongIn(key, value);
  useEffect(() => {
    const input = box.current?.querySelector<HTMLElement>("input, textarea, select");
    if (came > 0 && input != null) {
      arrive(input, { what: "word" });
      input.focus({ preventScroll: true });
      input.scrollIntoView({ block: "nearest" });
    }
  }, [came]);
  useEffect(() => {
    if (focused) {
      const input = box.current?.querySelector<HTMLElement>("input, textarea, select");
      box.current?.scrollIntoView({ block: "center" });
      input?.focus({ preventScroll: true });
    }
  }, [focused]);
  const points = bot === undefined ? null : pointedAt(key);
  const opens = key === "sell" && bot !== undefined;
  return (
    <div ref={box} data-value={key} className="flex min-w-0 flex-col gap-1.5">
      <Field
        name="preset-value"
        label={label}
        problem={wrong}
        hint={<Remark of={key} details={details} bot={bot} hint={hint} />}
      >
        {({ id, describedBy, invalid }) => (
          <div className="relative flex items-center gap-2">
            {kind === "texts" || kind === "patterns" ? (
              <textarea
                id={id}
                aria-describedby={describedBy}
                aria-invalid={invalid}
                rows={3}
                spellCheck={false}
                placeholder={example}
                value={value}
                onChange={(event) => onChange(event.target.value)}
                className={cx(INPUT, "h-auto w-full py-1.5 leading-5")}
              />
            ) : kind === "reading" ? (
              <select
                id={id}
                aria-describedby={describedBy}
                value={value}
                onChange={(event) => onChange(event.target.value)}
                className={cx(INPUT, "[&_option]:bg-popover [&_option]:text-popover-foreground")}
              >
                {READINGS.map((one) => (
                  <option key={one.value} value={one.value}>
                    {one.label}
                  </option>
                ))}
              </select>
            ) : (
              <input
                id={id}
                aria-describedby={describedBy}
                aria-invalid={invalid}
                type="text"
                spellCheck={false}
                autoComplete="off"
                placeholder={example}
                value={value}
                onChange={(event) => onChange(event.target.value)}
                className={cx(INPUT, "flex-1", kind === "command" && "font-mono")}
              />
            )}
            {points === null || bot === undefined ? null : (
              <Button
                data-name="pick-value"
                variant="outline"
                aria-label={pickLabel(key, bot)}
                onClick={onPoint}
              >
                <MousePointerClickIcon aria-hidden />
                {value === "" ? "Pick" : kind === "patterns" ? "Add" : "Change"}
              </Button>
            )}
            {opens ? (
              <Button
                data-name="open-menu"
                variant="outline"
                disabled={value === "" || wrong !== null}
                onClick={onPoint}
              >
                Open menu
              </Button>
            ) : null}
          </div>
        )}
      </Field>
      {opens ? (
        <p data-name="open-menu-says" className="text-note text-muted-foreground">
          {value === "" || wrong !== null
            ? "Fill in the command, and the menu can be opened to point at its button."
            : `${bot.name} types ${value}. If this command does more than open a menu, that happens too. Its job pauses for a moment, and nothing in the menu is clicked.`}
        </p>
      ) : null}
      <SeenInstead
        of={key}
        value={value}
        isOf={(one, picks) => picks[one.name]?.id === presetId}
        onUse={(next) => onFill({ [key]: kind === "patterns" ? withAnswer(value, next) : next })}
      />
    </div>
  );
}

/** What stands under a field: how a line is read right now, or the sentence with its blanks. */
function Remark({
  of,
  details,
  bot,
  hint,
}: {
  of: DetailKey;
  details: Details;
  bot: Bot | undefined;
  hint: string | undefined;
}) {
  const value = details[of];
  if (BLANKS[of] !== undefined && value !== "") {
    return (
      <>
        It reads: <Value of={of} value={value} /> {hint}
      </>
    );
  }
  if (of === "money" || of === "starsLine") {
    const kind = details[of === "money" ? "moneyKind" : "starsKind"];
    return value !== "" && kind === "" ? (
      "No bot reads it until you say how, right below."
    ) : (
      <LineNow label={value} kind={kind} bot={bot} />
    );
  }
  return hint ?? null;
}

/** The value of the line that's filled in: `Money: 120,50M`. It's only there right after it was picked. */
function LineNow({ label, kind, bot }: { label: string; kind: string; bot: Bot | undefined }) {
  const { world } = useWorld();
  const coming = useComing<HTMLSpanElement>();
  const line =
    bot === undefined
      ? undefined
      : sidebarOf(presetsOf(world).real[bot.server], bot).lines.find((one) => one.label === label);
  const read = line === undefined ? null : readAs(kind, line.value);
  return line === undefined || bot === undefined ? null : (
    <span ref={coming} data-name="read-now" className="relative">
      {line.label}: {line.value}
      {read === null ? ". Say how it's read." : `. ${bot.name} reads it as ${read}.`}
    </span>
  );
}

/**
 * Brings the whole control into view that the Tab key has reached: of a field to write in, the browser
 * shows no more than the line the caret is in. A click moves nothing (D2-8).
 */
function useTabInView() {
  const whole = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const box = whole.current;
    const show = (event: KeyboardEvent) => {
      if (event.key === "Tab" && event.target instanceof HTMLElement) {
        event.target.scrollIntoView({ block: "nearest" });
      }
    };
    box?.addEventListener("keyup", show);
    return () => box?.removeEventListener("keyup", show);
  }, []);
  return whole;
}

function SaveBar({
  isNew,
  why,
  means,
  onSave,
}: {
  isNew: boolean;
  /** Why it can't be kept yet; null if it can. */
  why: string | null;
  means: React.ReactNode;
  onSave: () => void;
}) {
  return (
    <div
      data-name="keep-bar"
      className="sticky -bottom-4 z-10 flex flex-wrap items-center gap-x-3 gap-y-2 surface-float p-3"
    >
      <p className="min-w-0 flex-1 basis-60">{why ?? means}</p>
      <Button className="scroll-mb-2!" disabled={why !== null} onClick={onSave}>
        {isNew ? "Make it" : "Keep the changes"}
      </Button>
    </div>
  );
}
