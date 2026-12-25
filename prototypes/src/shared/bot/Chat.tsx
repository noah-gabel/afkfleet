// The server's chat as the bot reads it, as plain text, and a line to say something back.
import { ChevronDownIcon, SendHorizontalIcon } from "lucide-react";
import { useLayoutEffect, useRef, useState } from "react";
import { useControls } from "../../frame/rights";
import { arrive, relocate } from "../motion/acts";
import { cx, Panel } from "../ui";
import { hourOf } from "../world/change";
import type { Bot, ChatLine } from "../world/types";
import { useWorld } from "../world/world";
import { isHere, isOnline } from "./state";
import { useChatWords } from "./wording";

/** The server's lines for an hour's sales: the last one and how many there were, or all of them. */
function Sales({
  line,
  many: { from, lines },
  clock,
  open,
  onOpen,
}: {
  line: ChatLine;
  many: NonNullable<ChatLine["many"]>;
  clock: number;
  open: boolean;
  onOpen: (from: number) => void;
}) {
  const [first] = lines;
  if (first === undefined || lines.length === 1) {
    return <span className="text-console-accent">{line.text}</span>;
  }
  const isNow = hourOf(clock) === from;
  const when = isNow ? `since ${first.time}` : `from ${first.time} to ${line.time}`;
  return (
    <div className="flex min-w-0 flex-1 flex-col">
      <button
        type="button"
        data-name="chat-sales"
        aria-expanded={open}
        onClick={() => onOpen(from)}
        className="rounded-sm text-left text-console-accent underline-offset-4 hover:underline"
      >
        {line.text}{" "}
        <span className="whitespace-nowrap text-console-muted">
          · {lines.length} times {when}
          <ChevronDownIcon
            aria-hidden
            className={cx("ml-1 inline size-3 motion-turn", open && "rotate-180")}
          />
        </span>
      </button>
      {open ? (
        <ol className="flex flex-col border-l border-console-muted pl-2">
          {lines.map((one, at) => (
            // biome-ignore lint/suspicious/noArrayIndexKey: they never change their places
            <li key={at}>
              <span className="text-console-muted">{one.time}</span>{" "}
              <span className="text-console-accent">{one.text}</span>
            </li>
          ))}
        </ol>
      ) : null}
    </div>
  );
}

export function Chat({
  bot,
  lines,
  clock,
}: {
  bot: Bot;
  /** What's shown of its chat: all of it, or what was there when the updates were paused. */
  lines: readonly ChatLine[];
  /** When that was, on the world's clock. */
  clock: number;
}) {
  const { act } = useWorld();
  const words = useChatWords(bot);
  const controls = useControls()(bot);
  /** The hours whose sales are shown one by one. */
  const [opened, setOpened] = useState<readonly number[]>([]);
  const [text, setText] = useState("");
  const list = useRef<HTMLOListElement>(null);
  const online = isHere(bot);
  const last = lines.at(-1)?.id;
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
    for (const line of element.querySelectorAll<HTMLElement>("[data-line]")) {
      if (Number(line.dataset.line) > before) {
        arrive(line, { wait: 30 });
      } else if (up > 0 && line.offsetTop + line.offsetHeight > was) {
        relocate(line, { x: 0, y: up });
      }
    }
  }, [last]);
  /** The hour whose sales were just opened: they may be below what the list shows. */
  const toShow = useRef<number | null>(null);
  useLayoutEffect(() => {
    const from = toShow.current;
    toShow.current = null;
    if (from === null || !opened.includes(from)) {
      return;
    }
    const line = list.current?.querySelector<HTMLElement>(`[data-hour="${from}"]`);
    if (list.current !== null && line != null) {
      list.current.scrollTop = line.offsetTop - 8;
    }
  }, [opened]);
  return (
    <Panel name="chat" title="Chat">
      <ol
        ref={list}
        aria-label={`Chat of ${bot.name}`}
        onScroll={({ currentTarget: { scrollHeight, scrollTop, clientHeight } }) => {
          follows.current = scrollHeight - scrollTop - clientHeight < 24;
        }}
        className="relative flex h-52 scroll-m-2 flex-col gap-0.5 overflow-y-auto rounded-md bg-console-bg p-2 font-mono text-xs leading-5 text-console-fg"
      >
        {last === undefined ? (
          <li className="text-console-muted">
            {isOnline(bot) ? "Nothing yet." : "Nothing yet. Start the bot to read the chat."}
          </li>
        ) : null}
        {lines.map((line) => (
          <li
            data-name="chat-line"
            key={line.id}
            data-line={line.id}
            data-hour={line.many?.from}
            className={cx("break-words", line.many !== undefined && "flex gap-[1ch]")}
          >
            <span className="text-console-muted">{line.time}</span>{" "}
            {line.many !== undefined ? (
              <Sales
                line={line}
                many={line.many}
                clock={clock}
                open={opened.includes(line.many.from)}
                onOpen={(from) => {
                  toShow.current = from;
                  setOpened((now) =>
                    now.includes(from) ? now.filter((one) => one !== from) : [...now, from],
                  );
                }}
              />
            ) : line.from === null ? (
              <span className="text-console-accent">{words(line)}</span>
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
      {controls ? (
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
            className="h-8 w-full min-w-0 rounded-lg border border-input bg-field px-2.5 text-sm control-size placeholder:text-muted-foreground disabled:opacity-60"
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
      ) : null}
    </Panel>
  );
}
