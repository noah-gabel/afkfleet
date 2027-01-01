/** What a test knows to be there; it fails where it isn't. */
export function there<T>(value: T | undefined): T {
  if (value === undefined) {
    throw new Error("what the test needs isn't there");
  }
  return value;
}
