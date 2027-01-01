// Lines that can be pressed: all of them are one stop of the Tab key, and the arrow keys go
// from one to the next. Where only some lines are shown, each has the way to what stood around it.
import { ListTreeIcon } from "lucide-react";
import { type KeyboardEvent, useCallback, useState } from "react";
import { useIsCompact, useTip } from "../frame/window";

/** Which row the keys are at, by its number; until then, and once they left, it's the newest of `rows`. */
export function useRowKeys(rows: readonly number[]) {
  const [at, setAt] = useState<number | null>(null);
  const stop = at !== null && rows.includes(at) ? at : (rows.at(-1) ?? null);
  const onKeyDown = useCallback((event: KeyboardEvent<HTMLOListElement>) => {
    const { target, currentTarget } = event;
    const row = target instanceof Element ? target.closest<HTMLElement>("[data-row]") : null;
    const all = [...currentTarget.querySelectorAll<HTMLElement>("[data-row]")];
    const from = row === null ? -1 : all.indexOf(row);
    if (row === null || from === -1) {
      return;
    }
    // A page is what's in sight: in a small window that's four lines, and none is passed unseen.
    const page = currentTarget.clientHeight - row.offsetHeight;
    const above = all.findIndex(({ offsetTop }) => offsetTop >= row.offsetTop - page);
    const below = all.findLastIndex(({ offsetTop }) => offsetTop <= row.offsetTop + page);
    const to = {
      ArrowUp: from - 1,
      ArrowDown: from + 1,
      PageUp: Math.max(0, Math.min(from - 1, above)),
      PageDown: Math.min(all.length - 1, Math.max(from + 1, below)),
      Home: 0,
      End: all.length - 1,
    }[event.key];
    if (to === undefined) {
      return;
    }
    event.preventDefault();
    if (to <= 0) {
      // Up to what stands over the first line, which has the page before it loaded.
      currentTarget.scrollTop = 0;
    }
    const next = to < 0 ? undefined : all[to];
    if (next !== undefined) {
      const id = Number(next.dataset.row);
      if (!Number.isNaN(id)) {
        setAt(id);
      }
      next.querySelector("button")?.focus({ preventScroll: to === 0 });
    }
  }, []);
  return { stop, setAt, onKeyDown };
}

/** From a line under a filter to where it stands among all of them. */
export function Around({
  id,
  isStop,
  onAround,
}: {
  id: number;
  isStop: boolean;
  onAround: (id: number) => void;
}) {
  const tip = useTip();
  const isCompact = useIsCompact();
  return (
    <button
      type="button"
      data-name="show-around"
      aria-label="Show around it"
      tabIndex={isStop ? 0 : -1}
      onClick={() => onAround(id)}
      {...(isCompact ? tip("Show around it", "top") : {})}
      className="inline-flex h-5.5 shrink-0 items-center gap-1 rounded-sm px-1 font-sans text-mark whitespace-nowrap text-console-muted -outline-offset-2 hover:text-console-fg hover:underline"
    >
      <ListTreeIcon aria-hidden className="size-3.5" />
      {isCompact ? null : "Show around it"}
    </button>
  );
}
