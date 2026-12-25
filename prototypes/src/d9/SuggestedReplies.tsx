// At a payout's answer, on the screen of a preset and only for whoever may change it: an answer somebody's
// payout got that the preset doesn't know (D9-7). Who was paid and how much are blanks here. The press is the
// check, so the whole sentence stands there, and who suggested it.
import { useState } from "react";
import { whenOf } from "../d3/a/Fault";
import { useAppWindow } from "../frame/window";
import { useComing } from "../shared/motion/useComing";
import { Button } from "../shared/ui";
import type { PresetRef, Reply } from "../shared/world/presets";
import { repliesAt } from "../shared/world/suggest";
import { useWorld } from "../shared/world/world";
import { Confirm } from "./Confirm";
import { Pattern } from "./Value";
import { together } from "./words";

export function SuggestedReplies({ preset }: { preset: PresetRef }) {
  const { world } = useWorld();
  return repliesAt(world, preset).map((one) => <Suggested key={one.text} reply={one} />);
}

function Suggested({ reply: { preset, text, by, at } }: { reply: Reply }) {
  const { world, act } = useWorld();
  const { note } = useAppWindow();
  const coming = useComing<HTMLDivElement>();
  const [asks, setAsks] = useState(false);
  const plain = text.replaceAll("{", "").replaceAll("}", "");
  const names = together(by.map((name) => (name === world.me ? "you" : name)));
  return (
    <div
      ref={coming}
      data-name="suggested-reply"
      className="relative flex w-full flex-wrap items-center gap-x-3 gap-y-1.5 surface-alert"
    >
      <div className="flex min-w-0 flex-1 basis-44 flex-col gap-1">
        <p>
          The server answered a payout: <Pattern of="paid" value={text} />
        </p>
        <p className="text-note text-muted-foreground">
          Suggested by {by.length === 1 ? names : `${by.length} people (${names})`}, {whenOf(at)}.
          Added, it stands beside the answers above: a payout with any of them counts as paid.
        </p>
      </div>
      <div className="flex flex-wrap gap-2">
        <Button
          data-name="add-reply"
          variant="outline"
          size="sm"
          aria-label={`Add it: ${plain}`}
          onClick={() => {
            act({ type: "add-reply", preset, text });
            note("The preset knows this answer too now.");
          }}
        >
          Add it
        </Button>
        <Button
          data-name="decline-reply"
          variant="ghost"
          size="sm"
          aria-label={`Don't add it: ${plain}`}
          aria-expanded={asks}
          onClick={() => setAsks(!asks)}
        >
          Don't add it
        </Button>
      </div>
      {asks ? (
        <Confirm
          name="decline-asks"
          yes="Don't add it"
          onNo={() => setAsks(false)}
          onYes={() => {
            act({ type: "decline-reply", preset, text });
            note("It isn't suggested again. You can still type it in yourself.");
          }}
        >
          A payout that's answered like this goes on stopping until someone says that it arrived.
          Nobody's bot suggests this sentence again.
        </Confirm>
      ) : null}
    </div>
  );
}
