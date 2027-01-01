// Back to where the bot looks itself.
import { EyeIcon } from "lucide-react";
import type { Hand } from "./hand";
import type { Look } from "./looks";
import { OnView } from "./Stage";

export function LookAhead({ hand }: { hand: Hand<Look> }) {
  return (
    <OnView
      data-name="view-back"
      aria-disabled={!hand.isMoved}
      className="justify-self-start"
      onClick={hand.back}
    >
      <EyeIcon aria-hidden />
      Look ahead again
    </OnView>
  );
}
