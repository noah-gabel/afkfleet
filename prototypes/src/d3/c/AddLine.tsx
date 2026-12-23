// "Add": the lines this bot's server offers, each as its sentence with its blanks still empty. A line
// that was removed before comes as it was left.
import { NoPreset, PresetOff } from "../../shared/PresetOff";
import { usePreset } from "../../shared/preset";
import { Sheet } from "../../shared/Sheet";
import { Badge } from "../../shared/ui";
import type { Bot } from "../../shared/world/types";
import type { LineKind, RoutineSetup } from "../own";
import { LINES, lineWords, newLine } from "./lines";
import { StillSentence } from "./Sentence";

export function AddLine({
  bot,
  setup,
  onAdd,
  onClose,
}: {
  bot: Bot;
  setup: RoutineSetup;
  onAdd: (kind: LineKind) => void;
  onClose: () => void;
}) {
  const preset = usePreset()(bot);
  const offered = LINES.filter((one) => preset === "on" || !one.needsPreset);
  return (
    <Sheet name="line-choices" title="What else should it do?" wide onClose={onClose}>
      <ul className="flex flex-col gap-2">
        {offered.map((one) => {
          const kept = setup.shelf.find((line) => line.kind === one.kind);
          const line = kept ?? newLine(one.kind, "");
          const has = !one.many && setup.lines.some((it) => it.kind === one.kind);
          return (
            <li key={one.kind}>
              <button
                type="button"
                data-name="line-choice"
                disabled={has}
                aria-label={`Add: ${lineWords(line)}`}
                onClick={() => onAdd(one.kind)}
                className="flex w-full items-start gap-3 rounded-lg border bg-card p-3 text-left hover:bg-accent disabled:opacity-60 disabled:hover:bg-card"
              >
                <span className="flex min-w-0 flex-1 flex-col gap-0.5">
                  <StillSentence line={line} />
                  <span className="text-[0.8rem] text-muted-foreground">
                    {has
                      ? "Already in the list."
                      : kept === undefined
                        ? one.about
                        : "As you left it."}
                  </span>
                </span>
                {one.from === "alex" ? <Badge>by alex</Badge> : null}
              </button>
            </li>
          );
        })}
      </ul>
      {preset === "off" ? <PresetOff why="to sell and pay out" /> : null}
      {preset === "none" ? <NoPreset bot={bot} what="Selling, payouts and the auction" /> : null}
    </Sheet>
  );
}
