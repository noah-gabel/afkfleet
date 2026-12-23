// A line's sentence. In the list its blanks are buttons that open what fills them; in the catalogue and
// in the Workshop's example they're only drawn.
import { useState } from "react";
import { listed } from "../../shared/format";
import { ItemIcon } from "../../shared/icons";
import { Sheet } from "../../shared/Sheet";
import { Button, cx, Segmented } from "../../shared/ui";
import { itemLook, SPAWNER_STARS } from "../../shared/world/items";
import type { Bot } from "../../shared/world/types";
import type { RoutineLine } from "../own";
import { AmountField, IntervalField, NumberField, PlayerField } from "../shared/fields";
import { ItemWindow } from "../shared/ItemPicker";
import { Popover } from "../shared/Popover";
import { PriceList } from "../shared/Prices";
import { type BlankId, sentenceOf } from "./lines";

/** How a blank looks: a word that can be changed, or a gap that wants filling. */
export function blankLook(empty: boolean): string {
  return cx(
    "inline-block max-w-full rounded-md px-1.5 text-left font-semibold break-words",
    empty
      ? "border border-dashed border-warning tone-warning tone-word"
      : "bg-accent text-primary underline decoration-dotted underline-offset-4",
  );
}
const BUTTON = "hover:bg-primary hover:text-primary-foreground";

/** `line`'s sentence, only to read. */
export function StillSentence({ line }: { line: RoutineLine }) {
  return (
    <span className="leading-7">
      {sentenceOf(line).map((piece, at) =>
        typeof piece === "string" ? (
          // biome-ignore lint/suspicious/noArrayIndexKey: a sentence's pieces never change places
          <span key={at}>{piece} </span>
        ) : (
          <span key={piece.blank}>
            <span className={blankLook(piece.empty)}>
              <InBlank text={piece.text} items={piece.items} />
            </span>{" "}
          </span>
        ),
      )}
    </span>
  );
}

/** What stands in a blank: its words, and before an item's name its picture. */
function InBlank({ text, items = [] }: { text: string; items?: readonly string[] | undefined }) {
  const [first] = items;
  return first === undefined ? (
    text
  ) : (
    <span className="inline-flex max-w-full items-center gap-1.5 align-middle">
      <ItemIcon item={itemLook(first)} className="size-5 shrink-0" />
      {/* The button's own line doesn't reach into a box of its own. */}
      <span className="min-w-0 underline decoration-dotted underline-offset-4">{text}</span>
    </span>
  );
}

const HOLDS: Record<BlankId, string> = {
  items: "Items",
  prices: "Items and their prices",
  to: "Who gets the money",
  when: "When",
};

/** `line`'s sentence with its blanks to fill. */
export function Sentence({
  bot,
  line,
  onChange,
}: {
  bot: Bot;
  line: RoutineLine;
  onChange: (line: RoutineLine) => void;
}) {
  const [open, setOpen] = useState<"items" | "prices" | null>(null);
  return (
    <div className="leading-7">
      {sentenceOf(line).map((piece, at) => {
        if (typeof piece === "string") {
          // biome-ignore lint/suspicious/noArrayIndexKey: a sentence's pieces never change places
          return <span key={at}>{piece} </span>;
        }
        const { blank, text, empty, items } = piece;
        const label = `${HOLDS[blank]}: ${empty ? "not filled in yet" : text}`;
        const look = cx(blankLook(empty), BUTTON);
        return (
          <span key={blank} data-blank={empty ? "empty" : "filled"}>
            {blank === "items" || blank === "prices" ? (
              <button
                type="button"
                aria-label={label}
                data-name="line-blank"
                aria-haspopup="dialog"
                onClick={() => setOpen(blank)}
                className={look}
              >
                <InBlank text={text} items={items} />
              </button>
            ) : (
              <Popover
                label={label}
                title={blank === "to" ? "Who gets the money?" : "When?"}
                trigger={text}
                triggerClassName={look}
              >
                {(close) => (
                  <>
                    {blank === "to" ? (
                      <PlayerField
                        label="Who gets the money?"
                        hint="It sends everything it has."
                        value={line.to}
                        onChange={(to) => onChange({ ...line, to })}
                      />
                    ) : (
                      <WhenFields line={line} onChange={onChange} />
                    )}
                    <Button size="sm" className="self-end" onClick={close}>
                      Done
                    </Button>
                  </>
                )}
              </Popover>
            )}{" "}
          </span>
        );
      })}
      {open === "items" ? (
        <ItemWindow
          bot={bot}
          title={`What should ${bot.name} ${line.kind === "drop" ? "drop" : "sell"}?`}
          picked={line.items}
          onDone={(items) => {
            onChange({ ...line, items });
            setOpen(null);
          }}
        />
      ) : null}
      {open === "prices" ? (
        <Sheet
          name="price-window"
          title={`What should ${bot.name} auction?`}
          wide
          onClose={() => setOpen(null)}
          footer={
            <>
              <output className="min-w-0 flex-1 truncate text-muted-foreground">
                {Object.keys(line.prices).length === 0
                  ? "Nothing picked yet"
                  : listed(Object.keys(line.prices))}
              </output>
              <Button onClick={() => setOpen(null)}>Done</Button>
            </>
          }
        >
          <p className="text-muted-foreground">
            Each item with its price, for up to 64 of it together.
          </p>
          <PriceList
            bot={bot}
            prices={line.prices}
            onChange={(prices) => onChange({ ...line, prices })}
          />
        </Sheet>
      ) : null}
    </div>
  );
}

type By = NonNullable<RoutineLine["by"]>;
const ON_PRESS: { value: By; label: string } = { value: "asked", label: "Only when I press it" };
const AGAIN = [{ value: "every", label: "Again and again" }, ON_PRESS] as const;

/** What makes each line come round, in its own words. */
const WAYS: Record<RoutineLine["kind"], readonly { value: By; label: string }[]> = {
  sell: AGAIN,
  auction: AGAIN,
  drop: AGAIN,
  vendor: AGAIN,
  payout: [
    { value: "level", label: "By balance" },
    { value: "every", label: "By time" },
    { value: "asked", label: "When I press it" },
  ],
  eat: [{ value: "level", label: "When hungry" }, ON_PRESS],
  stars: [{ value: "level", label: "By its stars" }, ON_PRESS],
};

/** What the "when" of `line` can be: by itself, with its number, or only on a press. */
function WhenFields({
  line,
  onChange,
}: {
  line: RoutineLine;
  onChange: (line: RoutineLine) => void;
}) {
  return (
    <>
      <span className="self-start">
        <Segmented
          label="When"
          values={WAYS[line.kind]}
          value={line.by}
          onChange={(by) => onChange({ ...line, by })}
        />
      </span>
      {line.by === null ? null : line.by === "asked" ? (
        <span className="text-note text-muted-foreground">
          It waits for “Do it now” on its line.
        </span>
      ) : line.by === "every" ? (
        <IntervalField
          label="Every"
          minutes={line.minutes}
          tooLow="Not under 1 minute: the first line needs its time too."
          onChange={(minutes) => onChange({ ...line, minutes })}
        />
      ) : (
        <LevelField line={line} onChange={onChange} />
      )}
    </>
  );
}

function LevelField({
  line,
  onChange,
}: {
  line: RoutineLine;
  onChange: (line: RoutineLine) => void;
}) {
  const toLevel = (level: number) => onChange({ ...line, level });
  switch (line.kind) {
    case "payout":
      return (
        <AmountField
          label="When it has more than"
          hint="10M, 500K or 900."
          value={line.level}
          onChange={toLevel}
        />
      );
    case "stars":
      return (
        <NumberField
          label="When it has"
          unit="stars"
          value={line.level}
          min={SPAWNER_STARS}
          max={100_000}
          step={SPAWNER_STARS}
          tooLow={`At least ${SPAWNER_STARS}: that's one spawner.`}
          onChange={toLevel}
        />
      );
    case "eat":
      return (
        <NumberField
          label="Hungry means below"
          unit="of 20"
          value={line.level}
          min={2}
          max={20}
          onChange={toLevel}
        />
      );
    default:
      return null;
  }
}
