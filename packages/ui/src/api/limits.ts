// The server's limits on the app's inputs, which the zod schemas mirror (schemas.ts), and
// how long a step-up holds (lib/stepUp.ts).
// Each name is the Rust constant's; fleet-api-types' `tests/limits.rs` checks every value
// against it, so they can't drift. The server stays authoritative. Only `export const
// NAME = <number>;` lines belong here.
export const USERNAME_MIN_CHARS = 3;
export const USERNAME_MAX_CHARS = 32;
export const PASSWORD_MAX_CHARS = 1024;
export const NEW_PASSWORD_MIN_CHARS = 12;
export const NEW_PASSWORD_MAX_CHARS = 128;
export const CODE_MAX_CHARS = 64;
export const TOKEN_MAX_CHARS = 64;
export const ID_CHARS = 36;
export const PAGE_MAX = 100;
export const SERVER_URL_MAX_BYTES = 2048;
export const CA_PEM_MAX_BYTES = 65536;
export const STEP_UP_WINDOW_SECS = 300;
export const MC_NAME_MIN_CHARS = 3;
export const MC_NAME_MAX_CHARS = 16;
export const MODE_NAME_MAX_CHARS = 32;
export const MODE_MAX_STEPS = 32;
export const MAX_MODES_PER_OWNER = 50;
export const SERVER_ADDRESS_MAX_CHARS = 259;
export const CHAT_MESSAGE_MAX_UNITS = 256;
export const CONFLICT_TEXTS_MAX = 16;
export const CONFLICT_TEXT_MAX_CHARS = 1024;
export const SERVER_SETTINGS_MAX = 100;
export const CHAT_FORMATS_MAX = 8;
export const CHAT_FORMAT_MAX_CHARS = 64;
export const CHAT_PREVIEW_LINE_MAX_CHARS = 1024;
export const SERVER_SETTINGS_PAGE_MAX = 10;
export const SCRIPT_CHECK_MAX_BYTES = 65536;
export const TEXTURE_STATES_MAX = 49152;
export const TEXTURE_STATE_MAX_BYTES = 256;
export const SCRIPT_MAX_BLOCKS = 16;
export const SCRIPT_MAX_MESSAGES = 16;
export const SCRIPT_MAX_VALUES = 8;
export const SCRIPT_MAX_PATTERNS = 8;
export const SCRIPT_MAX_SIGNS = 16;
export const SCRIPT_MAX_CAPTURES = 4;
export const WATCH_MAX_BOTS = 256;
export const WATCH_MAX_CLOSE = 1;
