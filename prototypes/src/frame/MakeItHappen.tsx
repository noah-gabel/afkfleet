// The bar's "Make it happen": every state of a job somebody should see without waiting for chance, for the
// bot whose page is open. What can't happen to it now says why instead of doing nothing. Each of them is
// undone by Start over, and the ones that last have their own way back here.
import { ChevronDownIcon, ZapIcon } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { cannotMake, type Made } from "../shared/world/make";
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

export function MakeItHappen() {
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
        <span className="absolute top-full left-0 z-20 mt-1.5 flex w-76 flex-col rounded-lg border border-frame-muted bg-frame p-1.5 shadow-lg">
          <span className="px-2 py-1 text-frame-muted">
            {bot === null ? "Open a bot's page first." : `To ${bot}`}
          </span>
          {bot === null ? null : (
            <ul className="flex flex-col">
              {ALL.map(({ what, label }) => {
                const why = cannotMake(world, what, bot);
                return (
                  <li key={what}>
                    <button
                      type="button"
                      disabled={why !== null}
                      onClick={() => {
                        act({ type: "make", what, bot });
                        setOpen(false);
                      }}
                      className="flex w-full flex-col rounded-md px-2 py-1 text-left font-semibold enabled:hover:bg-frame-accent disabled:font-normal disabled:text-frame-muted"
                    >
                      {label}
                      {why === null ? null : <span>{why}</span>}
                    </button>
                  </li>
                );
              })}
            </ul>
          )}
        </span>
      ) : null}
    </span>
  );
}
