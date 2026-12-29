// Option A, "Marked lines": one stream, as the app has it today. What a line is shows on the line itself: a
// coloured edge, a mark, a badge. The rules are elsewhere, with the server, and one link leads there.
import { useCallback, useMemo } from "react";
import { useChatSwitches } from "../../frame/chat";
import { useShell } from "../../shared/shell";
import { Button } from "../../shared/ui";
import type { Bot } from "../../shared/world/types";
import { useWorld } from "../../shared/world/world";
import { ChatBox, ChatFoot } from "../ChatFoot";
import { EarlierRow, Nameless } from "../Heads";
import { LineRow } from "../Line";
import { useEarlier, usePaused, useReads } from "../reads";
import { Stream } from "../Stream";
import { rulesScreen } from "./screen";

export function MarkedChat({ bot }: { bot: Bot }) {
  const { world } = useWorld();
  const { openServer } = useShell();
  const { palette, highlight } = useChatSwitches();
  const reads = useReads(bot);
  const paused = usePaused(reads);
  const { more } = useEarlier(bot);
  const { shown } = paused;
  const last = shown.at(-1);
  const rows = useMemo(
    () =>
      shown.map((read) => (
        <LineRow key={read.id} read={read} bot={bot.name} palette={palette} highlight={highlight} />
      )),
    [shown, bot.name, palette, highlight],
  );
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
        className="flex-1"
      >
        {rows}
      </Stream>
      <ChatFoot bot={bot} paused={paused}>
        <Button
          data-name="chat-rules"
          variant="outline"
          onClick={() => openServer?.(rulesScreen(bot.server))}
        >
          Chat rules
        </Button>
      </ChatFoot>
    </ChatBox>
  );
}
