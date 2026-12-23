// The server's chat as the bot reads it, as plain text, and a line to say something back.
import { SendHorizontalIcon } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { Panel } from "../ui";
import type { Bot } from "../world/types";
import { useWorld } from "../world/world";
import { isHere } from "./state";

export function Chat({ bot }: { bot: Bot }) {
  const { act } = useWorld();
  const [text, setText] = useState("");
  const list = useRef<HTMLOListElement>(null);
  const online = isHere(bot);
  const last = bot.chat.at(-1)?.id;
  // Whoever has scrolled up reads: only a list that's at its end follows the chat.
  const follows = useRef(true);
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new line scrolls the list to its end
  useEffect(() => {
    if (follows.current) {
      list.current?.scrollTo({ top: list.current.scrollHeight });
    }
  }, [last]);
  return (
    <Panel name="chat" title="Chat">
      <ol
        ref={list}
        aria-label={`Chat of ${bot.name}`}
        onScroll={({ currentTarget: { scrollHeight, scrollTop, clientHeight } }) => {
          follows.current = scrollHeight - scrollTop - clientHeight < 24;
        }}
        className="flex h-52 flex-col gap-0.5 overflow-y-auto rounded-md bg-console-bg p-2 font-mono text-xs leading-5 text-console-fg"
      >
        {last === undefined ? (
          <li className="text-console-muted">Nothing yet. Start the bot to read the chat.</li>
        ) : null}
        {bot.chat.map((line) => (
          <li data-name="chat-line" key={line.id} className="break-words">
            <span className="text-console-muted">{line.time}</span>{" "}
            {line.from === null ? (
              <span className="text-console-accent">{line.text}</span>
            ) : (
              <>
                <span className={line.from === bot.name ? "font-semibold" : undefined}>
                  {line.from}:
                </span>{" "}
                {line.text}
              </>
            )}
          </li>
        ))}
      </ol>
      <form
        className="mt-2 flex gap-2"
        onSubmit={(event) => {
          event.preventDefault();
          const said = text.trim();
          if (said !== "" && bot.state === "online") {
            follows.current = true;
            act({ type: "say", bot: bot.name, text: said });
            setText("");
          }
        }}
      >
        <input
          type="text"
          aria-label={`Say something as ${bot.name}`}
          placeholder={online ? `Say something as ${bot.name}` : "Only while it's online"}
          disabled={!online}
          value={text}
          maxLength={256}
          onChange={(event) => setText(event.target.value)}
          data-name="chat-input"
          className="h-8 w-full min-w-0 rounded-lg border border-input bg-background px-2.5 text-sm placeholder:text-muted-foreground disabled:opacity-60"
        />
        <button
          type="submit"
          data-name="chat-send"
          aria-label="Send"
          disabled={!online || text.trim() === ""}
          className="inline-flex size-8 shrink-0 items-center justify-center rounded-lg bg-primary text-primary-foreground hover:bg-primary/90 disabled:opacity-50"
        >
          <SendHorizontalIcon aria-hidden className="size-4" />
        </button>
      </form>
    </Panel>
  );
}
