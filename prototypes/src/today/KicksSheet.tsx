// The messages by which bots know that somebody else joined with their account: the game's own and those that come
// with afkfleet stand there, an admin adds the server's. What's added or taken away counts at once.
import { LockIcon, TriangleAlertIcon } from "lucide-react";
import { useId, useState } from "react";
import { INPUT } from "../d3/shared/fields";
import { Help } from "../shared/Help";
import { Sheet } from "../shared/Sheet";
import { Block } from "../shared/screens/Block";
import { Button, cx, Rows } from "../shared/ui";
import type { Bot } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { readNow, setNow, useNow } from "./now";
import { KNOWN_KICK, MOST_KICKS, SHIPPED_KICKS } from "./servers";

const MOST_LETTERS = 1024;
const KICKED = /^was kicked: “(.+)”$/;

export function KicksSheet({
  server,
  bots,
  onClose,
}: {
  server: string;
  bots: readonly Bot[];
  onClose: () => void;
}) {
  const { world, act } = useWorld();
  const { kicks, clash } = useNow();
  const field = useId();
  const [typed, setTyped] = useState("");
  const [isLate, setLate] = useState(false);
  const own = kicks[server] ?? [];
  const shipped = [KNOWN_KICK, ...(SHIPPED_KICKS[server] ?? [])];
  const text = typed.trim();
  const isKnown = [...shipped, ...own].includes(text);
  const names = new Set(bots.map(({ name }) => name));
  const latest = [
    ...new Set(
      world.events
        .filter(({ bot }) => bot !== null && names.has(bot))
        .flatMap(({ phrase }) => KICKED.exec(phrase)?.[1] ?? []),
    ),
  ]
    .filter((one) => ![...shipped, ...own].includes(one))
    .slice(0, 3);
  /** Somebody else was faster: theirs comes first, and what's typed here stays. */
  const save = (next: readonly string[], phrase: string): boolean => {
    if (clash) {
      setNow({
        clash: false,
        kicks: { ...readNow().kicks, [server]: [...own, "Your account is used elsewhere"] },
      });
      setLate(true);
      return false;
    }
    setNow({ kicks: { ...readNow().kicks, [server]: next } });
    act({ type: "said-so", kind: "server", phrase });
    setLate(false);
    return true;
  };
  return (
    <Sheet name="kicks-sheet" title="When somebody else joins" wide onClose={onClose}>
      <p>
        If {server} throws a bot out with one of these messages, somebody joined with its account.
        The bot then steps aside and waits, instead of throwing that person out.
      </p>
      {isLate ? (
        <p role="alert" data-name="was-late" className="flex items-start gap-2 surface-alert">
          <TriangleAlertIcon aria-hidden className="mt-0.5 size-4 shrink-0 text-warning" />
          sam changed these a moment ago, so yours isn't saved yet. Here they are as they are now:
          look, then press again.
        </p>
      ) : null}
      <Rows>
        {shipped.map((one) => (
          <li key={one} className="flex min-h-11 items-center gap-3 px-3 py-2">
            <span className="min-w-0 flex-1 font-mono text-note wrap-anywhere">{one}</span>
            <span className="flex items-center gap-1 text-note text-muted-foreground">
              <LockIcon aria-hidden className="size-3.5" />
              {one === KNOWN_KICK ? "Minecraft's own" : "Comes with afkfleet"}
            </span>
          </li>
        ))}
        {own
          .filter((one) => !shipped.includes(one))
          .map((one) => (
            <li
              key={one}
              data-name="kick-row"
              data-key={one}
              className="flex min-h-11 items-center gap-3 px-3 py-2"
            >
              <span className="min-w-0 flex-1 font-mono text-note wrap-anywhere whitespace-pre-line">
                {one}
              </span>
              <Button
                data-name="remove-kick"
                variant="outline"
                size="sm"
                aria-label={`Remove “${one}”`}
                onClick={() =>
                  save(
                    own.filter((other) => other !== one),
                    `removed a message of ${server}'s that somebody else joined`,
                  )
                }
              >
                Remove
              </Button>
            </li>
          ))}
      </Rows>
      <Block
        name="add-kick"
        title="Add one of its messages"
        aside={
          <Help about="Its messages">
            <p>
              Copy it from the bot's page: what stands behind “Kicked”. It has to be the same letter
              by letter, line breaks too.
            </p>
            <p>At most {MOST_KICKS} for a server.</p>
          </Help>
        }
      >
        {latest.length === 0 ? null : (
          <div className="flex flex-wrap items-center gap-1.5">
            <span className="text-note text-muted-foreground">It said lately:</span>
            {latest.map((one) => (
              <Button
                key={one}
                data-name="latest-kick"
                variant="outline"
                size="sm"
                onClick={() => setTyped(one)}
              >
                “{one}”
              </Button>
            ))}
          </div>
        )}
        <label htmlFor={field} className="sr-only">
          The message
        </label>
        <textarea
          id={field}
          data-name="kick-field"
          rows={2}
          maxLength={MOST_LETTERS}
          spellCheck={false}
          placeholder="You are already connected"
          value={typed}
          onChange={({ currentTarget }) => setTyped(currentTarget.value)}
          className={cx(INPUT, "h-auto py-2 font-mono")}
        />
        <div className="flex flex-wrap items-center gap-3">
          <Button
            data-name="save-kick"
            size="sm"
            disabled={text === "" || isKnown || own.length >= MOST_KICKS}
            onClick={() => {
              if (
                save([...own, text], `added a message of ${server}'s that somebody else joined`)
              ) {
                setTyped("");
              }
            }}
          >
            Add it
          </Button>
          <span className="text-note text-muted-foreground">
            {isKnown && text !== ""
              ? "It's there already."
              : own.length >= MOST_KICKS
                ? `${MOST_KICKS} are there, more don't fit.`
                : ""}
          </span>
        </div>
      </Block>
    </Sheet>
  );
}
