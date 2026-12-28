// "Try a line", wherever rules are made: a line that's pasted, or picked from the chat, as the chat would
// show it, and which rule caught it. It also says what a rule can't see: that a player could write the same.
import { CircleCheckIcon, TriangleAlertIcon } from "lucide-react";
import { useId, useMemo, useState } from "react";
import { INPUT } from "../d3/shared/fields";
import { useChatSwitches } from "../frame/chat";
import { Button, cx, Panel } from "../shared/ui";
import {
  arrived,
  couldBePlayers,
  otherRules,
  type Read,
  type RoomLine,
  type RuleSet,
  told,
} from "../shared/world/chatRules";
import type { Bot } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { OneLine, UNCHECKED } from "./Line";
import { lookOf } from "./looks";

/** How many of the chat's last lines, each once, can be picked. */
const TO_PICK = 40;

/** Why a line looks as it does, in one sentence. */
function because(
  read: Pick<Read, "origin" | "sender" | "gives" | "rule" | "toBot" | "kind">,
): string {
  const { origin, sender, gives, rule, toBot } = read;
  const caught =
    rule === null || gives === null ? "" : ` “${rule.pattern}” gives it “${gives.name}”.`;
  if (origin === "player" && sender !== null) {
    const how = sender.checked
      ? `It's a player's line: Minecraft says ${sender.name} wrote it.`
      : `It's a player's line, from “${sender.name}”. ${UNCHECKED}`;
    return `${how}${caught}${
      toBot === null ? "" : toBot === "whisper" ? " It was said to the bot." : " It names the bot."
    }`;
  }
  return caught === ""
    ? origin === "bot"
      ? "It's the bot's own line."
      : "No rule fits. It's shown as “Server”, without a mark."
    : `The rule${caught}`;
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
  const { world } = useWorld();
  const switches = useChatSwitches();
  const id = useId();
  const [text, setText] = useState("");
  /** The line that was picked, by its ID: it's known who wrote it. */
  const [picked, setPicked] = useState<number | null>(null);
  const lines = world.chat?.rooms[bot.name];
  const toPick = useMemo(() => {
    const each = new Map<string, RoomLine>();
    for (const line of (lines ?? []).toReversed()) {
      const key = `${line.from ?? ""} ${line.text}`;
      if (line.kind !== "own" && !each.has(key) && each.size < TO_PICK) {
        each.set(key, line);
      }
    }
    return [...each.values()];
  }, [lines]);
  const chosen = picked === null ? undefined : lines?.find((one) => one.id === picked);
  const tried: Pick<RoomLine, "kind" | "from" | "text"> | null =
    chosen ?? (text.trim() === "" ? null : { kind: "system", from: null, text: text.trim() });
  const around = { set, edition: bot.edition, bot: bot.name };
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
            value={chosen === undefined ? text : arrived(chosen, bot.edition).text}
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
        <Tried
          tried={tried}
          isPasted={chosen === undefined}
          around={around}
          sinceOwn={chosen === undefined ? null : sinceOwn(lines ?? [], chosen)}
          allowed={switches}
        />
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
  return `${line.time} ${from === null ? "" : `${from}: `}${text}`;
};

/** How long before `line` the bot had sent something, in seconds. */
function sinceOwn(lines: readonly RoomLine[], line: RoomLine): number | null {
  const own = lines.findLast((one) => one.kind === "own" && one.id < line.id);
  return own === undefined ? null : line.real - own.real;
}

function Tried({
  tried,
  isPasted,
  around,
  sinceOwn: since,
  allowed,
}: {
  tried: Pick<RoomLine, "kind" | "from" | "text">;
  isPasted: boolean;
  around: { set: RuleSet; edition: Bot["edition"]; bot: string };
  sinceOwn: number | null;
  allowed: ReturnType<typeof useChatSwitches>;
}) {
  const made = told(tried, { ...around, sinceOwn: since });
  const read: Read = { ...made, id: 0, at: 0, time: "", by: null };
  // The same line right after one of the bot's own: only there some rules count.
  const answered = told(tried, { ...around, sinceOwn: 0 });
  const isAnswer = answered.rule !== made.rule && answered.gives !== null;
  const isDoubtful = couldBePlayers(around.set, read);
  return (
    <div data-name="tried" aria-live="polite" className="flex flex-col gap-1.5">
      <OneLine read={read} look={lookOf(read, allowed)} bot={around.bot} />
      <p data-name="tried-because" className="flex items-start gap-1.5">
        <CircleCheckIcon aria-hidden className="mt-0.5 size-4 shrink-0 text-muted-foreground" />
        <span>
          {because(read)}
          {isAnswer && answered.rule?.within != null
            ? ` Within ${answered.rule.within} seconds after a line of the bot's it's “${answered.gives?.name}”.`
            : ""}
          {isPasted ? (
            <span className="text-muted-foreground">
              {" "}
              Tried as the server's text: a pasted line doesn't say who wrote it.
            </span>
          ) : null}
        </span>
      </p>
      {isDoubtful ? (
        <p data-name="could-be-players" className="flex items-start gap-1.5 tone-warning tone-word">
          <TriangleAlertIcon aria-hidden className="mt-0.5 size-4 shrink-0 text-warning" />
          <span>
            <span className="font-semibold">A player could write this line.</span>{" "}
            {read.origin === "player"
              ? "It begins like one of the server's, but it's never shown as that."
              : read.gives === null
                ? "There's a player's name before what looks like the server's. So no rule of the server's fits."
                : otherRules(around.set).length === around.set.rules.length
                  ? "Nothing says yet how a player's line begins here, so the server's can't be told from it."
                  : "Begin the rule with something only the server can write."}
          </span>
        </p>
      ) : null}
    </div>
  );
}
