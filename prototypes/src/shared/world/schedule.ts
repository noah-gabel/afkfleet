// A time of day that comes round: every day, every few days or on chosen weekdays, in a time zone. All of it
// is worked out with the browser's own dates and zones, and none of it knows the fake world but the last
// part, which turns the world's clock into a real moment and back. scripts/check-schedule.mjs proves it.
//
// Two rules for the days the clocks change (D3-3): a time that doesn't exist that day comes at the next
// moment there is, and a time that comes twice counts the first time only.

const SECOND = 1_000;
const MINUTE = 60 * SECOND;
const DAY = 24 * 60 * MINUTE;

/** A time of day in a zone. */
export interface TimeOfDay {
  hour: number;
  minute: number;
  /** The zone's name, as the browser has it: `Europe/Berlin`. */
  zone: string;
}

export interface Schedule {
  /** Every day, every `apart` days, or on the `chosen` weekdays. */
  days: "every" | "apart" | "chosen";
  apart: number;
  /** The day `apart` was set, which it counts from. */
  since: number;
  /** From 0, a Monday, to 6; never none. */
  chosen: readonly number[];
  at: TimeOfDay;
}

export const WEEKDAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"] as const;

const formats = new Map<string, Intl.DateTimeFormat>();

function formatOf(zone: string): Intl.DateTimeFormat {
  const known = formats.get(zone);
  if (known !== undefined) {
    return known;
  }
  const made = new Intl.DateTimeFormat("en-US", {
    timeZone: zone,
    hourCycle: "h23",
    year: "numeric",
    month: "numeric",
    day: "numeric",
    hour: "numeric",
    minute: "numeric",
    second: "numeric",
  });
  formats.set(zone, made);
  return made;
}

/** What the clocks in `zone` show at `moment`, counted as if they stood in UTC. */
export function wallAt(moment: number, zone: string): number {
  const parts: Record<string, number> = {};
  for (const { type, value } of formatOf(zone).formatToParts(moment)) {
    parts[type] = Number(value);
  }
  const { year = 0, month = 1, day = 1, hour = 0, minute = 0, second = 0 } = parts;
  return Date.UTC(year, month - 1, day, hour, minute, second);
}

/** How far the clocks in `zone` are ahead of UTC at `moment`. */
export function aheadAt(moment: number, zone: string): number {
  const whole = Math.floor(moment / SECOND) * SECOND;
  return wallAt(whole, zone) - whole;
}

/** The moment the clocks in `zone` show `wall`: the first of two, or the next there is if there's none. */
export function momentOf(wall: number, zone: string): number {
  const [before, after] = [aheadAt(wall - DAY, zone), aheadAt(wall + DAY, zone)];
  const fits = [wall - before, wall - after].filter((one) => wallAt(one, zone) === wall);
  if (fits.length > 0) {
    return Math.min(...fits);
  }
  // The clocks go forward over it: the moment they do is the next one there is.
  let [low, high] = [wall - Math.max(before, after), wall - Math.min(before, after)];
  const was = aheadAt(low, zone);
  while (high - low > SECOND) {
    const middle = low + Math.floor((high - low) / 2 / SECOND) * SECOND;
    if (aheadAt(middle, zone) === was) {
      low = middle;
    } else {
      high = middle;
    }
  }
  return high;
}

/** The day `moment` lies on in `zone`, counted from the first of January 1970. */
export function dayIn(moment: number, zone: string): number {
  return Math.floor(wallAt(moment, zone) / DAY);
}

/** From 0, a Monday, to 6. */
const weekdayOf = (day: number) => (((day + 3) % 7) + 7) % 7;

function fits({ days, apart, since, chosen }: Schedule, day: number): boolean {
  switch (days) {
    case "every":
      return true;
    case "apart":
      // Not on the day it was set: "every 2 days" begins two days later.
      return day > since && (day - since) % Math.max(1, apart) === 0;
    case "chosen":
      return chosen.includes(weekdayOf(day));
  }
}

const wallOf = (day: number, { hour, minute }: TimeOfDay) =>
  day * DAY + (hour * 60 + minute) * MINUTE;

/** When `schedule` comes the next time after the moment `after`. */
export function nextRun(schedule: Schedule, after: number): number {
  const { at } = schedule;
  const today = dayIn(after, at.zone);
  // Further than any choice reaches: a day it fits on is always among them.
  for (let day = today; day < today + 800; day += 1) {
    if (fits(schedule, day)) {
      const moment = momentOf(wallOf(day, at), at.zone);
      if (moment > after) {
        return moment;
      }
    }
  }
  return Number.POSITIVE_INFINITY;
}

/** Whether `at` doesn't exist on the day of `moment`, where it came as the next moment there was. */
export function isMoved(moment: number, { hour, minute, zone }: TimeOfDay): boolean {
  const wall = new Date(wallAt(moment, zone));
  return wall.getUTCHours() !== hour || wall.getUTCMinutes() !== minute;
}

/** Whether the clocks in `zone` show the time of `moment` a second time soon after. */
export function comesTwice(moment: number, zone: string): boolean {
  const wall = wallAt(moment, zone);
  return [30, 60, 120].some((minutes) => wallAt(moment + minutes * MINUTE, zone) === wall);
}

/** The zone's city: `New York` out of `America/New_York`. */
export function cityOf(zone: string): string {
  return (zone.split("/").at(-1) ?? zone).replaceAll("_", " ");
}

const pad = (part: number) => String(part).padStart(2, "0");

/** `18:00`. */
export const clockWords = ({ hour, minute }: Pick<TimeOfDay, "hour" | "minute">): string =>
  `${pad(hour)}:${pad(minute)}`;

/** `Friday 25 Dec, 18:00`, as the clocks in `zone` show `moment`. */
export function momentWords(moment: number, zone: string): string {
  const wall = new Date(wallAt(moment, zone));
  const part = (options: Intl.DateTimeFormatOptions) =>
    wall.toLocaleDateString("en-GB", { timeZone: "UTC", ...options });
  const day = `${part({ weekday: "long" })} ${wall.getUTCDate()} ${part({ month: "short" })}`;
  return `${day}, ${pad(wall.getUTCHours())}:${pad(wall.getUTCMinutes())}`;
}

/** How far `moment` is from `now`: `in 2 days`, `tomorrow`, `in 3 h 27 min`, `in 40 s`. */
export function awayWords(moment: number, now: number, zone: string): string {
  const seconds = Math.max(0, Math.ceil((moment - now) / SECOND));
  if (seconds < 60) {
    return `in ${seconds} s`;
  }
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) {
    return `in ${minutes} min`;
  }
  if (minutes < 24 * 60) {
    const over = minutes % 60;
    return `in ${Math.floor(minutes / 60)} h${over === 0 ? "" : ` ${over} min`}`;
  }
  const days = dayIn(moment, zone) - dayIn(now, zone);
  return days === 1 ? "tomorrow" : `in ${days} days`;
}

/** Which days, and when: `every 2 days at 18:00`, `every Monday and Friday at 08:30`. */
export function scheduleWords({ days, apart, chosen, at }: Schedule): string {
  const time = `at ${clockWords(at)}`;
  switch (days) {
    case "every":
      return `every day ${time}`;
    case "apart":
      return `every ${apart === 1 ? "day" : `${apart} days`} ${time}`;
    case "chosen": {
      const names = chosen.toSorted((one, other) => one - other).map((day) => WEEKDAYS[day]);
      return names.length === 7 ? `every day ${time}` : `${names.join(", ")} ${time}`;
    }
  }
}

/** The zone somebody's PC may not be able to tell. */
const FALLBACK = "Europe/Berlin";

const isZone = (zone: string | undefined): zone is string => {
  if (zone === undefined || zone === "" || zone === "Etc/Unknown") {
    return false;
  }
  try {
    new Intl.DateTimeFormat("en-US", { timeZone: zone });
    return true;
  } catch {
    return false;
  }
};

/** The PC's own zone, as the browser reports it. Nothing is looked up from where the PC is. */
export const PC_ZONE = ((): string => {
  try {
    const { timeZone } = Intl.DateTimeFormat().resolvedOptions();
    return isZone(timeZone) ? timeZone : FALLBACK;
  } catch {
    return FALLBACK;
  }
})();

/** Every zone the browser knows, and always the PC's own. */
export function allZones(): readonly string[] {
  const known = Intl.supportedValuesOf("timeZone");
  return [...new Set([...known, PC_ZONE, FALLBACK, "UTC"])].toSorted((one, other) =>
    cityOf(one).localeCompare(cityOf(other)),
  );
}

/** `UTC+1`, `UTC+5:30`, `UTC`: how the clocks in `zone` stand at `moment`. */
export function aheadWords(moment: number, zone: string): string {
  const minutes = Math.round(aheadAt(moment, zone) / MINUTE);
  if (minutes === 0) {
    return "UTC";
  }
  const over = Math.abs(minutes) % 60;
  const hours = Math.floor(Math.abs(minutes) / 60);
  return `UTC${minutes < 0 ? "−" : "+"}${hours}${over === 0 ? "" : `:${pad(over)}`}`;
}

/**
 * The midnight the fake world's clock counts from: Wednesday, 23 December 2026. That clock is what the
 * PC's own shows, so a day in it always has 24 hours, also the two in a year that haven't.
 */
export const WORLD_START = Date.UTC(2026, 11, 23);

/** The moment at which the world's clock shows `clock`. */
export function momentAt(clock: number): number {
  return momentOf(WORLD_START + Math.floor(clock) * SECOND, PC_ZONE);
}

/** What the world's clock shows at `moment`. */
export function clockAt(moment: number): number {
  return (wallAt(moment, PC_ZONE) - WORLD_START) / SECOND;
}
