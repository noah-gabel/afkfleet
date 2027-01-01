// The line to have the bot say something in the server's chat, for who controls it.
import { SendHorizontalIcon } from "lucide-react";
import { useState } from "react";
import { useControls } from "../../frame/rights";
import { Locked, useLocked } from "../locked";
import { isLost } from "../world/facts";
import type { Bot } from "../world/types";
import { useWorld } from "../world/world";
import { isHere } from "./state";

export function ChatSay({ bot }: { bot: Bot }) {
  const { world, act } = useWorld();
  const controls = useControls()(bot);
  const [text, setText] = useState("");
  const lost = isLost(world);
  const online = isHere(bot) && !lost;
  const locked = useLocked(bot);
  return controls ? (
    <Locked bot={bot} className="contents">
      <form
        className="mt-2 flex gap-2"
        onSubmit={(event) => {
          event.preventDefault();
          const said = text.trim();
          if (said !== "" && bot.state === "online" && !lost) {
            act({ type: "say", bot: bot.name, text: said });
            setText("");
          }
        }}
      >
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
          readOnly={locked !== null}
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
          disabled={!online || (text.trim() === "" && locked === null)}
          className="inline-flex size-8 shrink-0 items-center justify-center rounded-lg bg-primary text-primary-foreground control-size motion-fade hover:bg-primary/90 disabled:opacity-50"
        >
          <SendHorizontalIcon aria-hidden className="size-4" />
        </button>
      </form>
    </Locked>
  ) : null;
}
