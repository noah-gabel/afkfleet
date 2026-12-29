// The tuning panel's part "View", in D7 alone: what the user has to say about the live view and about giving
// a bot back, each as a switch in the running app. One that can't do anything here says so and stays.
import { HAS_TEXTURES } from "../shared/pictures/Pixels";
import type { ViewOption } from "./choices";
import { Switch } from "./PageGroup";
import { ONLY_IN, VIEW_SWITCHES, type ViewSwitches, type ViewSwitchId } from "./view";

/** Each switch with its question, and what each of its values is called. */
const QUESTIONS: {
  readonly [K in ViewSwitchId]: { title: string; names: Record<string, string> };
} = {
  edition: { title: "BerryBot's edition", names: { java: "Java", bedrock: "Bedrock" } },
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
  watch: {
    title: "Others with Manage can watch while somebody plays",
    names: { no: "No", yes: "Yes" },
  },
};

const ORDER = Object.keys(QUESTIONS) as ViewSwitchId[];
const sorted = (id: ViewSwitchId): readonly string[] =>
  id === "reach" ? Object.keys(QUESTIONS.reach.names) : VIEW_SWITCHES[id];

export function ViewGroup({
  view,
  option,
  onChange,
}: {
  view: ViewSwitches;
  option: ViewOption;
  onChange: (view: ViewSwitches) => void;
}) {
  return (
    <>
      {ORDER.map((id) => {
        const only = ONLY_IN[id];
        const isMissing = id === "pictures" && !HAS_TEXTURES;
        return (
          <Switch
            key={id}
            title={
              isMissing
                ? `${QUESTIONS[id].title} (textures only in the user's own file)`
                : only === undefined
                  ? QUESTIONS[id].title
                  : `${QUESTIONS[id].title} (${only.map((one) => one.toUpperCase()).join(" and ")})`
            }
            names={QUESTIONS[id].names}
            values={sorted(id)}
            // Without textures it's drawn flat, whatever the switch says.
            value={isMissing ? "flat" : view[id]}
            disabled={isMissing || only?.includes(option) === false}
            onChange={(value) => onChange({ ...view, [id]: value })}
          />
        );
      })}
    </>
  );
}
