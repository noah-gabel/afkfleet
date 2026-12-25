// A bot that can't play yet: its account waits for an admin, or nobody has said where it plays and what it
// does. Its page and its card show that one thing, and nothing it hasn't got yet.
import { useActivity } from "../shared/activity";
import { useShell } from "../shared/shell";
import { Button, Panel } from "../shared/ui";
import type { Bot } from "../shared/world/types";
import { useWorld } from "../shared/world/world";

/** The next step's own words. */
function useNext(bot: Bot): string {
  const { world } = useWorld();
  return world.setup?.wants[bot.name] === "job" ? "Give it a job" : "Say where it plays";
}

/** On its page, in the place of its job, its status and its inventory. */
export function NotYet({ bot }: { bot: Bot }) {
  const { openSetup } = useShell();
  const next = useNext(bot);
  return bot.state === "approval" ? (
    <Panel name="not-yet" title="Waiting for an admin">
      <p>
        An admin approves {bot.name}'s account before the bot can start. That can take minutes, or a
        day. There's nothing to do for you until then, and you can close afkfleet.
      </p>
    </Panel>
  ) : (
    <Panel name="not-yet" title={next}>
      <div className="flex flex-col items-start gap-3">
        <p>
          {bot.name}'s account is ready.{" "}
          {next === "Give it a job"
            ? "It needs a job, then it can start."
            : "It needs a server and a job, then it can start."}
        </p>
        <Button data-name="go-on" onClick={() => openSetup?.(bot.name)}>
          {next}
        </Button>
      </div>
    </Panel>
  );
}

/** The same on its card. */
export function Next({ bot }: { bot: Bot }) {
  const { world } = useWorld();
  const { openSetup } = useShell();
  const leads = useActivity()?.setup?.opensHome(world) === true;
  const next = useNext(bot);
  return bot.state === "approval" ? (
    <p className="mt-auto text-muted-foreground">It can start once its account is approved.</p>
  ) : (
    <Button
      data-name="go-on"
      size="sm"
      // Something over the cards leads on already: one button in the accent is enough.
      variant={leads ? "outline" : "default"}
      className="relative mt-auto self-start"
      aria-label={`${next}: ${bot.name}`}
      onClick={() => openSetup?.(bot.name)}
    >
      {next}
    </Button>
  );
}
