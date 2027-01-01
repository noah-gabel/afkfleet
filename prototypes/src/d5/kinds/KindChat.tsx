// D5 as decided: option B, the channels, mended once (D5-1 to D5-17). One whole stream in the kinds' colours
// under a row of chips, each a filter. Every line carries its kind's chip, filled or outlined. What's put away
// folds into one line with its count. A press on a line opens "Show lines like this as …".
import { XIcon } from "lucide-react";
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { useRoom } from "../../frame/page";
import { Button } from "../../shared/ui";
import type { Read } from "../../shared/world/chatRules";
import type { Bot } from "../../shared/world/types";
import { useWorld } from "../../shared/world/world";
import { ChatBox, ChatFoot } from "../ChatFoot";
import { type GroupOf, NO_PLACES, type Places, placesOf, type Row, rowsOf } from "../foldRows";
import { DayRow, EarlierRow, FurtherRow } from "../Heads";
import { useRowKeys } from "../PressedRow";
import { useEarlier, useFurther, usePaused, useReads } from "../reads";
import { Stream, type StreamTools } from "../Stream";
import { type ChipOf, KindChip, KindChips, KindFold, KindRow } from "./KindParts";
import { KindSheet, KindsList } from "./KindSheet";
import { useKinds, useOwn } from "./useKinds";

const ALL: ChipOf = { id: "all", name: "All", kind: null };
const TO_BOT: ChipOf = { id: "bot", name: "To the bot", kind: null };
const SAMPLE = { id: "sample", name: "Payment", colour: 3, icon: "coins" } as const;
const NO_FOLDS: readonly string[] = [];

/** The line that stands over the row `nth`, past any fold between them. */
function lineOver(rows: readonly Row[], nth: number): Read | null {
  for (let at = nth - 1; at >= 0; at -= 1) {
    const row = rows[at];
    if (row?.is === "line") {
      return row.read;
    }
  }
  return null;
}

type Asked = { is: "line"; read: Read } | { is: "kind"; id: string } | { is: "list" };

export function KindChat({ bot }: { bot: Bot }) {
  const { world } = useWorld();
  const [, setRoom] = useRoom();
  const reads = useReads(bot);
  const paused = usePaused(reads);
  const { shown } = paused;
  const [mine, setMine] = useOwn();
  const { kinds, kindOf } = useKinds(bot.server);
  const chips = useMemo<readonly ChipOf[]>(
    () => [ALL, TO_BOT, ...kinds.map((kind) => ({ id: kind.id, name: kind.name, kind }))],
    [kinds],
  );
  const chip = chips.some(({ id }) => id === mine.chip) ? mine.chip : "all";
  const chosen = chips.find(({ id }) => id === chip) ?? ALL;
  const isUnder = useCallback(
    (on: string, read: Read) =>
      on === "all" ? true : on === "bot" ? read.toBot !== null : kindOf(read)?.id === on,
    [kindOf],
  );
  const under = useCallback((read: Read) => isUnder(chip, read), [isUnder, chip]);
  const { found, looked, look } = useFurther(bot, chip, under);
  const { more, until } = useEarlier(bot);
  const lines = useMemo(
    () => (chip === "all" ? shown : [...found, ...shown.filter(under)]),
    [chip, found, shown, under],
  );

  // D5-8: what's put away folds, one fold a kind. A line said to the bot never does.
  const open = mine.openFolds ?? NO_FOLDS;
  const [places, setPlaces] = useState<Places>(NO_PLACES);
  const folding = useCallback<GroupOf>(
    (read) => {
      const kind = read.toBot === null ? kindOf(read) : null;
      return kind?.look === "away" ? kind.id : null;
    },
    [kindOf],
  );
  const rows = useMemo(() => rowsOf(shown, folding, places), [shown, folding, places]);
  const now = useRef({ shown, folding, open, mine, setMine, chip, until });
  now.current = { shown, folding, open, mine, setMine, chip, until };
  const onStill = useCallback((isStill: boolean) => {
    const { shown: all, folding: folds, open: opened } = now.current;
    setPlaces((before) => ({
      since: isStill ? (all.at(-1)?.id ?? 0) : null,
      at: placesOf(rowsOf(all, folds, before), ({ id }) => isStill || opened.includes(id)),
    }));
  }, []);
  const pressFold = useCallback((id: string, at: number) => {
    const { open: opened, setMine: set } = now.current;
    set({ openFolds: opened.includes(id) ? opened.filter((one) => one !== id) : [...opened, id] });
    setPlaces((before) => ({ ...before, at: { ...before.at, [id]: at } }));
  }, []);

  const newest = shown.at(-1)?.id ?? 0;
  const last = lines.at(-1);
  const tools = useRef<StreamTools>(null);
  const [asked, setAsked] = useState<Asked | null>(null);
  const ids = useMemo(
    () =>
      chip === "all"
        ? rows.flatMap((row) =>
            row.is === "line"
              ? [row.read.id]
              : open.includes(row.id)
                ? row.lines.map(({ id }) => id).toReversed()
                : [],
          )
        : lines.map(({ id }) => id),
    [chip, rows, open, lines],
  );
  const { stop, setAt, onKeyDown } = useRowKeys(ids);

  // What was looked at is known again when this chat is opened the next time.
  useEffect(
    () => () => {
      const { chip: on, mine: own, setMine: set, shown: all } = now.current;
      set({ looked: { ...own.looked, [on]: all.at(-1)?.id ?? 0 } });
    },
    [],
  );
  const choose = (next: string) => {
    setMine({ chip: next, looked: { ...mine.looked, [chip]: newest, [next]: newest } });
    setAt(null);
  };
  /** The line that's shown among all the others once they're there. */
  const around = useRef<number | null>(null);
  const showAround = useCallback(
    (id: number) => {
      around.current = id;
      const { chip: on, mine: own, setMine: set, until: load, shown: all } = now.current;
      const until = all.at(-1)?.id ?? 0;
      // A line that was found further back isn't among those the app has yet.
      load(id);
      set({ chip: "all", looked: { ...own.looked, [on]: until, all: until } });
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

  const fresh = useCallback((id: number) => lines.filter((one) => one.id > id).length, [lines]);
  const press = useCallback(
    (read: Read) => {
      setAt(read.id);
      setAsked({ is: "line", read });
    },
    [setAt],
  );
  const toJob = useCallback(() => setRoom("job"), [setRoom]);
  const line = (read: Read) => {
    const kind = kindOf(read);
    return (
      <KindRow
        key={read.id}
        read={read}
        kind={kind}
        bot={bot.name}
        isStop={read.id === stop}
        onPress={press}
        onReach={setAt}
        onAround={chip === "all" ? null : showAround}
        onJob={kind?.id === "payment" && read.writer === "nobody" ? toJob : null}
      />
    );
  };
  const what = chosen.kind === null ? "said to the bot" : `of the kind “${chosen.name}”`;
  return (
    <ChatBox came={reads.length}>
      <KindChips
        chips={chips}
        chosen={chip}
        newIn={(one) => {
          const since = mine.looked[one] ?? world.chat?.lookedAt ?? 0;
          return one === "all"
            ? 0
            : shown.filter((read) => read.id > since && isUnder(one, read)).length;
        }}
        onChoose={choose}
      />
      {mine.knowsNameless ? null : (
        <p
          data-name="filled-means"
          className="mb-1.5 flex min-h-7 items-center gap-1.5 text-note text-muted-foreground"
        >
          <span className="flex min-w-0 flex-1 flex-wrap items-center gap-x-1.5 gap-y-0.5">
            <KindChip kind={SAMPLE} filled means={false} />
            the line looks exactly like the server's own message.
            <KindChip kind={SAMPLE} filled={false} means={false} />a player could have written it.
          </span>
          <Button
            data-name="filled-means-close"
            variant="ghost"
            size="icon-sm"
            aria-label="Got it, don't say this again"
            onClick={() => setMine({ knowsNameless: true })}
          >
            <XIcon aria-hidden />
          </Button>
        </p>
      )}
      <Stream
        key={chip}
        label={chip === "all" ? `Chat of ${bot.name}` : `${chosen.name}, chat of ${bot.name}`}
        last={last?.id ?? 0}
        isOwn={last?.by === world.me}
        fresh={fresh}
        onKeyDown={onKeyDown}
        head={
          chip === "all" ? (
            <EarlierRow bot={bot} />
          ) : (
            <FurtherRow bot={bot} what={what} many={lines.length} looked={looked} look={look} />
          )
        }
        onTop={chip === "all" ? more : undefined}
        onStill={onStill}
        isStop={ids.length === 0}
        tools={tools}
        className="flex-1"
      >
        {chip !== "all" ? (
          lines.length === 0 ? (
            <li className="text-console-muted">
              {chip === "bot"
                ? "Nobody said anything to the bot in these lines."
                : `No line of the kind “${chosen.name}” among these.`}
            </li>
          ) : (
            lines.map((read, nth) => [
              <DayRow key={`day-${read.id}`} at={read.at} before={lines[nth - 1]?.at ?? null} />,
              line(read),
            ])
          )
        ) : (
          rows.map((row, nth) => {
            if (row.is === "line") {
              return [
                <DayRow
                  key={`day-${row.read.id}`}
                  at={row.read.at}
                  before={lineOver(rows, nth)?.at ?? null}
                />,
                line(row.read),
              ];
            }
            const kind = kinds.find(({ id }) => id === row.id);
            return row.is !== "fold" || kind === undefined ? null : (
              <KindFold
                key={`fold-${row.id}`}
                row={row}
                kind={kind}
                isOpen={open.includes(row.id)}
                onPress={pressFold}
              >
                {row.lines.toReversed().map(line)}
              </KindFold>
            );
          })
        )}
      </Stream>
      <ChatFoot bot={bot} paused={paused}>
        <Button
          data-name="kinds-of-line"
          variant="outline"
          onClick={() => setAsked({ is: "list" })}
        >
          Kinds of line
        </Button>
      </ChatFoot>
      {asked === null ? null : asked.is === "list" ? (
        <KindsList
          bot={bot}
          reads={reads}
          onKind={(id) => setAsked({ is: "kind", id })}
          onClose={() => setAsked(null)}
        />
      ) : (
        <KindSheet
          key={asked.is === "line" ? `line-${asked.read.id}` : `kind-${asked.id}`}
          bot={bot}
          read={asked.is === "line" ? asked.read : null}
          {...(asked.is === "kind" ? { kindId: asked.id } : {})}
          reads={reads}
          onClose={() => setAsked(asked.is === "kind" ? { is: "list" } : null)}
        />
      )}
    </ChatBox>
  );
}
