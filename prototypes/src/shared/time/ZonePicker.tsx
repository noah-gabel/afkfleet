// The time zone beside the wheels: a field that searches the browser's own zones by their cities and
// regions. Nothing looks up where the person is; it starts at the PC's zone.
import { CheckIcon, GlobeIcon, SearchIcon } from "lucide-react";
import { type KeyboardEvent, useEffect, useId, useMemo, useRef, useState } from "react";
import { cx } from "../ui";
import { aheadWords, allZones, cityOf, momentAt, PC_ZONE, wallAt } from "../world/schedule";
import { useWorld } from "../world/world";

/** How many are listed at once; typing narrows them. */
const LISTED = 40;

/** A zone's name as somebody types it: `America/New_York` is found by "new york". */
const searchable = (zone: string) => zone.toLowerCase().replaceAll("_", " ").replaceAll("/", " ");

/** The ones `wanted` finds, those whose city begins with it first. */
function found(zones: readonly string[], wanted: string): readonly string[] {
  const words = searchable(wanted).split(/\s+/).filter(Boolean);
  if (words.length === 0) {
    return [PC_ZONE, ...zones.filter((zone) => zone !== PC_ZONE)];
  }
  const fits = zones.filter((zone) => words.every((word) => searchable(zone).includes(word)));
  const begins = (zone: string) => cityOf(zone).toLowerCase().startsWith(words.join(" "));
  return [...fits.filter(begins), ...fits.filter((zone) => !begins(zone))];
}

export function ZonePicker({ zone, onChange }: { zone: string; onChange: (zone: string) => void }) {
  const { world } = useWorld();
  const id = useId();
  const around = useRef<HTMLDivElement>(null);
  const list = useRef<HTMLUListElement>(null);
  /** What's typed; null while the field only shows the zone. */
  const [wanted, setWanted] = useState<string | null>(null);
  const [marked, setMarked] = useState(0);
  const zones = useMemo(allZones, []);
  const open = wanted !== null;
  const all = open ? found(zones, wanted) : [];
  const listed = all.slice(0, LISTED);
  const moment = momentAt(world.clock);
  const time = (one: string) => new Date(wallAt(moment, one)).toISOString().slice(11, 16);
  const close = () => {
    setWanted(null);
    setMarked(0);
  };
  const pick = (one: string) => {
    onChange(one);
    close();
  };
  useEffect(() => {
    if (open) {
      list.current?.scrollIntoView({ block: "nearest" });
    }
  }, [open]);
  useEffect(() => {
    list.current?.querySelector(`[data-at="${marked}"]`)?.scrollIntoView({ block: "nearest" });
  }, [marked]);
  const onKeyDown = (event: KeyboardEvent) => {
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (step !== undefined) {
      event.preventDefault();
      if (open) {
        setMarked(Math.min(listed.length - 1, Math.max(0, marked + step)));
      } else {
        setWanted("");
      }
    } else if (event.key === "Enter") {
      event.preventDefault();
      const one = listed[marked];
      if (one !== undefined) {
        pick(one);
      }
    } else if (event.key === "Escape" && open) {
      // Only the list closes, and not the sheet it may stand in.
      event.preventDefault();
      event.stopPropagation();
      close();
    }
  };
  return (
    <div ref={around} data-name="zone-picker" className="relative flex min-w-0 flex-col gap-1">
      <label htmlFor={id} className="text-note font-semibold">
        Time zone
      </label>
      <span className="relative">
        {open ? (
          <SearchIcon
            aria-hidden
            className="absolute top-2 left-2.5 size-4 text-muted-foreground"
          />
        ) : (
          <GlobeIcon aria-hidden className="absolute top-2 left-2.5 size-4 text-muted-foreground" />
        )}
        <input
          id={id}
          type="text"
          role="combobox"
          aria-expanded={open}
          aria-controls={`${id}-list`}
          aria-autocomplete="list"
          {...(open && listed.length > 0 ? { "aria-activedescendant": `${id}-${marked}` } : {})}
          autoComplete="off"
          spellCheck={false}
          placeholder="Search a city"
          value={wanted ?? `${cityOf(zone)}, ${aheadWords(moment, zone)}`}
          onFocus={(event) => event.target.select()}
          onClick={() => setWanted((now) => now ?? "")}
          onChange={(event) => {
            setWanted(event.target.value);
            setMarked(0);
          }}
          onKeyDown={onKeyDown}
          onBlur={close}
          className="h-8 w-48 rounded-lg border border-input bg-background pr-2 pl-8 text-sm placeholder:text-muted-foreground"
        />
      </span>
      {open ? (
        <ul
          ref={list}
          id={`${id}-list`}
          // biome-ignore lint/a11y/noNoninteractiveElementToInteractiveRole: a list of choices to a field
          role="listbox"
          aria-label="Time zones"
          className="absolute top-full left-0 z-30 mt-1 max-h-60 w-72 overflow-y-auto surface-float p-1"
        >
          {listed.map((one, at) => (
            <li
              key={one}
              id={`${id}-${at}`}
              data-at={at}
              // biome-ignore lint/a11y/noNoninteractiveElementToInteractiveRole: one of the choices
              role="option"
              tabIndex={-1}
              aria-selected={one === zone}
              // The field keeps the focus: leaving it closes the list.
              onPointerDown={(event) => event.preventDefault()}
              onClick={() => pick(one)}
              onKeyDown={onKeyDown}
              onPointerMove={() => setMarked(at)}
              className={cx(
                "flex cursor-default items-center gap-2 rounded-md px-2 py-1.5",
                at === marked && "bg-accent",
              )}
            >
              <CheckIcon
                aria-hidden
                className={cx("size-4 shrink-0", one === zone ? "text-primary" : "invisible")}
              />
              <span className="flex min-w-0 flex-1 flex-col">
                <span className="truncate font-semibold">{cityOf(one)}</span>
                <span className="truncate text-note text-muted-foreground">
                  {one === PC_ZONE ? "This PC's · " : ""}
                  {one.split("/").slice(0, -1).join(", ").replaceAll("_", " ") || "Everywhere"}
                </span>
              </span>
              <span className="flex flex-col items-end font-mono text-xs text-muted-foreground">
                <span>{time(one)}</span>
                <span>{aheadWords(moment, one)}</span>
              </span>
            </li>
          ))}
          {listed.length === 0 ? (
            <li className="px-2 py-3 text-muted-foreground">
              No city is called “{wanted}”. Try a large one nearby.
            </li>
          ) : null}
          {all.length > listed.length ? (
            <li className="px-2 py-1.5 text-note text-muted-foreground">
              {all.length - listed.length} more: type to find one
            </li>
          ) : null}
        </ul>
      ) : null}
    </div>
  );
}
