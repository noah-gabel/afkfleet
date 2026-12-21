// What a bot sees, made readable (Plan.md P16.20): the empty slots as ranges of numbers, and
// whether a screen's slots are read at all. Pure.

/** `numbers`, in order, as ranges: `0–3, 5, 7–8`. */
export function ranges(numbers: readonly number[]): string {
  const parts: string[] = [];
  let start: number | undefined;
  let last: number | undefined;
  const close = () => {
    if (start !== undefined && last !== undefined) {
      parts.push(start === last ? `${start}` : `${start}–${last}`);
    }
  };
  for (const number of numbers) {
    if (last !== undefined && number === last + 1) {
      last = number;
      continue;
    }
    close();
    start = number;
    last = number;
  }
  close();
  return parts.join(", ");
}

/**
 * The screens whose slots a script doesn't read: the ones azalea lays out otherwise than the
 * server, a jukebox's and a lectern's, whose lists are empty though their slots may not be
 * (fleet-core's `ScreenKind::shows_slots`; Plan.md P17.16, P17.20). A screen's kind comes as a
 * plain text, so no generated type lists them: fleet-api-types' `tests/sight.rs` reads this one
 * declaration and holds it to `shows_slots` over every kind, by the name the screen's answer
 * carries. Keep its name and type, and each kind as a quoted text.
 */
const UNREAD: ReadonlySet<string> = new Set(["jukebox", "lectern"]);

/** Whether a script reads the slots of a screen of `kind`: not one in {@link UNREAD}. */
export function readsSlots(kind: string): boolean {
  return !UNREAD.has(kind);
}
