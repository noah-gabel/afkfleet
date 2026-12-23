// The server's chat as the bot reads it, as plain text, and a line to say something back.
import { SendHorizontalIcon } from "lucide-react";
import { useLayoutEffect, useRef, useState } from "react";
import { arrive, mannerOf, offsetOf, travel } from "../motion/play";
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
  const known = useRef<number | undefined>(undefined);
  // A new line brings the list to its end: the lines go up by as much, and the new one comes in. It's
  // done before it's painted, so nothing jumps first.
  useLayoutEffect(() => {
    const element = list.current;
    const before = known.current;
    known.current = last;
    if (element === null || before === last || !follows.current) {
      return;
    }
    const was = element.scrollTop;
    element.scrollTop = element.scrollHeight;
    const up = element.scrollTop - was;
    if (before === undefined || last === undefined) {
      return;
    }
    const manner = mannerOf(element, "move");
    for (const line of element.querySelectorAll<HTMLElement>("[data-line]")) {
      if (Number(line.dataset.line) > before) {
        arrive(line);
      } else if (up > 0 && line.offsetTop + line.offsetHeight > was) {
        travel(line, 0, up + offsetOf(line).y, manner);
      }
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
        className="relative flex h-52 flex-col gap-0.5 overflow-y-auto rounded-md bg-console-bg p-2 font-mono text-xs leading-5 text-console-fg"
      >
        {last === undefined ? (
          <li className="text-console-muted">Nothing yet. Start the bot to read the chat.</li>
        ) : null}
        {bot.chat.map((line) => (
          <li data-name="chat-line" key={line.id} data-line={line.id} className="break-words">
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
          className="h-8 w-full min-w-0 rounded-lg border border-input bg-background px-2.5 text-sm control-size placeholder:text-muted-foreground disabled:opacity-60"
        />
        <button
          type="submit"
          data-name="chat-send"
          aria-label="Send"
          disabled={!online || text.trim() === ""}
          className="inline-flex size-8 shrink-0 items-center justify-center rounded-lg bg-primary text-primary-foreground control-size motion-fade hover:bg-primary/90 disabled:opacity-50"
        >
          <SendHorizontalIcon aria-hidden className="size-4" />
        </button>
      </form>
    </Panel>
  );
}
