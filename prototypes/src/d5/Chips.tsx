// The filters over the lines, in options B and D, each with how many of its lines came since somebody looked.
import { moveByArrows } from "../d9/useArrows";
import { count } from "../shared/format";
import { cx } from "../shared/ui";

/** Each keeps the room of its count, so none moves as the numbers come and go. */
export function Chips<T extends string>({
  chips,
  names,
  loud,
  chosen,
  newIn,
  onChoose,
}: {
  chips: readonly T[];
  names: Readonly<Record<T, string>>;
  /** Those whose count stands out. */
  loud: readonly T[];
  chosen: T;
  newIn: (chip: T) => number;
  onChoose: (chip: T) => void;
}) {
  return (
    <fieldset
      data-name="chips"
      aria-label="Which lines"
      onKeyDown={moveByArrows}
      className="mb-2 flex shrink-0 flex-wrap gap-1"
    >
      {chips.map((chip) => {
        const many = newIn(chip);
        const isChosen = chip === chosen;
        return (
          <button
            key={chip}
            type="button"
            data-name={`chip-${chip}`}
            aria-pressed={isChosen}
            tabIndex={isChosen ? 0 : -1}
            onClick={() => onChoose(chip)}
            className="inline-flex h-7 items-center gap-1.5 surface-choice pr-1.5 pl-2.5 text-note font-semibold whitespace-nowrap control-size"
          >
            {names[chip]}
            <span
              data-name="chip-new"
              className={cx(
                "inline-flex h-4.5 min-w-6.5 items-center justify-center rounded-full px-1 font-mono text-mark",
                many > 0 &&
                  (loud.includes(chip)
                    ? "bg-count font-semibold text-count-foreground"
                    : "text-muted-foreground"),
              )}
            >
              {many === 0 ? null : (
                <>
                  <span aria-hidden="true">{many > 99 ? "99+" : many}</span>
                  <span className="sr-only">, {count(many)} new</span>
                </>
              )}
            </span>
          </button>
        );
      })}
    </fieldset>
  );
}
