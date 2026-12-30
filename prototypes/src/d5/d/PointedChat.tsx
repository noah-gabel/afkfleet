// Option D, "Folded, by pointing": what was put away folds, one line for each kind, and all else stays whole.
// Over it are two filters and no more: all lines, and what was said to the bot. An admin says in the stream
// itself what's in the way: a press on a line opens "Lines like this…". A Member folds and filters for themself.
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { useChatSwitches } from "../../frame/chat";
import { Button } from "../../shared/ui";
import type { Read } from "../../shared/world/chatRules";
import type { Bot } from "../../shared/world/types";
import { useWorld } from "../../shared/world/world";
import { ChatBox, ChatFoot } from "../ChatFoot";
import { Chips } from "../Chips";
import { Fold, Inside, Repeat, Said, useFolds } from "../Folds";
import { EarlierRow, FurtherRow, Nameless } from "../Heads";
import { LineRow } from "../Line";
import { Around, PressedRow, useRowKeys } from "../PressedRow";
import { useSeen } from "../RoomNews";
import { useEarlier, useFurther, useMine, usePaused, useReads } from "../reads";
import { Stream, type StreamTools } from "../Stream";
import { PointedAt } from "./PointedAt";
import { PointedRules } from "./PointedRules";
import { wordsOf } from "./words";

const CHIPS = ["all", "bot"] as const;
type ChipId = (typeof CHIPS)[number];
const NAMES: Readonly<Record<ChipId, string>> = { all: "All", bot: "To the bot" };
const isToBot = ({ toBot }: Read) => toBot !== null;

export function PointedChat({ bot }: { bot: Bot }) {
  const { world } = useWorld();
  const switches = useChatSwitches();
  const { palette } = switches;
  const allowed = useMemo(() => ({ palette, highlight: "on" }) as const, [palette]);
  const mayPoint = world.persona === "admin";
  const reads = useReads(bot);
  const paused = usePaused(reads);
  const { shown } = paused;
  const [mine, setMine] = useMine();
  const chip: ChipId = mine.chip === "bot" ? "bot" : "all";
  const { more, until } = useEarlier(bot);
  const { found, looked, look } = useFurther(bot, "bot", isToBot);
  const toBot = useMemo(() => [...found, ...shown.filter(isToBot)], [found, shown]);
  const { rows, open, onStill, press, close } = useFolds(shown, {
    switches,
    mine,
    hasSales: false,
  });
  const [pressed, setPressed] = useState<Read | null>(null);
  const [isAsking, setAsking] = useState(false);
  const tools = useRef<StreamTools>(null);
  const newest = shown.at(-1)?.id ?? 0;
  const last = chip === "all" ? shown.at(-1) : toBot.at(-1);
  const ids = useMemo(
    () =>
      chip === "bot"
        ? toBot.map(({ id }) => id)
        : rows.flatMap((row) =>
            row.is === "line"
              ? [row.read.id]
              : row.is === "repeat"
                ? [row.at]
                : open.includes(row.id)
                  ? row.lines.map(({ id }) => id).toReversed()
                  : [],
          ),
    [chip, toBot, rows, open],
  );
  const { stop, setAt, onKeyDown } = useRowKeys(ids);

  // What was looked at is known again when this chat is opened the next time.
  const left = useRef({ chip, newest, mine, setMine, until });
  left.current = { chip, newest, mine, setMine, until };
  useEffect(
    () => () => {
      const { chip: on, newest: now, mine: own, setMine: set } = left.current;
      set({ looked: { ...own.looked, [on]: now } });
    },
    [],
  );
  const choose = (next: ChipId) => {
    setMine({ chip: next, looked: { ...mine.looked, [chip]: newest, [next]: newest } });
    setAt(null);
  };
  /** The line that's shown among all the others once they're there. */
  const around = useRef<number | null>(null);
  const showAround = useCallback(
    (id: number) => {
      around.current = id;
      const { chip: on, newest: now, mine: own, setMine: set, until: load } = left.current;
      // A line that was found further back isn't among those the app has yet.
      load(id);
      set({ chip: "all", looked: { ...own.looked, [on]: now, all: now } });
      setAt(id);
    },
    [setAt],
  );
  useLayoutEffect(() => {
    const { current: id } = around;
    if (chip === "all" && id !== null && shown.some((read) => read.id === id)) {
      tools.current?.show(id, "button");
      around.current = null;
    }
  }, [chip, shown]);

  const point = useCallback(
    (read: Read) => {
      setAt(read.id);
      setPressed(read);
    },
    [setAt],
  );
  const neverFold = (id: string) => {
    close(id);
    setMine({ unfolded: [...mine.unfolded, id] });
  };
  const onSight = useSeen();
  const fresh = useCallback(
    (id: number) => (chip === "bot" ? toBot : shown).filter((one) => one.id > id).length,
    [chip, toBot, shown],
  );
  /** A line of its own: an admin can press on it. */
  const line = (read: Read, lines: readonly Read[] = [read], at = read.id) =>
    mayPoint ? (
      <PressedRow
        key={read.id}
        read={read}
        at={at}
        holds={lines.length}
        bot={bot.name}
        {...allowed}
        isStop={at === stop}
        onPress={point}
        onReach={setAt}
        onAround={chip === "bot" ? showAround : null}
      >
        <Said lines={lines} />
      </PressedRow>
    ) : lines.length > 1 ? (
      <Repeat key={read.id} at={at} lines={lines} bot={bot.name} allowed={allowed} />
    ) : (
      <LineRow
        key={read.id}
        read={read}
        bot={bot.name}
        {...allowed}
        behind={chip === "bot" ? <Around id={read.id} isStop onAround={showAround} /> : undefined}
      />
    );
  return (
    <ChatBox came={reads.length}>
      <div className="flex flex-wrap items-center justify-between gap-x-4">
        <Chips
          chips={CHIPS}
          names={NAMES}
          loud={["bot"]}
          chosen={chip}
          newIn={(one) => {
            const since = mine.looked[one] ?? 0;
            return one === chip
              ? 0
              : shown.filter((read) => read.id > since && (one === "all" || isToBot(read))).length;
          }}
          onChoose={choose}
        />
        <Nameless />
      </div>
      <Stream
        key={chip}
        label={chip === "all" ? `Chat of ${bot.name}` : `Said to the bot, chat of ${bot.name}`}
        last={last?.id ?? 0}
        isOwn={last?.by === world.me}
        fresh={fresh}
        head={
          chip === "all" ? (
            <EarlierRow bot={bot} />
          ) : (
            <FurtherRow
              bot={bot}
              what="said to the bot"
              many={toBot.length}
              looked={looked}
              look={look}
            />
          )
        }
        onTop={chip === "all" ? more : undefined}
        onStill={onStill}
        onSight={onSight}
        onKeyDown={mayPoint ? onKeyDown : undefined}
        isStop={!mayPoint || ids.length === 0}
        tools={tools}
        className="flex-1"
      >
        {chip === "bot" ? (
          toBot.length === 0 ? (
            <li className="text-console-muted">Nobody said anything to the bot in these lines.</li>
          ) : (
            toBot.map((read) => line(read))
          )
        ) : (
          rows.map((row) =>
            row.is === "line" ? (
              line(row.read)
            ) : row.is === "repeat" ? (
              row.lines.slice(-1).map((read) => line(read, row.lines, row.at))
            ) : (
              <Fold
                key={row.id}
                row={row}
                words={wordsOf(row.lines[0]?.gives?.name ?? "")}
                isOpen={open.includes(row.id)}
                allowed={allowed}
                onPress={press}
                onNever={neverFold}
              >
                {mayPoint ? (
                  row.lines.toReversed().map((read) => line(read))
                ) : (
                  <Inside lines={row.lines} bot={bot.name} />
                )}
              </Fold>
            ),
          )
        )}
      </Stream>
      <ChatFoot bot={bot} paused={paused}>
        <Button data-name="chat-rules" variant="outline" onClick={() => setAsking(true)}>
          Chat rules
        </Button>
      </ChatFoot>
      {pressed === null ? null : (
        <PointedAt
          bot={bot}
          read={pressed}
          reads={reads}
          onRules={() => {
            setPressed(null);
            setAsking(true);
          }}
          onClose={() => setPressed(null)}
        />
      )}
      {isAsking ? <PointedRules bot={bot} reads={reads} onClose={() => setAsking(false)} /> : null}
    </ChatBox>
  );
}
