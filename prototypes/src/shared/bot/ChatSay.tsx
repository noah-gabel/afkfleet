// The line to have the bot say something in the server's chat, for who controls it.
import { LoaderCircleIcon, SendHorizontalIcon, TriangleAlertIcon } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useControls, useManages } from "../../frame/rights";
import { NEXT_TRY, type NextSay, readNow, setNow } from "../../today/now";
import { Locked, useLocked } from "../locked";
import { isLost } from "../world/facts";
import type { Bot } from "../world/types";
import { useWorld } from "../world/world";
import { isHere } from "./state";

/** What was said as each bot, for the arrow keys. */
const said = new Map<string, string[]>();
const KEEPS = 50;
/** How long a line is on its way, in ms. */
const SENDS = 500;

/** Why a line wasn't sent. The text stays in the field. */
const NOT_SENT: Readonly<Record<NonNullable<NextSay>, (bot: string) => string>> = {
  fast: () => `Not sent: the server takes only a few lines at a time. Try again in ${NEXT_TRY} s.`,
  signed: () => "Not sent: this server takes only signed chat, and a bot can't sign.",
  gone: (bot) => `Not sent: ${bot} left the server at that moment.`,
  slow: () => "Nobody knows whether it was sent. Look at the chat before you send it again.",
};

export function ChatSay({ bot }: { bot: Bot }) {
  const { world, act } = useWorld();
  const controls = useControls()(bot);
  const manages = useManages()(bot);
  const [text, setText] = useState("");
  const [not, setNot] = useState<string | null>(null);
  const [isSending, setSending] = useState(false);
  /** How far back the arrow keys went, and what was typed before. */
  const back = useRef({ by: 0, typed: "" });
  const lost = isLost(world);
  const online = isHere(bot) && !lost;
  const locked = useLocked(bot);
  useEffect(() => {
    if (!isSending) {
      return;
    }
    const timer = window.setTimeout(() => {
      const { nextSay } = readNow();
      setNow({ nextSay: null });
      setSending(false);
      const line = text.trim();
      if (line.startsWith("/") && !manages) {
        setNot(
          `Not sent: a command needs the right to manage ${bot.name}. ${bot.sharedBy ?? "Its owner"} can give it to you.`,
        );
      } else if (nextSay !== null) {
        setNot(NOT_SENT[nextSay](bot.name));
      } else {
        act({ type: "say", bot: bot.name, text: line });
        said.set(bot.name, [...(said.get(bot.name) ?? []), line].slice(-KEEPS));
        back.current = { by: 0, typed: "" };
        setText("");
      }
    }, SENDS);
    return () => window.clearTimeout(timer);
  }, [isSending, text, bot.name, bot.sharedBy, manages, act]);
  const recall = (by: number) => {
    const lines = said.get(bot.name) ?? [];
    const next = Math.max(0, Math.min(lines.length, back.current.by + by));
    if (next !== back.current.by) {
      const typed = back.current.by === 0 ? text : back.current.typed;
      back.current = { by: next, typed };
      setText(next === 0 ? typed : (lines.at(-next) ?? typed));
      setNot(null);
    }
  };
  return controls ? (
    <Locked bot={bot} className="contents">
      <form
        className="mt-2 flex flex-wrap gap-2"
        onSubmit={(event) => {
          event.preventDefault();
          if (text.trim() !== "" && bot.state === "online" && !lost && !isSending) {
            setNot(null);
            setSending(true);
          }
        }}
      >
        <span className="flex w-full min-w-0 gap-2">
          <input
            type="text"
            aria-label={`Say something as ${bot.name}`}
            placeholder={
              locked !== null && !lost
                ? locked
                : online
                  ? `Say something as ${bot.name}`
                  : lost
                    ? "Only with a connection to the fleet"
                    : "Only while it's online"
            }
            disabled={!online}
            readOnly={locked !== null || isSending}
            value={text}
            maxLength={256}
            onChange={(event) => {
              setText(event.target.value);
              setNot(null);
              back.current.by = 0;
            }}
            onKeyDown={(event) => {
              if (event.key === "ArrowUp" || event.key === "ArrowDown") {
                event.preventDefault();
                recall(event.key === "ArrowUp" ? 1 : -1);
              }
            }}
            data-name="chat-input"
            className="h-8 w-full min-w-0 rounded-lg border border-input bg-field px-2.5 text-sm control-size placeholder:text-muted-foreground disabled:opacity-60"
          />
          <button
            type="submit"
            data-name="chat-send"
            aria-label={isSending ? "Sending" : "Send"}
            disabled={!online || (text.trim() === "" && locked === null)}
            className="inline-flex size-8 shrink-0 items-center justify-center rounded-lg bg-primary text-primary-foreground control-size motion-fade hover:bg-primary/90 disabled:opacity-50"
          >
            {isSending ? (
              <LoaderCircleIcon aria-hidden className="size-4 animate-spin" />
            ) : (
              <SendHorizontalIcon aria-hidden className="size-4" />
            )}
          </button>
        </span>
        {not === null ? null : (
          <span
            data-name="not-sent"
            role="alert"
            className="flex w-full items-start gap-1.5 text-note tone-warning tone-word"
          >
            <TriangleAlertIcon aria-hidden className="mt-0.5 size-3.5 shrink-0" />
            {not}
          </span>
        )}
      </form>
    </Locked>
  ) : null;
}
