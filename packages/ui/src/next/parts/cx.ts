/**
 * `parts` that are set, as one class list. Not today's `cn`, which drops a class that it takes for a
 * second one of the same kind: it would read `text-note` beside `text-muted-foreground` as two colours.
 */
export function cx(...parts: readonly (string | false | null | undefined)[]): string {
  return parts.filter(Boolean).join(" ");
}
