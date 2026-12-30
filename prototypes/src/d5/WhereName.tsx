// Where a player's name stands in a line that nobody is named for: its words are buttons, and the one that's
// pressed is the name. The app works out the form from it: a tag before the name is another one for others.
import type { KeyboardEvent } from "react";
import { moveByArrows } from "../d9/useArrows";
import { cx } from "../shared/ui";
import { formOf, inWords } from "../shared/world/chatRules";

/** The words of `text` near its start that could be a name, and what stands between them. */
function wordsOf(text: string): readonly { from: number; text: string; isWord: boolean }[] {
  const pieces: { from: number; text: string; isWord: boolean }[] = [];
  let at = 0;
  for (const { 0: word, index } of text.matchAll(/[~.*]?[\p{L}\p{N}_]+/gu)) {
    if (index > at) {
      pieces.push({ from: at, text: text.slice(at, index), isWord: false });
    }
    // A name stands near the start, or the app wouldn't look for it there.
    pieces.push({ from: index, text: word, isWord: index <= 40 });
    at = index + word.length;
  }
  return at < text.length ? [...pieces, { from: at, text: text.slice(at), isWord: false }] : pieces;
}

export function WhereName({
  text,
  pattern,
  onChoose,
}: {
  text: string;
  /** The form it makes now; empty while none is chosen. */
  pattern: string;
  onChoose: (pattern: string) => void;
}) {
  const line = text.trim();
  const pieces = wordsOf(line);
  const formAt = ({ from, text: word }: { from: number; text: string }) =>
    formOf(line, from, from + word.length);
  const chosen = pieces.findIndex((piece) => piece.isWord && formAt(piece) === pattern);
  const firstWord = pieces.findIndex(({ isWord }) => isWord);
  return (
    <div className="flex flex-col gap-1.5">
      <p id="where-name" className="font-semibold">
        Press on the player's name.
      </p>
      <fieldset
        data-name="where-name"
        aria-labelledby="where-name"
        onKeyDown={(event: KeyboardEvent<HTMLFieldSetElement>) => moveByArrows(event)}
        className="rounded-md bg-console-bg p-2 font-mono text-xs leading-7 break-words text-console-fg"
      >
        {pieces.map((piece, nth) =>
          piece.isWord ? (
            <button
              key={piece.from}
              type="button"
              data-name="name-word"
              aria-pressed={nth === chosen}
              tabIndex={nth === (chosen === -1 ? firstWord : chosen) ? 0 : -1}
              onClick={() => onChoose(formAt(piece))}
              className={cx(
                "min-h-6 rounded-sm px-0.5 control-size -outline-offset-1",
                nth === chosen
                  ? "bg-primary/20 font-semibold outline-1 outline-primary"
                  : "underline decoration-console-muted decoration-dotted underline-offset-4 hover:bg-primary/10",
              )}
            >
              {piece.text}
            </button>
          ) : (
            <span key={piece.from} className="whitespace-pre-wrap">
              {piece.text}
            </span>
          ),
        )}
      </fieldset>
      <p data-name="the-form" aria-live="polite" className="text-note text-muted-foreground">
        {pattern === ""
          ? "The app then knows a player's line by where the name stands."
          : `A player's line looks like “${inWords(pattern)}”, whatever its tag is and whoever wrote it.`}
      </p>
    </div>
  );
}
