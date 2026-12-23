// The item window: a searchable grid of items, what the bot carries first. A click picks an item and a
// second one lets it go again; closing the window in any way keeps what's picked. The arrow keys move
// inside a grid, so each grid is one stop for the Tab key.
import { CheckIcon, SearchIcon } from "lucide-react";
import { type KeyboardEvent, useId, useState } from "react";
import { count, listed } from "../../shared/format";
import { ItemIcon } from "../../shared/icons";
import type { ItemIconName } from "../../shared/itemDrawings";
import { HAS_TEXTURES } from "../../shared/pictures/Pixels";
import { Sheet } from "../../shared/Sheet";
import { Button, cx } from "../../shared/ui";
import { countOf, ITEMS, knownItem } from "../../shared/world/items";
import type { Bot } from "../../shared/world/types";

interface Offered {
  name: string;
  icon: ItemIconName;
  /** How many the bot has. */
  has: number;
}

/** The picker by itself, for a step that is about items anyway. */
export function ItemPicker({
  bot,
  picked,
  onChange,
  blocks = false,
}: {
  bot: Bot;
  picked: readonly string[];
  onChange: (picked: readonly string[], last: string) => void;
  /** Only what can be mined and placed. */
  blocks?: boolean;
}) {
  const [search, setSearch] = useState("");
  const searchId = useId();
  const fits = (name: string) =>
    name.toLowerCase().includes(search.trim().toLowerCase()) &&
    (!blocks || knownItem(name)?.block === true);
  const carried: Offered[] = [];
  for (const slot of bot.slots) {
    if (slot !== null && !carried.some((one) => one.name === slot.name) && fits(slot.name)) {
      carried.push({ name: slot.name, icon: slot.icon, has: countOf(bot.slots, slot.name) });
    }
  }
  const others = ITEMS.filter(
    (one) => fits(one.name) && !carried.some((has) => has.name === one.name),
  ).map((one) => ({ name: one.name, icon: one.icon, has: 0 }));
  const toggle = (name: string) =>
    onChange(
      picked.includes(name) ? picked.filter((one) => one !== name) : [...picked, name],
      name,
    );
  return (
    <div className="flex flex-col gap-3">
      <div className="relative">
        <SearchIcon aria-hidden className="absolute top-2 left-2.5 size-4 text-muted-foreground" />
        <input
          data-name="item-search"
          id={searchId}
          type="search"
          aria-label={blocks ? "Search blocks" : "Search items"}
          placeholder={blocks ? "Search blocks" : "Search items"}
          value={search}
          onChange={(event) => setSearch(event.target.value)}
          className="h-8 w-full rounded-lg border border-input bg-background pr-2 pl-8 text-sm placeholder:text-muted-foreground"
        />
      </div>
      {carried.length === 0 && others.length === 0 ? (
        <p className="rounded-lg border border-dashed border-input px-4 py-8 text-center text-muted-foreground">
          Nothing is called “{search.trim()}”.
        </p>
      ) : null}
      <Grid title="In its inventory now" items={carried} picked={picked} onToggle={toggle} />
      <Grid
        title={blocks ? "All other blocks" : "All other items"}
        items={others}
        picked={picked}
        onToggle={toggle}
      />
    </div>
  );
}

function Grid({
  title,
  items,
  picked,
  onToggle,
}: {
  title: string;
  items: readonly Offered[];
  picked: readonly string[];
  onToggle: (name: string) => void;
}) {
  const titleId = useId();
  const [stop, setStop] = useState<string | null>(null);
  if (items.length === 0) {
    return null;
  }
  const tabStop = items.some((one) => one.name === stop) ? stop : items[0]?.name;
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    const cells = [...event.currentTarget.querySelectorAll<HTMLElement>("button")];
    const now = event.target instanceof HTMLElement ? cells.indexOf(event.target) : -1;
    const top = cells[0]?.offsetTop;
    const columns = cells.filter((cell) => cell.offsetTop === top).length;
    const step = { ArrowRight: 1, ArrowLeft: -1, ArrowDown: columns, ArrowUp: -columns }[event.key];
    if (step !== undefined && now !== -1) {
      event.preventDefault();
      cells[now + step]?.focus();
    }
  };
  return (
    <section aria-labelledby={titleId} className="flex flex-col gap-1.5">
      <h3 id={titleId} className="text-note font-semibold text-muted-foreground">
        {title}
      </h3>
      {/* biome-ignore lint/a11y/noStaticElementInteractions: only the arrow keys between its buttons */}
      <div
        onKeyDown={onKeyDown}
        className="grid grid-cols-[repeat(auto-fill,minmax(5.25rem,1fr))] gap-1.5"
      >
        {items.map((one) => {
          const isPicked = picked.includes(one.name);
          return (
            <button
              key={one.name}
              type="button"
              tabIndex={one.name === tabStop ? 0 : -1}
              data-name="item-choice"
              aria-pressed={isPicked}
              aria-label={one.has === 0 ? one.name : `${one.name}, it has ${count(one.has)}`}
              onFocus={() => setStop(one.name)}
              onClick={() => onToggle(one.name)}
              className="relative flex min-h-20 flex-col items-center gap-1 surface-choice px-1 pt-2 pb-1.5 text-center"
            >
              <ItemIcon item={one} className="size-7" />
              <span className="text-xs leading-4">{one.name}</span>
              {one.has === 0 ? null : (
                <span
                  className={cx(
                    "absolute top-1 left-1.5 font-mono text-tiny font-semibold",
                    HAS_TEXTURES && "text-rimmed",
                  )}
                >
                  {count(one.has)}
                </span>
              )}
              {isPicked ? (
                <span className="absolute top-1 right-1 inline-flex size-4 items-center justify-center rounded-full bg-primary text-primary-foreground">
                  <CheckIcon aria-hidden className="size-3" />
                </span>
              ) : null}
            </button>
          );
        })}
      </div>
    </section>
  );
}

/** The item window as a sheet. With `single`, a pick closes it. */
export function ItemWindow({
  bot,
  title,
  picked,
  single = false,
  blocks = false,
  onDone,
}: {
  bot: Bot;
  title: string;
  picked: readonly string[];
  single?: boolean;
  blocks?: boolean;
  /** Gets what's picked when the window closes. */
  onDone: (picked: readonly string[]) => void;
}) {
  const [chosen, setChosen] = useState(picked);
  const done = () => onDone(chosen);
  return (
    <Sheet
      name="item-window"
      title={title}
      wide
      onClose={done}
      footer={
        single ? undefined : (
          <>
            <output className="min-w-0 flex-1 truncate text-muted-foreground">
              {chosen.length === 0 ? "Nothing picked yet" : `Picked: ${listed(chosen)}`}
            </output>
            <Button onClick={done}>Done</Button>
          </>
        )
      }
    >
      <ItemPicker
        bot={bot}
        picked={chosen}
        blocks={blocks}
        onChange={(next, last) => (single ? onDone([last]) : setChosen(next))}
      />
    </Sheet>
  );
}
