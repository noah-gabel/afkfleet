// Numbers and times as the prototype writes them. Money and stars follow the server's own way
// ("120,50M", "1.284"), so a value reads the same here and in the game.

/** `value` as the server writes money: `1,28B`, `120,50M`, `41,6K`, `900`. */
export function money(value: number, digits = 2): string {
  if (value >= 1_000_000_000) {
    return `${(value / 1_000_000_000).toFixed(2).replace(".", ",")}B`;
  }
  if (value >= 1_000_000) {
    return `${(value / 1_000_000).toFixed(digits).replace(".", ",")}M`;
  }
  if (value >= 1_000) {
    return `${(value / 1_000).toFixed(1).replace(".", ",")}K`;
  }
  return String(Math.round(value));
}

/** `value` with the server's thousands: `1.284`. */
export function count(value: number): string {
  return String(Math.round(value)).replace(/\B(?=(\d{3})+(?!\d))/g, ".");
}

/** A span of `seconds`: `3 h 12 min`, `12 min`, `40 s`. */
export function span(seconds: number): string {
  const whole = Math.max(0, Math.floor(seconds));
  if (whole < 60) {
    return `${whole} s`;
  }
  const minutes = Math.floor(whole / 60);
  if (minutes < 60) {
    return `${minutes} min`;
  }
  const hours = Math.floor(minutes / 60);
  return hours < 24
    ? `${hours} h ${minutes % 60} min`
    : `${Math.floor(hours / 24)} d ${hours % 24} h`;
}

/** The world's `clock` as a time of day: `14:32`. Before today it's negative. */
export function timeOfDay(clock: number): string {
  const day = 24 * 60;
  const minutes = ((Math.floor(clock / 60) % day) + day) % day;
  const pad = (part: number) => String(part).padStart(2, "0");
  return `${pad(Math.floor(minutes / 60))}:${pad(minutes % 60)}`;
}

/** The first letter as a capital, for a phrase that stands alone. */
export function capital(text: string): string {
  return text.charAt(0).toUpperCase() + text.slice(1);
}

/** `many` things: `1 bot`, `3 bots`. */
export function plural(many: number, one: string, more = `${one}s`): string {
  return `${many} ${many === 1 ? one : more}`;
}

/** What's left until something, as a countdown: `4:12`, `1:02:30`, `1 d 5 h`, `2 days`. */
export function countdown(seconds: number): string {
  const whole = Math.max(0, Math.ceil(seconds));
  const hoursLeft = Math.ceil(whole / 3_600);
  if (hoursLeft >= 24) {
    const days = Math.floor(hoursLeft / 24);
    return hoursLeft % 24 === 0 ? plural(days, "day") : `${days} d ${hoursLeft % 24} h`;
  }
  const pad = (part: number) => String(part).padStart(2, "0");
  const minutes = Math.floor(whole / 60);
  return minutes < 60
    ? `${minutes}:${pad(whole % 60)}`
    : `${Math.floor(minutes / 60)}:${pad(minutes % 60)}:${pad(whole % 60)}`;
}

/** An amount as a person sets it: `10M`, `2,5M`, `500K`, `900`. */
export function amount(value: number): string {
  const short = (part: number, unit: string) =>
    `${String(Math.round(part * 100) / 100).replace(".", ",")}${unit}`;
  if (value >= 1_000_000_000) {
    return short(value / 1_000_000_000, "B");
  }
  if (value >= 1_000_000) {
    return short(value / 1_000_000, "M");
  }
  return value >= 1_000 ? short(value / 1_000, "K") : String(value);
}

/** The amount `text` names, `10M` and `2,5m` and `10.000` alike; null if it names none. */
export function parseAmount(text: string): number | null {
  const found = /^\s*(\d[\d.,]*)\s*([kmb]?)\s*$/i.exec(text);
  if (found === null) {
    return null;
  }
  const [, digits = "", unit = ""] = found;
  const times = { "": 1, k: 1_000, m: 1_000_000, b: 1_000_000_000 }[unit.toLowerCase()] ?? 1;
  const value = unit === "" ? digits.replace(/[.,]/g, "") : digits.replace(",", ".");
  const parsed = Math.round(Number(value) * times);
  return Number.isFinite(parsed) ? parsed : null;
}

/** `names` as one phrase: `sweet berries`, `stone and coal`, `3 items`. */
export const listed = (names: readonly string[], what = "items"): string =>
  names.length <= 2 ? together(names, what).toLowerCase() : together(names, what);

/** The same for what has a name of its own: `AfkBot1 and BerryBot`, `3 bots`. */
export const together = (names: readonly string[], what = "bots"): string =>
  names.length <= 2 ? names.filter((name) => name !== "").join(" and ") : `${names.length} ${what}`;

/** The units an interval is set in, each in minutes. */
export const UNITS = { minutes: 1, hours: 60, days: 24 * 60 } as const;
export type Unit = keyof typeof UNITS;

/** The largest unit `minutes` are whole ones of. */
export function unitOf(minutes: number): Unit {
  return minutes % UNITS.days === 0 ? "days" : minutes % UNITS.hours === 0 ? "hours" : "minutes";
}

/** An interval as it stands after "every": `5 minutes`, `hour`, `2 days`. */
export function interval(minutes: number): string {
  const unit = unitOf(minutes);
  const many = minutes / UNITS[unit];
  return many === 1 ? unit.slice(0, -1) : `${many} ${unit}`;
}
