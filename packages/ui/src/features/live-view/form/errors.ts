// Why bytes are no message of the live view, or one that doesn't fit the picture: fleet-core's
// `FormError`. It never holds any of them.

/** A part of a message. */
export type Part =
  | "number"
  | "dimension"
  | "area"
  | "name"
  | "outline_box"
  | "code"
  | "chunk"
  | "section"
  | "cell"
  | "position"
  | "flags"
  | "entity"
  | "block_entity"
  | "text"
  | "details";

/** Why a message was refused. */
export type FormError =
  /** It's longer than `MAX_INFLATED`. */
  | { readonly kind: "too_long"; readonly bytes: number }
  /** It ends before its last part, or claims more of a part than its bytes can hold. */
  | { readonly kind: "cut_short" }
  /** It goes on behind its last part. */
  | { readonly kind: "left_over"; readonly bytes: number }
  /** The picture is of another release's form. */
  | { readonly kind: "other_version"; readonly version: number }
  /** A kind this release doesn't know and may not skip. */
  | { readonly kind: "unknown_kind"; readonly message: number }
  /** There are more of a part than its bound allows. */
  | { readonly kind: "too_many"; readonly part: Part; readonly count: number }
  /** A part has a value its form doesn't allow. */
  | { readonly kind: "not_allowed"; readonly part: Part }
  /** A part names something the picture doesn't have. */
  | { readonly kind: "does_not_fit"; readonly part: Part };

/** What reading gives: a value, or why there's none. */
export type Result<T> =
  | { readonly ok: true; readonly value: T }
  | { readonly ok: false; readonly error: FormError };

/** Carries a refusal out of the reader's depths; `reading` turns it into a `Result`. */
export class Refused extends Error {
  readonly why: FormError;
  constructor(why: FormError) {
    super(why.kind);
    this.why = why;
  }
}

/** A value the form doesn't allow. */
export function notAllowed(part: Part): Refused {
  return new Refused({ kind: "not_allowed", part });
}

/**
 * Runs `read`, and answers its refusal as a value. Nothing else is caught: a reader that throws
 * anything but a refusal has a fault, and the tests with random bytes look for one.
 */
export function reading<T>(read: () => T): Result<T> {
  try {
    return { ok: true, value: read() };
  } catch (thrown) {
    if (thrown instanceof Refused) {
      return { ok: false, error: thrown.why };
    }
    throw thrown;
  }
}
