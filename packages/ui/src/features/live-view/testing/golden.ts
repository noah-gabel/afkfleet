// fleet-core's golden files, read from where they are: what an agent writes and both readers read.
const FILES = import.meta.glob<string>("../../../../../../crates/fleet-core/src/live_view/golden/*.hex", {
  query: "?raw",
  import: "default",
  eager: true,
});

/** A file's bytes: hex, and what's behind a `#` is a description. */
function bytes(file: string): Uint8Array {
  const digits = file.replace(/#.*$/gm, "").trim().split(/\s+/);
  return Uint8Array.from(digits, (byte) => Number.parseInt(byte, 16));
}

/** Every golden message by its file's name, without the ending. */
export const GOLDEN: ReadonlyMap<string, Uint8Array> = new Map(
  Object.entries(FILES)
    .map(([path, file]): [string, Uint8Array] => [
      path.replace(/^.*\/|\.hex$/g, ""),
      bytes(file),
    ])
    .sort(([one], [next]) => (one < next ? -1 : 1)),
);

/** The numbered files, which tell one picture, in order. */
export const STORY: readonly (readonly [string, Uint8Array])[] = [...GOLDEN].filter(([name]) =>
  /^\d/.test(name),
);

/**
 * How many marks the golden files were written with. **To be taken out, with its uses, once the
 * form's "hidden" is merged:** from then on they have `MARKS` as everything else does.
 */
export const GOLDEN_MARKS = 2;
