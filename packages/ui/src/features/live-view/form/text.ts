// A server's text made fit to show: fleet-core's `text.rs`, rule for rule, since whoever wrote a
// message cleaned its texts by its own release's rules or by none (ADR-0076, F9). What's left is
// plain text, and it's drawn as text, never as HTML. `text.test.ts` reads the Rust file's tables
// and holds these equal to them.

/** Unicode's bidirectional controls, which can reorder what a reader sees. */
export const BIDI_CONTROLS: readonly number[] = [
  0x061c, 0x200e, 0x200f, 0x202a, 0x202b, 0x202c, 0x202d, 0x202e, 0x2066, 0x2067, 0x2068, 0x2069,
];

/** Characters without a glyph, first and last of each range. U+FE0F stays: it picks an emoji. */
export const INVISIBLE: readonly (readonly [number, number])[] = [
  [0x00ad, 0x00ad],
  [0x034f, 0x034f],
  [0x115f, 0x1160],
  [0x17b4, 0x17b5],
  [0x180b, 0x180f],
  [0x200b, 0x200d],
  [0x2028, 0x2029],
  [0x2060, 0x2064],
  [0x206a, 0x206f],
  [0x3164, 0x3164],
  [0xfe00, 0xfe0e],
  [0xfeff, 0xfeff],
  [0xffa0, 0xffa0],
  [0xfff9, 0xfffb],
  [0x13430, 0x1343f],
  [0x1bca0, 0x1bca3],
  [0x1d173, 0x1d17a],
  [0xe0000, 0xe007f],
  [0xe0100, 0xe01ef],
];

/** The sign that starts one of Minecraft's old formatting codes. */
const SECTION_SIGN = 0xa7;

function isStripped(code: number): boolean {
  const control = code < 0x20 || (code >= 0x7f && code < 0xa0);
  return (
    control ||
    BIDI_CONTROLS.includes(code) ||
    INVISIBLE.some(([first, last]) => first <= code && code <= last)
  );
}

/**
 * `raw` without formatting codes, control characters, bidirectional controls and invisible
 * characters, cut at `most` characters.
 */
export function cleaned(raw: string, most: number): string {
  let text = "";
  let kept = 0;
  let skips = false;
  for (const character of raw) {
    const code = character.codePointAt(0) ?? 0;
    if (skips) {
      skips = false;
    } else if (code === SECTION_SIGN) {
      // The sign and the one character after it.
      skips = true;
    } else if (!isStripped(code)) {
      if (kept === most) {
        break;
      }
      text += character;
      kept += 1;
    }
  }
  return text;
}
