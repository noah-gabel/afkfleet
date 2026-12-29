// Option C, "Folded stream": the chat is quiet by itself. The app knows what each class means: a reply and a
// payment line stay whole and are marked, an announcement stays whole and is quiet, what's said to the bot is
// counted on the room's name, and the bot's sales and noise are one line each, which opens on a press.
import { useCallback, useState } from "react";
import { useChatSwitches } from "../../frame/chat";
import { Button } from "../../shared/ui";
import type { Bot } from "../../shared/world/types";
import { useWorld } from "../../shared/world/world";
import { ChatBox, ChatFoot } from "../ChatFoot";
import { Fold, Inside, Repeat, useFolds } from "../Folds";
import { EarlierRow, Nameless } from "../Heads";
import { LineRow } from "../Line";
import { ALL_ALLOWED } from "../looks";
import { useSeen } from "../RoomNews";
import { useEarlier, useMine, usePaused, useReads } from "../reads";
import { Stream } from "../Stream";
import { wordsOf } from "./does";
import { KnownRules } from "./KnownRules";

export function FoldedChat({ bot }: { bot: Bot }) {
  const { world } = useWorld();
  const switches = useChatSwitches();
  const reads = useReads(bot);
  const paused = usePaused(reads);
  const { more } = useEarlier(bot);
  const [mine, setMine] = useMine();
  const [isAsking, setAsking] = useState(false);
  const { shown } = paused;
  const last = shown.at(-1);
  const { rows, open, onStill, press, close } = useFolds(shown, { switches, mine, hasSales: true });
  const neverFold = (id: string) => {
    close(id);
    setMine({ unfolded: [...mine.unfolded, id] });
  };
  const onSight = useSeen();
  const fresh = useCallback((id: number) => shown.filter((one) => one.id > id).length, [shown]);
  return (
    <ChatBox came={reads.length}>
      <Nameless />
      <Stream
        label={`Chat of ${bot.name}`}
        last={last?.id ?? 0}
        isOwn={last?.by === world.me}
        fresh={fresh}
        head={<EarlierRow bot={bot} />}
        onTop={more}
        onStill={onStill}
        onSight={onSight}
        className="flex-1"
      >
        {rows.map((row) =>
          row.is === "line" ? (
            <LineRow key={row.read.id} read={row.read} bot={bot.name} {...ALL_ALLOWED} />
          ) : row.is === "repeat" ? (
            <Repeat key={row.id} at={row.at} lines={row.lines} bot={bot.name} />
          ) : (
            <Fold
              key={row.id}
              row={row}
              words={wordsOf(row.id)}
              isOpen={open.includes(row.id)}
              onPress={press}
              onNever={neverFold}
            >
              <Inside lines={row.lines} bot={bot.name} />
            </Fold>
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
