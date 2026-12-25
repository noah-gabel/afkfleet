// The bar's "Make it happen": every state of a job somebody should see without waiting for chance, for the
// bot whose page is open, and in D9 what happens to a server, whatever is open. What can't happen now says
// why instead of doing nothing. Each of them is undone by Start over, and the ones that last have their own
// way back here.
import { ChevronDownIcon, ZapIcon } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { cannotMake, type Made } from "../shared/world/make";
import { cannotMakeToServer, type MadeToServer } from "../shared/world/makeServer";
import { useWorld } from "../shared/world/world";
import { BarButton } from "./BarButton";

const ALL: readonly { what: Made; label: string }[] = [
  { what: "no-sale", label: "No sale for 5 minutes" },
  { what: "sells-again", label: "It sells again" },
  { what: "off", label: "Move it off its spot" },
  { what: "back", label: "Put it back" },
  { what: "lobby", label: "The server restarts: into the lobby and back" },
  { what: "fault", label: "A fault in its job" },
  { what: "no-answer", label: "The server doesn't answer a payout" },
  { what: "kick", label: "A kick" },
  { what: "stop-over", label: "Stop it over a due payout" },
];

const TO_SERVERS: readonly { what: MadeToServer; label: string }[] = [
  { what: "rename", label: "HugoSMP renames its sell menu" },
  { what: "rename-command", label: "HugoSMP renames its sell command" },
  { what: "suggest-command", label: "Another admin suggests that command" },
  { what: "unsuggest-command", label: "Another admin takes that suggestion back" },
  { what: "fixed", label: "Another admin puts the HugoSMP preset right" },
  { what: "version", label: "A new release, with a new HugoSMP preset" },
  { what: "version-asks", label: "A new release that also has a corrected or suggested value" },
  { what: "payout-answer", label: "HugoSMP confirms a payout in other words" },
  { what: "payout-chat", label: "After a payout only a player writes something" },
  { what: "suggest-reply", label: "Somebody else suggests a payout's answer to you" },
  { what: "payout-first", label: "A payout runs when the next menu is opened" },
  { what: "owner", label: "The owner of a shared preset changes it" },
  { what: "owner-deletes", label: "The owner of a shared preset deletes it" },
  { what: "private", label: "sam puts a private preset on Miner_2" },
];

export function MakeItHappen({
  servers,
}: {
  /** D9: a server can change too. */
  servers: boolean;
}) {
  const { world, act } = useWorld();
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLSpanElement>(null);
  const bot = world.open;
  useEffect(() => {
    if (!open) {
      return;
    }
    const press = (event: PointerEvent) => {
      if (event.target instanceof Node && box.current?.contains(event.target) === false) {
        setOpen(false);
      }
    };
    // Caught first: the app's own windows close on Escape too.
    const key = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.stopPropagation();
        setOpen(false);
        box.current?.querySelector("button")?.focus();
      }
    };
    window.addEventListener("pointerdown", press, true);
    window.addEventListener("keydown", key, true);
    return () => {
      window.removeEventListener("pointerdown", press, true);
      window.removeEventListener("keydown", key, true);
    };
  }, [open]);
  return (
    <span ref={box} data-slot="make-it-happen" className="relative">
      <BarButton
        title="Something that would take long to wait for, for the bot whose page is open"
        expanded={open}
        onClick={() => setOpen(!open)}
      >
        <ZapIcon aria-hidden className="size-3" />
        Make it happen
        <ChevronDownIcon aria-hidden className="size-3" />
      </BarButton>
      {open ? (
        <span className="absolute top-full left-0 z-20 mt-1.5 flex max-h-[calc(100vh-8rem)] w-76 flex-col overflow-y-auto rounded-lg border border-frame-muted bg-frame p-1.5 shadow-lg">
          {servers ? (
            <>
              <span className="px-2 py-1 text-frame-muted">To the servers and the presets</span>
              <Entries
                all={TO_SERVERS}
                why={(what) => cannotMakeToServer(world, what)}
                onMake={(what) => {
                  act({ type: "make-server", what });
                  setOpen(false);
                }}
              />
            </>
          ) : null}
          <span className="px-2 py-1 text-frame-muted">
            {bot !== null
              ? `To ${bot}`
              : servers
                ? "More, for a bot whose page is open."
                : "Open a bot's page first."}
          </span>
          {bot === null ? null : (
            <Entries
              all={ALL}
              why={(what) => cannotMake(world, what, bot)}
              onMake={(what) => {
                act({ type: "make", what, bot });
                setOpen(false);
              }}
            />
          )}
        </span>
      ) : null}
    </span>
  );
}

/** What can be made to happen, each with why it can't now. */
function Entries<T extends string>({
  all,
  why,
  onMake,
}: {
  all: readonly { what: T; label: string }[];
  /** Null if it can. */
  why: (what: T) => string | null;
  onMake: (what: T) => void;
}) {
  return (
    <ul className="flex flex-col">
      {all.map(({ what, label }) => {
        const reason = why(what);
        return (
          <li key={what}>
            <button
              type="button"
              disabled={reason !== null}
              onClick={() => onMake(what)}
              className="flex w-full flex-col rounded-md px-2 py-1 text-left font-semibold enabled:hover:bg-frame-accent disabled:font-normal disabled:text-frame-muted"
            >
              {label}
              {reason === null ? null : <span>{reason}</span>}
            </button>
          </li>
        );
      })}
    </ul>
  );
}
