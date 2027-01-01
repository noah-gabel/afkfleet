// "Show lines like this as …" (D5-2): a press on a line says which lines are meant, which kind they are, and how
// that kind looks: its chip's name, colour, icon and one of four looks, with real lines as they'd look before
// anything is saved. For the person themself, or, as an admin, for the fleet (D5-3). And the list of all kinds.
import { useState } from "react";
import { INPUT } from "../../d3/shared/fields";
import { ONLY_THE_NAME, useSeesInside } from "../../d9/inside";
import { Sheet } from "../../shared/Sheet";
import { Button, cx, Segmented, Select } from "../../shared/ui";
import { COLOURS, fits, ICON_IDS, inWords, type Read } from "../../shared/world/chatRules";
import { goesBy } from "../../shared/world/known";
import type { KindLooks, KindStyle } from "../../shared/world/room";
import type { Bot } from "../../shared/world/types";
import { useWorld } from "../../shared/world/world";
import { COLOUR_NAMES, ICONS, inColour } from "../looks";
import { ofShown } from "../reads";
import { KindChip, ShownLine } from "./KindParts";
import { canSort, type Kind, LOOK_NAMES, LOOKS, newId, startFor, whyFixed } from "./kinds";
import { useKinds } from "./useKinds";

const NEW = "new";
const styleOf = ({ name, colour, icon, look }: Kind): KindStyle => ({ name, colour, icon, look });
const sameStyle = (one: KindStyle, other: KindStyle) =>
  one.name === other.name &&
  one.colour === other.colour &&
  one.icon === other.icon &&
  one.look === other.look;

/** What a kind's chip may be called. */
const NAME_MOST = 16;

export function KindSheet({
  bot,
  read,
  kindId,
  reads,
  onClose,
}: {
  bot: Bot;
  /** The line that was pressed; null where a kind was chosen in the list. */
  read: Read | null;
  /** The kind that was chosen in the list. */
  kindId?: string;
  reads: readonly Read[];
  onClose: () => void;
}) {
  const { kinds, kindOf, fleet, mine, save, isAdmin } = useKinds(bot.server);
  const current = read === null ? null : kindOf(read);
  const fixed = read === null ? null : whyFixed(read);
  const sortable = read !== null && canSort(read);
  const [target, setTarget] = useState(kindId ?? current?.id ?? NEW);
  const [forFleet, setForFleet] = useState(false);
  const start = read === null ? null : startFor(read.text);
  const fresh: KindStyle = {
    name:
      (start?.words.replace(/[^\p{L}\p{N} ]/gu, "").trim() ?? "").slice(0, NAME_MOST) || "My kind",
    colour: COLOURS.find((one) => !kinds.some((kind) => kind.colour === one)) ?? 5,
    icon: "star",
    look: "normal",
  };
  const chosen = kinds.find(({ id }) => id === target) ?? null;
  const [drafts, setDrafts] = useState<Readonly<Record<string, KindStyle>>>({});
  const style = drafts[target] ?? (chosen === null ? fresh : styleOf(chosen));
  const set = (change: Partial<KindStyle>) =>
    setDrafts({ ...drafts, [target]: { ...style, ...change } });

  // Whose kind it is decides for whom it can be changed: a person's own kind is theirs alone.
  const onlyMine = chosen?.whose === "mine";
  const toFleet = forFleet && isAdmin && !onlyMine;
  const moves = read !== null && sortable && target !== (current?.id ?? null);
  const drawn: Kind = {
    id: chosen?.id ?? NEW,
    ...style,
    colour: COLOURS.find((one) => one === style.colour) ?? 8,
    icon: ICON_IDS.find((one) => one === style.icon) ?? "star",
    whose: chosen?.whose ?? (toFleet ? "fleet" : "mine"),
    isMine: false,
    never: chosen?.never ?? null,
  };
  /** The lines among those shown that this is about. */
  const caught =
    read !== null && (moves || current === null)
      ? reads.filter(
          (one) => canSort(one) && start !== null && fits("start", start.pattern, one.text),
        )
      : reads.filter((one) => kindOf(one)?.id === target);
  const isChanged = chosen === null || !sameStyle(style, styleOf(chosen));
  const name = style.name.trim();
  const wrong =
    name === ""
      ? "The chip needs a name."
      : kinds.some((one) => one.id !== chosen?.id && one.name.toLowerCase() === name.toLowerCase())
        ? `There's a kind called “${name}” already.`
        : null;
  const canSave = wrong === null && (isChanged || moves);

  const keep = () => {
    const layer = toFleet ? fleet : mine;
    const whose = toFleet ? "fleet" : "mine";
    const kept: KindStyle = { ...style, name };
    let id = target;
    let next: KindLooks = layer;
    if (chosen === null) {
      id = newId(whose, [...fleet.kinds, ...mine.kinds]);
      next = { ...next, kinds: [...next.kinds, { id, ...kept }] };
    } else if (isChanged) {
      next =
        chosen.whose === whose
          ? { ...next, kinds: next.kinds.map((one) => (one.id === id ? { id, ...kept } : one)) }
          : { ...next, styles: { ...next.styles, [id]: kept } };
    }
    if (moves && start !== null) {
      next = {
        ...next,
        rules: [
          { id: newId("rule", [...fleet.rules, ...mine.rules]), pattern: start.pattern, kind: id },
          ...next.rules.filter(({ pattern }) => pattern !== start.pattern),
        ],
      };
    }
    save(toFleet, next);
    onClose();
  };
  const backToFleets = () => {
    const { [target]: _own, ...styles } = mine.styles;
    save(false, { ...mine, styles });
    onClose();
  };

  return (
    <Sheet
      name="kind-sheet"
      title={read === null ? `Kind of line: ${chosen?.name ?? ""}` : "Show lines like this as …"}
      wide
      onClose={onClose}
      footer={
        <>
          <Button data-name="keep" disabled={!canSave} onClick={keep}>
            {toFleet ? "Save for the fleet" : "Save for me"}
          </Button>
          <Button data-name="cancel" variant="outline" onClick={onClose}>
            Cancel
          </Button>
          {chosen?.isMine === true ? (
            <Button data-name="back-to-fleet" variant="ghost" onClick={backToFleets}>
              Back to the fleet's look
            </Button>
          ) : null}
        </>
      }
    >
      <div className="flex flex-col gap-4">
        {read === null ? null : (
          <section className="flex flex-col gap-1.5">
            <div className="rounded-md bg-console-bg p-1.5 font-mono text-xs leading-5">
              <ShownLine read={read} kind={current} bot={bot.name} />
            </div>
            {fixed !== null ? (
              <p data-name="kind-fixed" className="text-note text-muted-foreground">
                {fixed} You can change how its kind looks.
              </p>
            ) : (
              <div className="flex flex-wrap items-center gap-2 text-sm">
                <span>
                  Lines that begin with{" "}
                  <span className="rounded-sm bg-muted px-1 font-mono text-xs">
                    {start === null ? "" : inWords(start.pattern)}
                  </span>{" "}
                  are
                </span>
                <Select
                  label="Their kind"
                  hideLabel
                  data-name="kind-target"
                  value={target}
                  onChange={({ currentTarget }) => setTarget(currentTarget.value)}
                >
                  {kinds.map((one) => (
                    <option key={one.id} value={one.id}>
                      {one.name}
                    </option>
                  ))}
                  <option value={NEW}>A new kind…</option>
                </Select>
              </div>
            )}
          </section>
        )}

        <section data-name="kind-style" className="flex flex-col gap-3">
          <label className="flex flex-wrap items-center gap-2 text-sm">
            <span className="w-24 shrink-0 text-muted-foreground">Chip's name</span>
            <input
              data-name="kind-name"
              value={style.name}
              maxLength={NAME_MOST}
              onChange={({ currentTarget }) => set({ name: currentTarget.value })}
              className={cx(INPUT, "w-48")}
            />
            {wrong === null ? null : (
              <span data-name="kind-wrong" className="text-note text-destructive">
                {wrong}
              </span>
            )}
          </label>
          <div className="flex flex-wrap items-center gap-2 text-sm">
            <span className="w-24 shrink-0 text-muted-foreground">Colour</span>
            <fieldset aria-label="Colour" data-name="kind-colours" className="flex flex-wrap gap-1">
              {COLOURS.map((one) => (
                <button
                  key={one}
                  type="button"
                  data-name={`colour-${one}`}
                  aria-label={COLOUR_NAMES[one]}
                  aria-pressed={style.colour === one}
                  onClick={() => set({ colour: one })}
                  style={inColour(one)}
                  className="inline-flex size-7 items-center justify-center rounded-md border border-transparent control-size aria-pressed:border-foreground"
                >
                  <span className="size-4 rounded-full bg-(--line)" />
                </button>
              ))}
            </fieldset>
          </div>
          <div className="flex flex-wrap items-center gap-2 text-sm">
            <span className="w-24 shrink-0 text-muted-foreground">Icon</span>
            <fieldset aria-label="Icon" data-name="kind-icons" className="flex flex-wrap gap-1">
              {ICON_IDS.map((one) => {
                const { Icon, name: label } = ICONS[one];
                return (
                  <button
                    key={one}
                    type="button"
                    data-name={`icon-${one}`}
                    aria-label={label}
                    aria-pressed={style.icon === one}
                    onClick={() => set({ icon: one })}
                    className="inline-flex size-7 items-center justify-center rounded-md border border-transparent text-muted-foreground control-size aria-pressed:border-foreground aria-pressed:text-foreground"
                  >
                    <Icon aria-hidden className="size-4" />
                  </button>
                );
              })}
            </fieldset>
          </div>
          <div className="flex flex-wrap items-center gap-2 text-sm">
            <span className="w-24 shrink-0 text-muted-foreground">Its lines</span>
            <Segmented
              label="How its lines look"
              values={LOOKS}
              value={style.look}
              onChange={(look) => {
                if (
                  drawn.never === null ||
                  !(look === "away" || (look === "quiet" && drawn.id === "warning"))
                ) {
                  set({ look });
                }
              }}
            />
            {drawn.never === null ? null : (
              <span data-name="kind-never" className="basis-full text-note text-muted-foreground">
                {drawn.never}
              </span>
            )}
            {style.look === "away" ? (
              <span className="basis-full text-note text-muted-foreground">
                Put away: its lines fold into one line with their count. A line that mentions{" "}
                {bot.name} is never folded.
              </span>
            ) : null}
          </div>
        </section>

        <section data-name="kind-preview" className="flex flex-col gap-1.5">
          <p className="text-sm">
            <span data-name="kind-caught" className="font-semibold">
              {ofShown(caught.length, reads)}
            </span>{" "}
            {caught.length === 0 ? "would look like this:" : "look like this then:"}
          </p>
          <div className="flex flex-col gap-0.5 rounded-md bg-console-bg p-1.5 font-mono text-xs leading-5">
            {(caught.length === 0 && read !== null ? [read] : caught.slice(-4)).map((one) => (
              <ShownLine key={one.id} read={one} kind={drawn} bot={bot.name} />
            ))}
            {caught.length === 0 && read === null ? (
              <span className="text-console-muted">No line of this kind among those shown.</span>
            ) : null}
          </div>
          <p className="flex flex-wrap items-center gap-1.5 text-note text-muted-foreground">
            <KindChip kind={drawn} filled means={false} /> looks exactly like the server's own
            message. <KindChip kind={drawn} filled={false} means={false} /> a player could have
            written it.
          </p>
        </section>

        <section className="flex flex-wrap items-center gap-2 text-sm">
          {isAdmin ? (
            <>
              <Segmented
                label="For whom"
                values={[
                  { value: "me", label: "For me" },
                  { value: "fleet", label: "For the fleet" },
                ]}
                value={toFleet ? "fleet" : "me"}
                onChange={(value) => setForFleet(value === "fleet" && !onlyMine)}
              />
              <span data-name="for-whom" className="text-note text-muted-foreground">
                {onlyMine
                  ? "This kind is your own."
                  : toFleet
                    ? "For every bot on this server, for everyone who hasn't changed it themselves."
                    : "Only you see this. It's kept with your account."}
              </span>
            </>
          ) : (
            <span data-name="for-whom" className="text-note text-muted-foreground">
              Only you see this. It's kept with your account. An admin sets the fleet's look.
            </span>
          )}
          <span className="basis-full text-note text-muted-foreground">
            A look changes nothing a job or a script reacts to.
          </span>
        </section>
      </div>
    </Sheet>
  );
}

/** All kinds of a server's lines, with whose each is, and the person's own rules. */
export function KindsList({
  bot,
  reads,
  onKind,
  onClose,
}: {
  bot: Bot;
  reads: readonly Read[];
  onKind: (id: string) => void;
  onClose: () => void;
}) {
  const { kinds, kindOf, fleet, mine, save, isAdmin } = useKinds(bot.server);
  const nameOf = (id: string) => kinds.find((one) => one.id === id)?.name ?? "a kind that's gone";
  const { world } = useWorld();
  const by = goesBy(world, bot);
  const isHidden = !useSeesInside()(bot);
  const WHOSE = {
    preset: by.what === "own" ? by.preset.name : "The server's preset",
    fleet: "The fleet's",
    mine: "Yours",
  } as const;
  return (
    <Sheet
      name="kinds-list"
      title="Kinds of line"
      wide
      onClose={onClose}
      footer={
        <Button data-name="cancel" variant="outline" onClick={onClose}>
          Close
        </Button>
      }
    >
      <div className="flex flex-col gap-3">
        <p className="flex flex-wrap items-center gap-1.5 text-note text-muted-foreground">
          <KindChip kind={kinds[0] ?? SAMPLE} filled means={false} /> looks exactly like the
          server's own message. <KindChip kind={kinds[0] ?? SAMPLE} filled={false} means={false} />{" "}
          a player could have written it. Press a line in the chat to sort lines like it.
        </p>
        {isHidden ? (
          <p data-name="rules-hidden" className="text-note text-muted-foreground">
            Which lines are of which kind stands in a preset that isn't shared. {ONLY_THE_NAME}
          </p>
        ) : null}
        <ul data-name="kinds" className="flex flex-col">
          {kinds.map((one) => (
            <li
              key={one.id}
              data-name={`kind-${one.id}`}
              className="flex flex-wrap items-center gap-x-3 gap-y-1 rule-t py-1.5 text-sm first:border-t-0"
            >
              <span className="flex w-32 shrink-0">
                <KindChip kind={one} filled withIcon means={false} />
              </span>
              <span className="w-24 shrink-0">{LOOK_NAMES[one.look]}</span>
              <span className="min-w-0 flex-1 text-note text-muted-foreground">
                {WHOSE[one.whose]}
                {one.isMine ? ", changed by you" : ""} ·{" "}
                {reads.filter((read) => kindOf(read)?.id === one.id).length} of the lines shown
              </span>
              <Button
                data-name={`change-${one.id}`}
                variant="outline"
                size="sm"
                onClick={() => onKind(one.id)}
              >
                Change
              </Button>
              {one.whose === "mine" || (one.whose === "fleet" && isAdmin) ? (
                <Button
                  data-name={`delete-${one.id}`}
                  variant="ghost"
                  size="sm"
                  onClick={() => {
                    const layer = one.whose === "fleet" ? fleet : mine;
                    save(one.whose === "fleet", {
                      ...layer,
                      kinds: layer.kinds.filter(({ id }) => id !== one.id),
                      rules: layer.rules.filter(({ kind }) => kind !== one.id),
                    });
                  }}
                >
                  Delete
                </Button>
              ) : null}
            </li>
          ))}
        </ul>
        {[
          { whose: "mine" as const, layer: mine, title: "Lines you sorted yourself" },
          { whose: "fleet" as const, layer: fleet, title: "Lines sorted for the fleet" },
        ].map(({ whose, layer, title }) =>
          layer.rules.length === 0 ? null : (
            <section key={whose} data-name={`rules-${whose}`} className="flex flex-col gap-1">
              <h3 className="text-sm font-semibold">{title}</h3>
              <ul className="flex flex-col">
                {layer.rules.map((rule) => (
                  <li
                    key={rule.id}
                    className="flex flex-wrap items-center gap-2 rule-t py-1.5 text-sm first:border-t-0"
                  >
                    <span className="min-w-0 flex-1">
                      Lines that begin with{" "}
                      <span className="rounded-sm bg-muted px-1 font-mono text-xs">
                        {inWords(rule.pattern)}
                      </span>{" "}
                      are {nameOf(rule.kind)}
                    </span>
                    {whose === "mine" || isAdmin ? (
                      <Button
                        data-name={`unsort-${rule.id}`}
                        variant="ghost"
                        size="sm"
                        onClick={() =>
                          save(whose === "fleet", {
                            ...layer,
                            rules: layer.rules.filter(({ id }) => id !== rule.id),
                          })
                        }
                      >
                        Delete
                      </Button>
                    ) : null}
                  </li>
                ))}
              </ul>
            </section>
          ),
        )}
      </div>
    </Sheet>
  );
}

const SAMPLE = { id: "sample", name: "Payment", colour: 3, icon: "coins" } as const;
