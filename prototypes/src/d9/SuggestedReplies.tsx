// At a payout's answer, on the screen of a preset and only for whoever may change it: an answer somebody's
// payout got that the preset doesn't know (D9-7). Who was paid and how much are blanks here. The press is the
// check, so the whole sentence stands there, and who suggested it.
import { whenOf } from "../d3/a/Fault";
import { useAppWindow } from "../frame/window";
import { useComing } from "../shared/motion/useComing";
import { Button } from "../shared/ui";
import type { PresetRef, Reply } from "../shared/world/presets";
import { repliesAt } from "../shared/world/suggest";
import { useWorld } from "../shared/world/world";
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
      <Button
        data-name="add-reply"
        variant="outline"
        size="sm"
        aria-label={`Add it: ${text.replaceAll("{", "").replaceAll("}", "")}`}
        onClick={() => {
          act({ type: "add-reply", preset, text });
          note("The preset knows this answer too now.");
        }}
      >
        Add it
      </Button>
    </div>
  );
}
