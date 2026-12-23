// Numbers and times as the prototype writes them. Money and stars follow the server's own way
// ("270,30M", "1.284"), so a value reads the same here and in the game.

/** `value` as the server writes money: `270,30M`, `41,6K`, `900`. */
export function money(value: number, digits = 2): string {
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

/** The world's `clock` as a time of day: `14:32`. */
export function timeOfDay(clock: number): string {
  const minutes = Math.floor(clock / 60) % (24 * 60);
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
