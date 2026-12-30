// What ends a game from the app's own side: Stop and Restart while somebody plays, and closing or updating the
// app in the middle of the person's own. Each says first what it does, and the answer that changes nothing is
// the one that Escape gives.
import { useEffect, useLayoutEffect, useRef } from "react";
import { createPortal } from "react-dom";
import { Confirm } from "../d9/Confirm";
import { useAppWindow } from "../frame/window";
import { Button } from "../shared/ui";
import type { Bot } from "../shared/world/types";
import { PLAYED } from "../shared/world/viewing";
import { useWorld } from "../shared/world/world";
import { endsGameWords } from "./words";

export function EndsGame({
  bot,
  what = "stop",
  onDone,
}: {
  bot: Bot;
  what?: "stop" | "restart";
  onDone: () => void;
}) {
  const { act } = useWorld();
  return (
    <Confirm
      name="ends-game"
      yes={what === "stop" ? "Stop it" : "Restart it"}
      onYes={() => {
        act({ type: what, bot: bot.name });
        onDone();
      }}
      onNo={onDone}
    >
      {endsGameWords(bot, what)}
    </Confirm>
  );
}

/** The app is about to be closed, or updated, while the person plays: their game goes through it. */
export function Closing() {
  const { world, act } = useWorld();
  const { layer } = useAppWindow();
  const closing = world.view?.closing ?? null;
  return closing === null || layer === null
    ? null
    : createPortal(
        <Asks
          isUpdate={closing === "update"}
          onAnswer={(yes) => act({ type: "view", step: { do: "close", yes } })}
        />,
        layer,
      );
}

function Asks({ isUpdate, onAnswer }: { isUpdate: boolean; onAnswer: (yes: boolean) => void }) {
  const { hold } = useAppWindow();
  const keep = useRef<HTMLButtonElement>(null);
  const answer = useRef(onAnswer);
  answer.current = onAnswer;
  useLayoutEffect(() => hold(), [hold]);
  useEffect(() => {
    keep.current?.focus({ preventScroll: true });
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopPropagation();
        answer.current(false);
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, []);
  return (
    <div className="pointer-events-auto absolute inset-0 z-30 grid place-items-center p-6">
      <div aria-hidden className="absolute inset-0 surface-behind" />
      <div
        role="alertdialog"
        aria-modal
        aria-labelledby="closing-title"
        aria-describedby="closing-means"
        data-name="closing"
        className="relative flex w-full max-w-md flex-col gap-3 surface-float p-4"
      >
        <h2 id="closing-title" className="type-section">
          This ends your game as {PLAYED}.
        </h2>
        <p id="closing-means">
          Your game goes through afkfleet, and afkfleet is about to{" "}
          {isUpdate ? "be updated and to start again" : "close"}. {PLAYED} stays where you leave it.
        </p>
        <div className="flex flex-wrap justify-end gap-2">
          <Button data-name="close-anyway" variant="outline" onClick={() => onAnswer(true)}>
            {isUpdate ? "Update afkfleet" : "Close afkfleet"}
          </Button>
          <Button ref={keep} data-name="keep-playing" onClick={() => onAnswer(false)}>
            Keep playing
          </Button>
        </div>
      </div>
    </div>
  );
}
