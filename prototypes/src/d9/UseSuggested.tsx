// The one press that takes a command an admin suggests (D9-8): for every bot that goes by the shipped preset
// and that the person holds Manage on, an Admin's on a Member's bot by their role included. What it reaches
// stands on the button, and its bots' names beside it.
import { useManages } from "../frame/rights";
import { useAppWindow } from "../frame/window";
import { plural } from "../shared/format";
import { Button } from "../shared/ui";
import { type Suggestion, suggestedTo } from "../shared/world/suggest";
import type { Bot } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { together } from "./words";

export function UseSuggested({
  bot,
  suggestion: { key, text },
  variant,
  named = true,
}: {
  bot: Bot;
  suggestion: Suggestion;
  variant: "default" | "outline";
  /** Whether the bots' names stand beside the button. */
  named?: boolean;
}) {
  const { world, act } = useWorld();
  const { note } = useAppWindow();
  const manages = useManages();
  const reached = world.bots.filter(
    (one) =>
      one.server === bot.server &&
      manages(one) &&
      suggestedTo(world, one).some((suggestion) => suggestion.key === key),
  );
  const names = reached.map((one) => one.name);
  const isOne = reached.length === 1;
  return (
    <>
      <Button
        data-name="use-suggested"
        variant={variant}
        size="sm"
        onClick={() => {
          act({ type: "take-command", key, bots: names });
          note(
            `${isOne ? together(names) : plural(names.length, "bot")} ${isOne ? "types" : "type"} ${text} from ${isOne ? "its" : "their"} next turn on.`,
          );
        }}
      >
        {isOne ? `Use it on ${together(names)}` : `Use it on my ${names.length} bots`}
      </Button>
      {named && !isOne ? (
        <span data-name="reached-bots" className="text-note text-muted-foreground">
          {together(names)}
        </span>
      ) : null}
    </>
  );
}
