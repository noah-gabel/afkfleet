// The form's numbers (ADR-0076): the same as `crates/fleet-core/src/live_view/caps.rs`, which says
// why each is what it is. `caps.test.ts` reads that file and holds the two equal.

/** The version of the form, at the start of every picture. */
export const VERSION = 1;
/** The first kind of message a reader may skip when it doesn't know it. */
export const FIRST_SKIPPABLE = 0x80;
/** The most chunks in a picture, 5×5. */
export const MAX_CHUNKS = 25;
/** The most sections of a chunk in a picture. */
export const MAX_SECTIONS = 24;
/** The largest message on its way to the app, deflated. */
export const MAX_MESSAGE = 256 * 1024;
/** The largest message after it's inflated. */
export const MAX_INFLATED = MAX_MESSAGE - 1024;
/** The most names in a picture. */
export const MAX_NAMES = 48 * 1024;
/** The most names in one message. */
export const MAX_NAMES_A_MESSAGE = 512;
/** The longest name, in characters, all of them ASCII. */
export const MAX_NAME = 256;
/** The most boxes of a block's outline. */
export const MAX_BOXES = 16;
/** The most entities in a picture. */
export const MAX_ENTITIES = 512;
/** The most block entities in a picture. */
export const MAX_BLOCK_ENTITIES = 2048;
/** The longest name of an entity, in characters. */
export const MAX_ENTITY_NAME = 64;
/** The most bytes in one open place. */
export const MAX_DETAIL_BYTES = 1024;
/** The most entries in one open place. */
export const MAX_DETAILS = 16;
/** The shortest time between two messages of positions, in ms: the app glides between them. */
export const MOVES_EVERY = 200;
/** After this long without a message of positions the bot's is told again, in ms. */
export const HEARTBEAT = 5_000;
/** How long a picture may take until it's whole, in ms. */
export const WHOLE_WITHIN = 30_000;

/** What's here isn't known: never the same as air. */
export const MISSING = 0;
/** Air of any kind: nothing to draw. */
export const AIR = 1;
/** A block that no open side shows: there is one, and its name never travels. */
export const HIDDEN = 2;
/**
 * How many codes are marks; the picture's names start behind them. **The one place that says so:**
 * everything else takes it from here, or is handed it by the golden test.
 */
export const MARKS = 3;
