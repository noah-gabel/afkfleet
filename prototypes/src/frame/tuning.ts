// How the running app moves and looks, as the tuning panel sets it: a few numbers that become CSS
// variables on the app window (tokens.css says what reads them). Nothing in the app knows a time or a
// curve of its own. What each look starts from is in looks.ts.
import type { CSSProperties } from "react";
import { PULL, settlesAt, springAt } from "../shared/motion/spring";
import { isMoves, type MovesId, STYLES } from "../shared/motion/styles";
import { type AlternativeId, inOrder, isAlternative } from "./alternatives";
import { CHAT_START, type ChatSwitches, formatChat, parseChat, unreadChat } from "./chat";
import { designedOf, type LookId } from "./looks";
import { formatPage, PAGE_START, type PageSwitches, parsePage, unreadPage } from "./page";
import {
  formatView,
  type PlayingWay,
  parseView,
  unreadView,
  VIEW_START,
  type ViewSwitches,
} from "./view";

export type Tint = "cool" | "neutral" | "warm";

/** Everything the panel sets but the look, the motion's style and the theme: the bar's too. */
export interface Tuning {
  /** How long a motion takes, as a factor on its designed time. */
  speed: number;
  /** 0 doesn't swing; above it a spring swings past its end. */
  bounce: number;
  /** How hard the spring pulls: a factor. */
  stiffness: number;
  /** The room around things: a factor on the look's own. */
  spacing: number;
  /** The type's size: a factor on today's app, whose text is 14 px. */
  type: number;
  /** A control's corners, in pixels. Cards and sheets have theirs in the look's proportion to it. */
  radius: number;
  /** The shadows: 0 is none, 1 as the look that has them designs them. */
  shadow: number;
  /** The blur behind a sheet, in pixels. */
  blur: number;
  /** How strong a state's colour is: 1 as designed. */
  state: number;
  /** The accent's hue in degrees (oklch). */
  hue: number;
  tint: Tint;
  reduceMotion: boolean;
}

export type Slider = Exclude<keyof Tuning, "tint" | "reduceMotion">;
export const RANGES: Record<Slider, { min: number; max: number; step: number }> = {
  speed: { min: 0.25, max: 3, step: 0.05 },
  bounce: { min: 0, max: 0.6, step: 0.05 },
  stiffness: { min: 0.5, max: 2, step: 0.05 },
  spacing: { min: 0.75, max: 1.35, step: 0.05 },
  type: { min: 0.85, max: 1.3, step: 0.01 },
  radius: { min: 0, max: 16, step: 1 },
  shadow: { min: 0, max: 2, step: 0.1 },
  blur: { min: 0, max: 20, step: 1 },
  // Above 1.75 look 2's words fall below AA on their own tinted ground.
  state: { min: 0, max: 1.75, step: 0.05 },
  hue: { min: 0, max: 359, step: 1 },
};
export const TINTS: readonly { value: Tint; label: string }[] = [
  { value: "cool", label: "Cool" },
  { value: "neutral", label: "Neutral" },
  { value: "warm", label: "Warm" },
];

const isLook = (value: string): value is LookId => ["1", "2", "3"].includes(value);
export const isSlider = (key: string): key is Slider => Object.hasOwn(RANGES, key);
export const isTint = (value: unknown): value is Tint => TINTS.some((one) => one.value === value);

/** `value` inside its slider's range. */
export function inRange(of: Slider, value: number): number {
  const { min, max } = RANGES[of];
  return Math.min(max, Math.max(min, value));
}

/** The settings of `text` from the hash that aren't understood, or lie outside their slider's range. */
export function unreadTuning(text: string): readonly string[] {
  return text.split(",").filter((part) => {
    const [key = "", raw = ""] = part.split(":");
    return !(
      (key === "tint" && isTint(raw)) ||
      (key === "reduceMotion" && ["true", "false"].includes(raw)) ||
      (isSlider(key) && raw !== "" && inRange(key, Number(raw)) === Number(raw))
    );
  });
}

/** What `text` from the hash sets (`speed:1.5,tint:warm`), over the designed values. */
export function parseTuning(text: string | null, look: LookId): Tuning {
  let tuning = designedOf(look);
  for (const part of (text ?? "").split(",")) {
    const [key = "", raw = ""] = part.split(":");
    if (key === "tint" && isTint(raw)) {
      tuning = { ...tuning, tint: raw };
    } else if (key === "reduceMotion") {
      tuning = { ...tuning, reduceMotion: raw === "true" };
    } else if (isSlider(key) && raw !== "" && Number.isFinite(Number(raw))) {
      tuning = { ...tuning, [key]: inRange(key, Number(raw)) };
    }
  }
  return tuning;
}

/** What the person changed: the values that aren't those of `look`. */
export function changedFrom(look: LookId, tuning: Tuning): Partial<Tuning> {
  const designed = designedOf(look);
  return Object.fromEntries(
    Object.entries(tuning).filter(([key, value]) => value !== designed[key as keyof Tuning]),
  );
}

/** The same, for the hash. */
export function formatTuning(look: LookId, tuning: Tuning): string {
  return Object.entries(changedFrom(look, tuning))
    .map(([key, value]) => `${key}:${value}`)
    .join(",");
}

export interface Easing {
  /** A CSS easing function. */
  css: string;
  /** How long it takes until it stands still, as a factor on a motion's time. */
  stretch: number;
  /** The curve's points, for a drawing. */
  points: readonly number[];
}

const SAMPLES = 40;

/**
 * The spring as a curve, for what the stylesheet moves by itself: a switch's knob, a chevron. The same
 * spring as everything else's (styles.ts), all the way until it stands still.
 */
export function easingOf({ bounce, stiffness }: Pick<Tuning, "bounce" | "stiffness">): Easing {
  const damping = 1 - bounce;
  const end = settlesAt(damping);
  const points = Array.from({ length: SAMPLES + 1 }, (_, at) =>
    at === SAMPLES ? 1 : 1 - springAt((end * at) / SAMPLES, 1, 0, { pull: 1, damping }).value,
  );
  return {
    css: `linear(${points.map((point) => Number(point.toFixed(4))).join(", ")})`,
    stretch: end / (PULL * stiffness),
    points,
  };
}

/** How things move in one scope. `slow`: how many times slower. */
export function moving(
  moves: MovesId,
  tuning: Tuning,
  slow: number,
): { style: CSSProperties; "data-moves": MovesId; "data-motion"?: "reduce" } {
  const { css, stretch } = easingOf(tuning);
  const pace = tuning.speed * slow;
  const { times } = STYLES[moves];
  const variables: Record<string, string> = {
    "--motion-pace": String(pace),
    "--motion-pull": String(tuning.stiffness),
    "--motion-bounce": String(tuning.bounce),
    "--time-knob": `${Math.round(times.room * pace * stretch)}ms`,
    "--time-fade": `${Math.round(140 * pace)}ms`,
    "--ease-move": css,
  };
  return {
    style: variables,
    "data-moves": moves,
    ...(tuning.reduceMotion ? { "data-motion": "reduce" } : {}),
  };
}

/** The attributes that put `tuning` over `look` and the motion's style `moves` on the app window. */
export function tuned(look: LookId, moves: MovesId, tuning: Tuning, slow: number) {
  const designed = designedOf(look);
  const { style, ...motion } = moving(moves, tuning, slow);
  const variables: Record<string, string> = {
    "--room": String(tuning.spacing),
    "--type": String(tuning.type),
    "--corner": `${tuning.radius}px`,
    "--shadow": String(tuning.shadow),
    "--state": String(tuning.state),
    "--behind": tuning.blur === 0 ? "none" : `blur(${tuning.blur}px)`,
    // Without blur the page behind a sheet is darker instead.
    ...(tuning.blur === 0 ? { "--behind-ground": "var(--scrim-plain)" } : {}),
    "--tune-hue": String(tuning.hue),
  };
  return {
    style: { ...style, ...variables } as CSSProperties,
    "data-look": look,
    ...motion,
    ...(tuning.hue === designed.hue ? {} : { "data-hue": "tuned" }),
    ...(tuning.tint === designed.tint ? {} : { "data-tint": tuning.tint }),
    ...(tuning.state < 1 ? { "data-states": "quieter" } : {}),
  };
}

/** The settings as one text to hand on, and everything it can hold. */
export interface Handed {
  look: LookId;
  moves: MovesId;
  theme: string;
  tuning: Tuning;
  alternatives: readonly AlternativeId[];
  /** D4's: the switches of the bot's page. In the text only where one isn't as at the start. */
  page: PageSwitches;
  /** D5's: the switches of the chat, in the text in the same way. */
  chat: ChatSwitches;
  /** D7's: the switches of the live view, in the same way, and where playing is said, where it's not the page. */
  view: ViewSwitches;
  playing: PlayingWay;
}

/** Density goes by the window alone (D2-4); the texts handed around say so. */
const DENSITY = "auto";

/** `handed` as one line of JSON, every value in it. */
export function writeSettings({
  look,
  moves,
  theme,
  tuning,
  alternatives,
  page,
  chat,
  view,
  playing,
}: Handed): string {
  const switched = formatPage(page);
  const inChat = formatChat(chat);
  const inView = formatView(view);
  return JSON.stringify({
    look: Number(look),
    motion: Number(moves),
    density: DENSITY,
    theme,
    ...tuning,
    alternatives,
    ...(switched === "" ? {} : { page: switched }),
    ...(inChat === "" ? {} : { chat: inChat }),
    ...(inView === "" ? {} : { view: inView }),
    ...(playing === "page" ? {} : { playing }),
  });
}

/**
 * What a settings text says, or null if it's none. What it leaves out stays as in `now`: its look, its
 * motion. A number it leaves out or that makes no sense is the look's own, and an alternative it doesn't
 * name is off; `skipped` names the ones that weren't understood.
 */
export function readSettings(
  text: string,
  now: { look: LookId; moves: MovesId },
): {
  look: LookId;
  moves: MovesId;
  theme: unknown;
  tuning: Tuning;
  alternatives: readonly AlternativeId[];
  page: PageSwitches;
  chat: ChatSwitches;
  view: ViewSwitches;
  playing: PlayingWay;
  skipped: string[];
} | null {
  // A chat may have put quotes or a sentence around it.
  const found = /\{[^{}]*\}/.exec(text)?.[0];
  if (found === undefined) {
    return null;
  }
  let given: unknown;
  try {
    given = JSON.parse(found);
  } catch {
    return null;
  }
  if (typeof given !== "object" || given === null) {
    return null;
  }
  const {
    look: number,
    motion,
    density,
    theme,
    alternatives = [],
    page: switched = "",
    chat: inChat = "",
    view: inView = "",
    playing = "page",
    ...rest
  } = given as Record<string, unknown>;
  // The first tuning panel's texts had no look and no motion yet.
  const look = isLook(String(number)) ? (String(number) as LookId) : now.look;
  const moves = isMoves(String(motion)) ? (String(motion) as MovesId) : now.moves;
  let tuning = designedOf(look);
  const skipped: string[] = density === undefined || density === DENSITY ? [] : ["density"];
  const on: readonly unknown[] = Array.isArray(alternatives) ? alternatives : [alternatives];
  skipped.push(...on.filter((one) => !isAlternative(one)).map(String));
  const page = typeof switched === "string" ? switched : "";
  skipped.push(...unreadPage(page));
  const chat = typeof inChat === "string" ? inChat : "";
  skipped.push(...unreadChat(chat));
  const view = typeof inView === "string" ? inView : "";
  skipped.push(...unreadView(view));
  for (const [key, value] of Object.entries(rest)) {
    if (key === "tint" && isTint(value)) {
      tuning = { ...tuning, tint: value };
    } else if (key === "reduceMotion" && typeof value === "boolean") {
      tuning = { ...tuning, reduceMotion: value };
    } else if (isSlider(key) && typeof value === "number" && Number.isFinite(value)) {
      tuning = { ...tuning, [key]: inRange(key, value) };
    } else {
      skipped.push(key);
    }
  }
  return {
    look,
    moves,
    theme,
    tuning,
    alternatives: inOrder(on.filter(isAlternative)),
    page: page === "" ? PAGE_START : parsePage(page),
    chat: chat === "" ? CHAT_START : parseChat(chat),
    view: view === "" ? VIEW_START : parseView(view),
    playing: playing === "screen" ? "screen" : "page",
    skipped,
  };
}
