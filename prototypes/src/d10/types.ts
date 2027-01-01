// What an admin makes in the Workshop (D10): a job, or a background task of their own. It declares what the app
// shows of it (D3-4) and holds what it does. Values are as somebody fills them in, and nothing here is the
// server's format.
import type { Control } from "../d3/a/declared";
import type { MadeJobId, MadeTaskId } from "../shared/world/types";

export type Values = Readonly<Record<string, unknown>>;

/** A whole number, a decimal one or one of a few words that the script puts into a message or onto a sign. */
export interface Value {
  name: string;
  /** `setting`: not the script's, but what the bot's person set (`/pay {to}`). */
  is: "whole" | "decimal" | "word" | "setting";
  from: number;
  to: number;
  /** A decimal one's places. */
  places: number;
  words: readonly string[];
  /** Which setting. */
  setting: string;
}

/** A command or a line of chat it may send. */
export interface Message {
  key: string;
  text: string;
  values: readonly Value[];
}

/** What changes in a line it reads. */
export interface Capture {
  name: string;
  is: "whole" | "amount" | "word";
  /** An amount's decimal mark. */
  mark: "." | ",";
  from: number;
  to: number;
  words: readonly string[];
}

/** A line of the server's it reads. */
export interface Reply {
  key: string;
  text: string;
  /** It counts at any time, and not only after the script asked. */
  always: boolean;
  captures: readonly Capture[];
}

export interface Sign {
  key: string;
  lines: readonly [string, string, string, string];
  values: readonly Value[];
}

/** What holds it back, whatever its script says. */
export interface Safety {
  /** How far it may get from where it began, in blocks. */
  leash: number;
  /** How many uses a tool keeps; 0 is off. */
  tool: number;
  /** The blocks it may mine; none of them means it mines nothing. */
  blocks: readonly string[];
}

/** A picture on a quick action's button. */
export type ActionIcon =
  | "play"
  | "coins"
  | "send"
  | "hand"
  | "wallet"
  | "gavel"
  | "box"
  | "trash"
  | "star"
  | "refresh"
  | "home"
  | "door"
  | "message";

/** When a quick action can't be pressed, beside always: while the bot isn't online, or already does it. */
export type Off =
  | { when: "without"; setting: string }
  | { when: "unset"; setting: string }
  | { when: "off-spot" }
  | { when: "soon"; seconds: number };

export interface Action {
  key: string;
  label: string;
  icon: ActionIcon;
  /** `part`: on_press in the script; `message`: one of its messages; `task`: a background task, at once. */
  runs: { do: "part" } | { do: "message"; key: string } | { do: "task"; id: string };
  off: readonly Off[];
  /** It gives something away, so only somebody with Manage may press it (D3-8). */
  gives: boolean;
}

/** What it says of itself while it runs: a sentence with gaps, `Next round in {time}`. */
export interface Says {
  key: string;
  text: string;
  /** What each gap is: a number, money, an item, or a time the app counts down by itself. */
  gaps: Readonly<Record<string, Gap>>;
}
export type Gap = "number" | "money" | "item" | "down";
/** A number of today on the bot's page. */
export interface Counts {
  key: string;
  label: string;
  is: "count" | "money";
}

export type StepKind =
  | "look"
  | "look-around"
  | "jump"
  | "sneak"
  | "swing"
  | "use"
  | "hold"
  | "attack"
  | "slot"
  | "say";
export interface Step {
  id: number;
  does: StepKind;
  yaw: number;
  pitch: number;
  /** `sneak` and `hold`: begin or stop. */
  on: boolean;
  slot: number;
  text: string;
  /** While it's online: how often, in seconds, and up to how much longer by chance. */
  every: number;
  more: number;
  chance: number;
}
export interface Steps {
  join: readonly Step[];
  online: readonly Step[];
  respawn: readonly Step[];
}

/** When a background task wants its turn. Its person sets the rest, as the setting `when`. */
export type Wants = "every" | "time" | "full" | "asked";

export interface Made {
  id: MadeJobId | MadeTaskId;
  name: string;
  line: string;
  /** An item, by its name. */
  picture: string;
  settings: readonly Control[];
  /** What each setting is at first. */
  starts: Values;
  actions: readonly Action[];
  /** The background tasks that may run beside it: ours and made ones. */
  tasks: readonly string[];
  says: readonly Says[];
  counts: readonly Counts[];
  /** A task's. */
  wants: Wants;
  does: "steps" | "script";
  steps: Steps;
  script: string;
  messages: readonly Message[];
  replies: readonly Reply[];
  signs: readonly Sign[];
  safety: Safety;
}

export const isTask = ({ id }: Pick<Made, "id">): boolean => id.startsWith("task:");

/** One on the Workshop's shelf. */
export interface Shelved {
  /** As the bots have it. */
  now: Made;
  /** As it was before it was saved last. */
  before: Made | null;
  /** Changed and not saved yet. */
  draft: Made | null;
  by: string;
  isShared: boolean;
  /** It was never saved: no bot can have it. */
  isNew: boolean;
  /** When it was saved last, in words. */
  saved: string;
  /** The last try, and whether anything went wrong in it. `at` counts the saves and changes it was made with. */
  tried: { bot: string; isGood: boolean; of: string } | null;
  /** Bots of this fleet that did it, by edition (D8-9). */
  ranOn: { java: boolean; bedrock: boolean };
  /** Somebody else saved it meanwhile. */
  clash: { by: string } | null;
}
