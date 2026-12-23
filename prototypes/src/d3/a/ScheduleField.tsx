// On which days and when: the days, the wheels with their zone, and in plain words when that's next. The
// words follow the wheels, so nobody has to work out what "every 2 days" means.
import { CalendarClockIcon } from "lucide-react";
import { useAppWindow } from "../../frame/window";
import { TimePicker } from "../../shared/time/TimePicker";
import { cx, Segmented } from "../../shared/ui";
import { dateOf } from "../../shared/world/events";
import {
  clockAt,
  clockWords,
  comesTwice,
  dayIn,
  isMoved,
  momentAt,
  nextRun,
  type Schedule,
  WEEKDAYS,
  WORLD_START,
} from "../../shared/world/schedule";
import { useWorld } from "../../shared/world/world";
import { NumberField } from "../shared/fields";
import { nextWords } from "../shared/words";

const DAY = 24 * 3_600;

/** What `schedule` comes to: `Friday 25 Dec, 18:00 (Berlin), in 2 days`, and what's odd about it. */
export function NextLine({ what, schedule }: { what: string; schedule: Schedule }) {
  const { world } = useWorld();
  const { at } = schedule;
  const next = nextRun(schedule, momentAt(world.clock));
  const odd = isMoved(next, at)
    ? `The clocks go forward that night and skip ${clockWords(at)}, so it comes right after.`
    : comesTwice(next, at.zone)
      ? `The clocks go back that night and ${clockWords(at)} comes twice: it counts once, the first time.`
      : null;
  return (
    <div data-name="next-line" aria-live="polite" className="flex items-start gap-2">
      <CalendarClockIcon aria-hidden className="mt-0.5 size-4 shrink-0 text-primary" />
      <p className="min-w-0 flex-1">
        <span className="font-semibold">
          {what}: {nextWords(clockAt(next), world.clock, at.zone)}
        </span>
        {odd === null ? null : <span className="block text-note text-muted-foreground">{odd}</span>}
      </p>
    </div>
  );
}

export function ScheduleField({
  label,
  what,
  schedule,
  onChange,
}: {
  label: string;
  /** What comes round, before its next time: "Next payout". */
  what: string;
  schedule: Schedule;
  onChange: (schedule: Schedule) => void;
}) {
  const { world } = useWorld();
  const { note } = useAppWindow();
  const { days, apart, since, chosen, at } = schedule;
  const set = (more: Partial<Schedule>) => onChange({ ...schedule, ...more });
  // "Every 2 days" counts from the day it's set, as the clocks in its zone have it.
  const today = () => dayIn(momentAt(world.clock), at.zone);
  return (
    <div data-name="schedule" className="flex flex-col items-start gap-3">
      <Segmented
        label={label}
        values={[
          { value: "every", label: "Every day" },
          { value: "apart", label: "Every … days" },
          { value: "chosen", label: "On chosen days" },
        ]}
        value={days}
        onChange={(next) =>
          set({ days: next, ...(next === "apart" && days !== "apart" ? { since: today() } : {}) })
        }
      />
      {days === "apart" ? (
        <NumberField
          label="Every"
          unit="days"
          value={apart}
          min={1}
          max={99}
          hint={`Counted from ${dateOf((since - WORLD_START / 1_000 / DAY) * DAY, 0, true)}, the day it was set.`}
          onChange={(next) => set({ apart: next, since: today() })}
        />
      ) : null}
      {days === "chosen" ? (
        <fieldset data-name="weekdays" aria-label="Days" className="flex flex-wrap gap-1">
          {WEEKDAYS.map((name, day) => {
            const isOn = chosen.includes(day);
            return (
              <button
                key={name}
                type="button"
                aria-pressed={isOn}
                onClick={() => {
                  if (isOn && chosen.length === 1) {
                    note("At least one day. Pick another one first.");
                  } else {
                    set({
                      chosen: isOn ? chosen.filter((one) => one !== day) : [...chosen, day].sort(),
                    });
                  }
                }}
                className={cx(
                  "h-8 min-w-11 surface-choice px-2 text-note font-semibold",
                  isOn ? "text-chosen" : "text-muted-foreground",
                )}
              >
                {name}
              </button>
            );
          })}
        </fieldset>
      ) : null}
      <TimePicker label={`${what}: the time`} value={at} onChange={(next) => set({ at: next })} />
      <NextLine what={what} schedule={schedule} />
    </div>
  );
}
