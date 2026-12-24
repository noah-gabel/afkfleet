// A server's sidebar as the game draws it: a dark, see-through panel at the right of the world, its title
// in the middle, the lines under it, their numbers at the right edge. Whoever fills in a preset clicks the
// line that's meant. The user's own file writes it in the game's letters, every other in the app's.
import { GameText, HAS_SCREENS } from "../shared/pictures/GameText";
import { cx } from "../shared/ui";
import { guessedKind } from "../shared/world/presets";
import { moveByArrows } from "./useArrows";

export interface SidebarLine {
  label: string;
  value: string;
}

export function GameSidebar({
  title,
  lines,
  now,
  onPick,
}: {
  title: string;
  lines: readonly SidebarLine[];
  /** The line that's filled in already. */
  now: string;
  onPick: (line: SidebarLine) => void;
}) {
  // Only a line with a number in it can be meant.
  const canBe = ({ value }: SidebarLine) => guessedKind(value) !== "";
  const first = lines.find((one) => one.label === now && canBe(one)) ?? lines.find(canBe);
  return (
    <div
      data-name="game-sidebar"
      className="flex min-h-64 items-center justify-end overflow-hidden rounded-lg bg-game-scene text-game-fg"
    >
      {/* biome-ignore lint/a11y/noStaticElementInteractions: only the arrow keys between its buttons */}
      <div
        onKeyDown={moveByArrows}
        className={cx("bg-game-panel", HAS_SCREENS ? "min-w-56" : "w-3/5 min-w-56 font-mono")}
      >
        <p
          data-name="game-sidebar-title"
          className={cx(
            "flex items-center justify-center bg-game-head font-semibold",
            HAS_SCREENS ? "h-[calc(var(--pixel)*13)]" : "h-8",
          )}
        >
          <Words text={title} />
        </p>
        <ul>
          {lines.map((line) => (
            <li key={line.label}>
              {canBe(line) ? (
                <button
                  type="button"
                  data-name="sidebar-line"
                  aria-label={`${line.label}: ${line.value}`}
                  aria-pressed={line.label === now}
                  tabIndex={line === first ? 0 : -1}
                  onClick={() => onPick(line)}
                  className={cx(
                    LINE,
                    "motion-fade hover:bg-game-lit focus-visible:bg-game-lit focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-game-fg aria-pressed:bg-game-lit",
                  )}
                >
                  <Words text={line.label} />
                  <Words text={line.value} />
                </button>
              ) : (
                <span className={LINE}>
                  <Words text={line.label} />
                  <Words text={line.value} />
                </span>
              )}
            </li>
          ))}
        </ul>
      </div>
    </div>
  );
}

const LINE = cx(
  "flex w-full items-center justify-between gap-6 text-left",
  HAS_SCREENS ? "h-[calc(var(--pixel)*13)] px-[calc(var(--pixel)*3)]" : "h-8 px-2.5",
);

/** `text` as the game writes it, where this file can. */
export function Words({ text }: { text: string }) {
  return HAS_SCREENS ? <GameText text={text} /> : <span className="min-w-0 truncate">{text}</span>;
}
