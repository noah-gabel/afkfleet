// "Try a line", wherever rules are made: a line that's pasted, or picked from the chat, as the chat would
// show it, which rule caught it, and what the app knows of who wrote it.
import { CircleCheckIcon } from "lucide-react";
import { useId, useMemo, useState } from "react";
import { INPUT } from "../d3/shared/fields";
import { useChatSwitches } from "../frame/chat";
import { Button, cx, Panel } from "../shared/ui";
import {
  arrived,
  inWords,
  type Read,
  type RoomLine,
  type RuleSet,
  shownText,
  told,
} from "../shared/world/chatRules";
import type { Bot } from "../shared/world/types";
import { whoWrote } from "./draft";
import { OneLine } from "./Line";
import { lookOf } from "./looks";
import { useRawLines } from "./reads";

/** How many of the chat's last lines, each once, can be picked. */
const TO_PICK = 40;

/** Why a line looks as it does, in a sentence or two. */
function because(read: Read): string {
  const { rule, gives, toBot } = read;
  const who = whoWrote(read);
  if (who !== null) {
    return gives === null || toBot === "whisper" ? who : `${who} That's “${gives.name}”.`;
  }
  const nobody = "The server didn't say who wrote it.";
  return rule === null || gives === null
    ? `No rule fits, so it has no mark. ${nobody}`
    : rule.how === "whole"
      ? `The whole line fits “${inWords(rule.pattern)}”, so it's “${gives.name}”. ${nobody}`
      : `It begins with “${inWords(rule.pattern)}”, so it's “${gives.name}”.`;
}

export function TryLine({
  set,
  bot,
  headline = true,
}: {
  /** What's known of the server's lines, with what's being made as well. */
  set: RuleSet;
  bot: Bot;
  /** Whether it's a part of a screen with a heading of its own; inside a sheet it has none. */
  headline?: boolean;
}) {
  const id = useId();
  const [text, setText] = useState("");
  /** The line that was picked, by its ID: it's known whom the server named for it. */
  const [picked, setPicked] = useState<number | null>(null);
  const lines = useRawLines(bot);
  const toPick = useMemo(() => {
    const each = new Map<string, RoomLine>();
    for (const line of lines.toReversed()) {
      const key = `${line.from ?? ""} ${line.text}`;
      if (line.kind !== "own" && !each.has(key) && each.size < TO_PICK) {
        each.set(key, line);
      }
    }
    return [...each.values()];
  }, [lines]);
  const chosen = picked === null ? undefined : lines.find((one) => one.id === picked);
  const tried: Pick<RoomLine, "kind" | "from" | "text"> | null =
    chosen ??
    (text.trim() === ""
      ? null
      : // What the chat shows as " | " was a break in the line.
        { kind: "system", from: null, text: text.replaceAll(" | ", "\\n") });
  const body = (
    <div data-name="try-a-line" className="flex flex-col gap-2">
      <div className="flex flex-wrap items-end gap-2">
        <span className="flex min-w-0 flex-1 basis-64 flex-col gap-1">
          <label htmlFor={`${id}-text`} className="text-note font-semibold">
            Paste a line
          </label>
          <input
            id={`${id}-text`}
            data-name="try-text"
            type="text"
            spellCheck={false}
            autoComplete="off"
            placeholder="Paste a line from the server's chat"
            value={chosen === undefined ? text : shownText(arrived(chosen, bot.edition).text)}
            onChange={(event) => {
              setPicked(null);
              setText(event.target.value);
            }}
            className={cx(INPUT, "w-full font-mono")}
          />
        </span>
        <span className="flex min-w-0 flex-1 basis-56 flex-col gap-1">
          <label htmlFor={`${id}-pick`} className="text-note font-semibold">
            Or pick one from the chat
          </label>
          <select
            id={`${id}-pick`}
            data-name="try-pick"
            value={chosen?.id ?? ""}
            onChange={(event) =>
              setPicked(event.target.value === "" ? null : Number(event.target.value))
            }
            className={cx(
              INPUT,
              "w-full px-2 [&_option]:bg-popover [&_option]:text-popover-foreground",
            )}
          >
            <option value="">The last different lines</option>
            {chosen === undefined || toPick.includes(chosen) ? null : (
              <option value={chosen.id}>{inList(chosen, bot)}</option>
            )}
            {toPick.map((line) => (
              <option key={line.id} value={line.id}>
                {inList(line, bot)}
              </option>
            ))}
          </select>
        </span>
        {tried === null ? null : (
          <Button
            data-name="try-clear"
            variant="outline"
            onClick={() => {
              setPicked(null);
              setText("");
            }}
          >
            Clear
          </Button>
        )}
      </div>
      {tried === null ? null : (
        <Tried tried={tried} isPasted={chosen === undefined} set={set} bot={bot} />
      )}
    </div>
  );
  return headline ? (
    <Panel name="try-panel" title="Try a line">
      {body}
    </Panel>
  ) : (
    body
  );
}

const inList = (line: RoomLine, bot: Bot): string => {
  const { from, text } = arrived(line, bot.edition);
  return `${line.time} ${from === null ? "" : `${from}: `}${shownText(text).trim()}`;
};

function Tried({
  tried,
  isPasted,
  set,
  bot,
}: {
  tried: Pick<RoomLine, "kind" | "from" | "text">;
  isPasted: boolean;
  set: RuleSet;
  bot: Bot;
}) {
  const allowed = useChatSwitches();
  const read: Read = {
    ...told(tried, { set, edition: bot.edition, bot: bot.name }),
    id: 0,
    at: 0,
    real: 0,
    time: "",
    by: null,
  };
  return (
    <div data-name="tried" aria-live="polite" className="flex flex-col gap-1.5">
      <OneLine read={read} look={lookOf(read, allowed)} bot={bot.name} />
      <p data-name="tried-because" className="flex items-start gap-1.5">
        <CircleCheckIcon aria-hidden className="mt-0.5 size-4 shrink-0 text-muted-foreground" />
        <span>
          {because(read)}
          {isPasted ? (
            <span className="text-muted-foreground">
              {" "}
              A pasted line can't tell whether the server names a player for it.
            </span>
          ) : null}
        </span>
      </p>
    </div>
  );
}
