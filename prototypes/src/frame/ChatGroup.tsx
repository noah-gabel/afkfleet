// The tuning panel's part "Chat", in D5 alone: what the user has to say about the chat, each as a switch in
// the running app. One that's about another option says so, and is still there: the panel doesn't jump.
import { CHAT_SWITCHES, type ChatSwitches, type ChatSwitchId, ONLY_IN } from "./chat";
import type { ChatOption } from "./choices";
import { Switch } from "./PageGroup";

/** Each switch with its question, and what each of its values is called. */
const QUESTIONS: {
  readonly [K in ChatSwitchId]: { title: string; names: Record<string, string> };
} = {
  busy: {
    title: "How busy the server is",
    names: { calm: "Calm", busy: "Busy", very: "Very busy" },
  },
  edition: { title: "BerryBot's edition", names: { java: "Java", bedrock: "Bedrock" } },
  palette: {
    title: "Colours a class can have",
    names: { "4": "4", "6": "6", "8": "8" },
  },
  highlight: {
    title: "A class may colour its whole line",
    names: { on: "Yes", off: "No" },
  },
  announcements: { title: "Announcements", names: { fold: "Fold", open: "Don't fold" } },
  noise: { title: "Noise", names: { fold: "Folds", open: "Doesn't fold" } },
  sales: { title: "The bot's sales", names: { fold: "Fold", open: "Don't fold" } },
  keep: {
    title: "A person's own choice: the chip, an opened fold",
    names: { on: "Kept on this PC", off: "Fresh at every start" },
  },
  who: {
    title: "Who can say what a line is",
    names: {
      admins: "Admins and the preset's maker",
      everyone: "Everyone, as a suggestion to the admins",
    },
  },
};

/** The order they stand in, and the order of their values. */
const ORDER: readonly ChatSwitchId[] = [
  "busy",
  "edition",
  "palette",
  "highlight",
  "announcements",
  "noise",
  "sales",
  "keep",
  "who",
];
const sorted = (id: ChatSwitchId): readonly string[] =>
  id === "busy" || id === "palette" ? Object.keys(QUESTIONS[id].names) : CHAT_SWITCHES[id];

export function ChatGroup({
  chat,
  option,
  onChange,
}: {
  chat: ChatSwitches;
  option: ChatOption;
  onChange: (chat: ChatSwitches) => void;
}) {
  return (
    <>
      {ORDER.map((id) => {
        const only = ONLY_IN[id];
        const isHere = only === undefined || only.includes(option);
        return (
          <Switch
            key={id}
            title={
              only === undefined
                ? QUESTIONS[id].title
                : `${QUESTIONS[id].title} (${only.map((one) => one.toUpperCase()).join(" and ")})`
            }
            names={QUESTIONS[id].names}
            values={sorted(id)}
            value={chat[id]}
            disabled={!isHere}
            onChange={(value) => onChange({ ...chat, [id]: value })}
          />
        );
      })}
    </>
  );
}
