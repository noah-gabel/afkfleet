// Option C, "Folded stream": the chat is quiet by itself. The app knows what each class means: a reply and
// money stay whole and are marked, what's said to the bot is counted on the room's name, and the bot's sales,
// announcements and noise are one line each, which opens on a press and closes again.
import { ChevronDownIcon } from "lucide-react";
import { memo, useCallback, useMemo, useRef, useState } from "react";
import { useChatSwitches } from "../../frame/chat";
import { count } from "../../shared/format";
import { Button, CountBadge, cx } from "../../shared/ui";
import type { Read } from "../../shared/world/chatRules";
import type { Bot } from "../../shared/world/types";
import { useWorld } from "../../shared/world/world";
import { ChatBox, ChatFoot } from "../ChatFoot";
import { LineRow } from "../Line";
import { ALL_ALLOWED, inColour, Mark } from "../looks";
import { useMine, usePaused, useReads } from "../reads";
import { Stream } from "../Stream";
import {
  countOf,
  FOLD_WORDS,
  type FoldId,
  isFolded,
  NO_PLACES,
  type Places,
  rowsOf,
} from "./folds";
import { KnownRules } from "./KnownRules";

export function FoldedChat({ bot }: { bot: Bot }) {
  const { world, act } = useWorld();
  const switches = useChatSwitches();
  const reads = useReads(bot);
  const paused = usePaused(reads);
  const [mine, setMine] = useMine();
  const [open, setOpen] = useState<readonly FoldId[]>([]);
  const [places, setPlaces] = useState<Places>(NO_PLACES);
  const [isAsking, setAsking] = useState(false);
  const { shown } = paused;
  const last = shown.at(-1);
  const { unfolded } = mine;
  const folded = useCallback(
    (id: string) => isFolded(switches, { unfolded }, id),
    [switches, unfolded],
  );
  const rows = useMemo(() => rowsOf(shown, folded, places), [shown, folded, places]);

  // As it's shown now, for when somebody comes or goes.
  const now = useRef({ shown, folded, open });
  now.current = { shown, folded, open };
  /** While somebody is on the stream, and while a fold is open, no fold goes to where its newest line is. */
  const onStill = useCallback((isStill: boolean) => {
    const { shown: lines, folded: folds, open: opened } = now.current;
    setPlaces((before) => ({
      since: isStill ? (lines.at(-1)?.id ?? 0) : null,
      at: Object.fromEntries(
        rowsOf(lines, folds, before).flatMap((row) =>
          row.is === "fold" && (isStill || opened.includes(row.id)) ? [[row.id, row.at]] : [],
        ),
      ),
    }));
  }, []);
  const press = useCallback((id: FoldId, at: number) => {
    setOpen((now) => (now.includes(id) ? now.filter((one) => one !== id) : [...now, id]));
    setPlaces((before) => ({ ...before, at: { ...before.at, [id]: at } }));
  }, []);
  const neverFold = (id: FoldId) => {
    setOpen((now) => now.filter((one) => one !== id));
    setMine({ unfolded: [...unfolded, id] });
  };

  // What's said to the bot counts until it was in sight.
  const seen = world.chat?.mine[world.me]?.seen;
  const isKept = switches.keep === "on";
  const onSight = useCallback(
    (parts: readonly HTMLElement[]) => {
      const more = parts
        .filter(({ dataset }) => dataset.toBot !== undefined)
        .map(({ dataset }) => Number(dataset.row))
        .filter((id) => seen?.includes(id) !== true);
      if (more.length > 0) {
        const change = { seen: [...(seen ?? []), ...more] };
        act({ type: "chat", step: { do: "mine", isKept, change } });
      }
    },
    [seen, act, isKept],
  );
  const fresh = useCallback((id: number) => shown.filter((one) => one.id > id).length, [shown]);
  return (
    <ChatBox came={reads.length}>
      <Stream
        label={`Chat of ${bot.name}`}
        last={last?.id ?? 0}
        isOwn={last?.by === world.me}
        fresh={fresh}
        onStill={onStill}
        onSight={onSight}
        className="flex-1"
      >
        {rows.map((row) =>
          row.is === "line" ? (
            <LineRow key={row.read.id} read={row.read} bot={bot.name} {...ALL_ALLOWED} />
          ) : (
            <Fold
              key={row.id}
              id={row.id}
              at={row.at}
              lines={row.lines}
              bot={bot.name}
              isOpen={open.includes(row.id)}
              onPress={press}
              onNever={neverFold}
            />
          ),
        )}
      </Stream>
      <ChatFoot bot={bot} paused={paused}>
        <Button data-name="chat-rules" variant="outline" onClick={() => setAsking(true)}>
          Chat rules
        </Button>
      </ChatFoot>
      {isAsking ? <KnownRules bot={bot} reads={reads} onClose={() => setAsking(false)} /> : null}
    </ChatBox>
  );
}

/** Many lines as one. Open, it holds them all, the newest first: that's the one it had said. */
function Fold({
  id,
  at,
  lines,
  bot,
  isOpen,
  onPress,
  onNever,
}: {
  id: FoldId;
  at: number;
  lines: readonly Read[];
  bot: string;
  isOpen: boolean;
  onPress: (id: FoldId, at: number) => void;
  onNever: (id: FoldId) => void;
}) {
  const [first] = lines;
  const last = lines.at(-1);
  if (first === undefined || last === undefined) {
    return null;
  }
  const words = FOLD_WORDS[id];
  const many = Math.max(1, countOf(lines));
  const { colour, icon } = last.gives?.style ?? { colour: null, icon: null };
  return (
    <li data-name="fold" data-row={`fold-${id}`} data-class={id} style={inColour(colour)}>
      {/* It stays in sight above its lines, so it can be closed from anywhere among them. */}
      <div
        className={cx("flex items-center gap-2 bg-console-bg", isOpen && "sticky -top-1.5 z-10")}
      >
        <button
          type="button"
          data-name={`fold-${id}`}
          aria-expanded={isOpen}
          onClick={() => onPress(id, at)}
          className="flex min-w-0 flex-1 items-center gap-[0.75ch] rounded-sm border-l-3 border-transparent py-px pr-1 pl-1.5 text-left text-console-muted -outline-offset-2 hover:text-console-fg"
        >
          <span className="shrink-0">{last.time}</span>
          <span className="flex w-3.5 shrink-0 justify-center">
            <Mark icon={icon} />
          </span>
          <span className="min-w-0 truncate">
            <span data-name="fold-count" className="font-semibold">
              {count(many)} {many === 1 ? words.one : words.many}
            </span>{" "}
            since {first.time}, the last: {last.text}
          </span>
          <ChevronDownIcon
            aria-hidden
            className={cx("size-3.5 shrink-0 motion-turn", isOpen && "rotate-180")}
          />
        </button>
        {isOpen ? (
          <button
            type="button"
            data-name="never-fold"
            onClick={({ currentTarget }) => {
              // This button goes with the fold: the keys go on from the list.
              currentTarget.closest("ol")?.focus({ preventScroll: true });
              onNever(id);
            }}
            className="shrink-0 rounded-sm px-1 font-sans text-mark whitespace-nowrap text-console-fg underline underline-offset-4 -outline-offset-2 hover:no-underline"
          >
            Don't fold {words.them}
          </button>
        ) : null}
      </div>
      {isOpen ? <Inside lines={lines} bot={bot} /> : null}
    </li>
  );
}

const Inside = memo(function Inside({ lines, bot }: { lines: readonly Read[]; bot: string }) {
  return (
    <ol
      aria-label="The newest first"
      className="ml-3 flex flex-col gap-0.5 border-l border-console-muted pl-1"
    >
      {lines.toReversed().map((read) => (
        <LineRow key={read.id} read={read} bot={bot} {...ALL_ALLOWED} />
      ))}
    </ol>
  );
});

/** On the room's name: how many lines said to the bot the person hasn't had in sight yet. */
export function SaidCount({ bot }: { bot: Bot; isOpen: boolean }) {
  const { world } = useWorld();
  const reads = useReads(bot);
  const { chat } = world;
  const seen = new Set(chat?.mine[world.me]?.seen ?? []);
  const from = chat?.lookedAt ?? 0;
  const many = reads.filter(({ id, toBot }) => toBot !== null && id > from && !seen.has(id)).length;
  return many === 0 ? null : (
    <span data-name="said-count" className="ml-1.5 inline-flex align-middle">
      <CountBadge count={many} what={`, ${many} said to the bot`} />
    </span>
  );
}
