// The tuning panel's parts "View" and "Playing", in D7 alone: what the user has to say about the live view and
// about playing as a bot, each as a switch in the running app, with what's proposed as its start. One that can't
// do anything here says so and stays.
import { HAS_TEXTURES } from "../shared/pictures/Pixels";
import type { ViewOption } from "./choices";
import { Switch } from "./PageGroup";
import { ONLY_IN, VIEW_PARTS, VIEW_SWITCHES, type ViewSwitches, type ViewSwitchId } from "./view";

/** Each switch with its question, and what each of its values is called. */
const QUESTIONS: {
  readonly [K in Exclude<ViewSwitchId, "whose">]: { title: string; names: Record<string, string> };
} = {
  edition: { title: "BerryBot's edition", names: { java: "Java", bedrock: "Bedrock" } },
  offers: {
    title: "A Bedrock bot's view and playing",
    names: { not: "Not in this version", built: "As built" },
  },
  pc: {
    title: "This PC",
    names: { well: "Draws well", slowly: "Draws slowly", not: "Can't draw it" },
  },
  pictures: {
    title: "The world is drawn in",
    names: { textures: "Your Minecraft's textures", flat: "Flat colours" },
  },
  over: {
    title: "Over the picture",
    names: { nothing: "Nothing", hud: "Hearts, hotbar and chat" },
  },
  reach: {
    title: "How far the view reaches, in chunks each way",
    names: { "1": "1", "2": "2", "3": "3" },
  },
  after: {
    title: "Given back away from its spot",
    names: { waits: "The job waits", walks: "The bot walks back by itself" },
  },
  full: {
    title: "All of the machine's views are in use",
    names: { again: "“Try again in a moment”", line: "A place in a line" },
  },
  asks: {
    title: "“Are you still watching?” is asked after, in minutes",
    names: { "1": "1", "5": "5", "10": "10", "30": "30", "60": "60" },
  },
  hidden: {
    title: "Hidden players",
    names: { out: "Left out", shown: "Shown" },
  },
  background: {
    title: "The view of a window that can't be seen",
    names: { pauses: "Pauses after a minute", "goes-on": "Goes on" },
  },
  cannot: {
    title: "On a PC that can't draw the view",
    names: { says: "A sentence says so", map: "The map is there instead" },
  },
  opens: {
    title: "At 800 × 600 the live view opens",
    names: { room: "In its room", filled: "Filling the window" },
  },
  spot: {
    title: "BerryBot's job",
    names: { has: "Has a spot", none: "Has none" },
  },
  worlds: {
    title: "The preset names its worlds",
    names: { named: "Yes", plain: "No" },
  },
  here: {
    title: "“Use where it stands now”",
    names: { undo: "Can be undone", asks: "Asks first" },
  },
  payout: {
    title: "A payout that fell due during a game",
    names: {
      waits: "Waits until the bot is back in its world",
      "at-once": "Is made once the game ends",
    },
  },
  reminder: {
    title: "Away from its spot for an hour",
    names: { no: "Nobody is told again", hour: "Its owner is told once more" },
  },
  own: {
    title: "A game that ended without you is told",
    names: { "as-set": "Where you played", page: "On the bot's page" },
  },
  notice: {
    title: "The sentence about unverified chat messages",
    names: { always: "Always", first: "Only for the first three games" },
  },
  java: {
    title: "Without Minecraft: Java Edition on this PC",
    names: { says: "The button says what's missing", hides: "There's no button" },
  },
  free: {
    title: "“Play as this bot” while the bot waits for a free place",
    names: { says: "A press says why not", hides: "There's no button" },
  },
  bedrock: {
    title: "On a Bedrock bot, that it takes Java Edition",
    names: { small: "In small letters", asks: "Asked at the first press" },
  },
  stop: {
    title: "Stop while somebody else plays",
    names: { control: "Control may", manage: "Needs Manage" },
  },
  restart: {
    title: "Restart while somebody plays",
    names: { manage: "Needs Manage", control: "Control may" },
  },
  watch: {
    title: "Others with Manage can watch while somebody plays",
    names: { no: "No", yes: "Yes" },
  },
  place: {
    title: "Others with Manage while somebody plays",
    names: { stays: "Keep “Show where it stands”", goes: "Don't have it" },
  },
  chat: {
    title: "Chat of a played time, below Manage",
    names: { played: "Only that somebody played", all: "Everything" },
  },
  changes: {
    title: "After somebody else played as your bot",
    names: { untold: "Nothing more", told: "You read what it has less" },
  },
};

const IN_ORDER: readonly ViewSwitchId[] = ["reach", "asks"];
const sorted = (id: Exclude<ViewSwitchId, "whose">): readonly string[] =>
  IN_ORDER.includes(id) ? Object.keys(QUESTIONS[id].names) : VIEW_SWITCHES[id];

export function ViewGroup({
  part,
  view,
  option,
  onChange,
}: {
  part: keyof typeof VIEW_PARTS;
  view: ViewSwitches;
  option: ViewOption;
  onChange: (view: ViewSwitches) => void;
}) {
  return (
    <>
      {VIEW_PARTS[part].map((id) => {
        if (id === "whose") {
          return null;
        }
        const only = ONLY_IN[id];
        const isMissing = id === "pictures" && !HAS_TEXTURES;
        // There's no first press on a Bedrock bot that can't be played as.
        const isPointless = id === "bedrock" && view.offers === "not";
        return (
          <Switch
            key={id}
            title={
              isMissing
                ? `${QUESTIONS[id].title} (textures only in the user's own file)`
                : isPointless
                  ? `${QUESTIONS[id].title} (as built)`
                  : only === undefined
                    ? QUESTIONS[id].title
                    : `${QUESTIONS[id].title} (${only.map((one) => one.toUpperCase()).join(" and ")})`
            }
            names={QUESTIONS[id].names}
            values={sorted(id)}
            // Without textures it's drawn flat, whatever the switch says.
            value={isMissing ? "flat" : view[id]}
            disabled={isMissing || isPointless || only?.includes(option) === false}
            onChange={(value) => onChange({ ...view, [id]: value })}
          />
        );
      })}
    </>
  );
}
