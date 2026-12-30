// Option B, "Channels": a row of chips over the lines, each a kind of line with how many are new in it. One
// press shows only those, and a line there leads back to what was said around it. What a line is, is said in
// the chat too: a press on a line opens "Lines like this are…".
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { useChatSwitches } from "../../frame/chat";
import type { Read } from "../../shared/world/chatRules";
import type { Bot } from "../../shared/world/types";
import { useWorld } from "../../shared/world/world";
import { ChatBox, ChatFoot } from "../ChatFoot";
import { Chips } from "../Chips";
import { EarlierRow, FurtherRow, Nameless } from "../Heads";
import { PressedRow, useRowKeys } from "../PressedRow";
import { useEarlier, useFurther, useMine, usePaused, useReads } from "../reads";
import { Stream, type StreamTools } from "../Stream";
import { asChip, CHIP_LINES, CHIP_NAMES, CHIPS, type ChipId, isUnder, NOTHING_IN } from "./chips";
import { LinesLikeThis } from "./LinesLikeThis";
import { Suggestions } from "./Suggestions";

export function ChannelChat({ bot }: { bot: Bot }) {
  const { world } = useWorld();
  const { palette, highlight } = useChatSwitches();
  const reads = useReads(bot);
  const paused = usePaused(reads);
  const [mine, setMine] = useMine();
  const chip = asChip(mine.chip);
  const { shown } = paused;
  const under = useCallback((read: Read) => isUnder(chip, read), [chip]);
  const { found, looked, look } = useFurther(bot, chip, under);
  const { more, until } = useEarlier(bot);
  const lines = useMemo(
    () => (chip === "all" ? shown : [...found, ...shown.filter(under)]),
    [chip, found, shown, under],
  );
  const newest = shown.at(-1)?.id ?? 0;
  const last = lines.at(-1);
  const tools = useRef<StreamTools>(null);
  const [pressed, setPressed] = useState<Read | null>(null);
  const ids = useMemo(() => lines.map(({ id }) => id), [lines]);
  const { stop, setAt, onKeyDown } = useRowKeys(ids);

  // What was looked at is known again when this chat is opened the next time.
  const left = useRef({ chip, newest, mine, setMine, until });
  left.current = { chip, newest, mine, setMine, until };
  useEffect(
    () => () => {
      const { chip: on, newest: until, mine: own, setMine: set } = left.current;
      set({ looked: { ...own.looked, [on]: until } });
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
    if (chip === "all" && lines.some(({ id }) => id === around.current)) {
      const { current: id } = around;
      if (id !== null) {
        tools.current?.show(id, "button");
      }
      around.current = null;
    }
  }, [chip, lines]);

  const fresh = useCallback((id: number) => lines.filter((one) => one.id > id).length, [lines]);
  const press = useCallback(
    (read: Read) => {
      setAt(read.id);
      setPressed(read);
    },
    [setAt],
  );
  const rows = useMemo(
    () =>
      lines.map((read) => (
        <PressedRow
          key={read.id}
          read={read}
          bot={bot.name}
          palette={palette}
          highlight={highlight}
          isStop={read.id === stop}
          onPress={press}
          onReach={setAt}
          onAround={chip === "all" ? null : showAround}
        />
      )),
    [lines, bot.name, palette, highlight, stop, press, chip, showAround, setAt],
  );
  return (
    <ChatBox came={reads.length}>
      <Nameless />
      <Chips
        chips={CHIPS}
        names={CHIP_NAMES}
        loud={["bot"]}
        chosen={chip}
        newIn={(one) => {
          const since = mine.looked[one] ?? 0;
          return one === chip
            ? 0
            : shown.filter((read) => read.id > since && isUnder(one, read)).length;
        }}
        onChoose={choose}
      />
      <Stream
        key={chip}
        label={chip === "all" ? `Chat of ${bot.name}` : `${CHIP_NAMES[chip]}, chat of ${bot.name}`}
        last={last?.id ?? 0}
        isOwn={last?.by === world.me}
        fresh={fresh}
        onKeyDown={onKeyDown}
        head={
          chip === "all" ? (
            <EarlierRow bot={bot} />
          ) : (
            <FurtherRow
              bot={bot}
              what={CHIP_LINES[chip]}
              many={lines.length}
              looked={looked}
              look={look}
            />
          )
        }
        onTop={chip === "all" ? more : undefined}
        isStop={lines.length === 0}
        tools={tools}
        className="flex-1"
      >
        {lines.length === 0 ? <li className="text-console-muted">{NOTHING_IN[chip]}</li> : rows}
      </Stream>
      <Suggestions bot={bot} reads={reads} />
      <ChatFoot bot={bot} paused={paused} />
      {pressed === null ? null : (
        <LinesLikeThis bot={bot} read={pressed} reads={reads} onClose={() => setPressed(null)} />
      )}
    </ChatBox>
  );
}
