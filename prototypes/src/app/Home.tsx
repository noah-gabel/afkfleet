// What the overview opens with, over the bots: that a bot isn't shared with the person any more, and the start
// card's next step.
import { TriangleAlertIcon, XIcon } from "lucide-react";
import { StartHome } from "../d6/Welcome";
import { Button } from "../shared/ui";
import { useWorld } from "../shared/world/world";
import { SafetyNews } from "../today/SafetyNews";

export function Home() {
  const { world, act } = useWorld();
  const { view } = world;
  const bot = view?.unshared ?? null;
  const over = view?.over ?? null;
  const isTold = over?.readBy.includes(world.me) === true;
  const played = over?.how === "right" && over.whose === world.me;
  return (
    <>
      {bot === null || isTold ? null : (
        <section
          data-name="not-shared"
          role="status"
          aria-label={`${bot.name} isn't shared with you any more`}
          className="flex items-start gap-2 surface-card pad-card"
        >
          <TriangleAlertIcon aria-hidden className="mt-0.5 size-4 shrink-0 text-warning" />
          <div className="flex min-w-0 flex-1 flex-col gap-0.5">
            {played ? (
              <p className="font-semibold">Your right to play as {bot.name} was taken away.</p>
            ) : null}
            <p>
              {bot.sharedBy ?? "Its owner"} stopped sharing {bot.name} with you.
            </p>
          </div>
          {over === null ? null : (
            <Button
              data-name="read-it"
              variant="ghost"
              size="icon-sm"
              aria-label="Close"
              onClick={() => act({ type: "view", step: { do: "read" } })}
            >
              <XIcon aria-hidden />
            </Button>
          )}
        </section>
      )}
      <SafetyNews />
      <StartHome />
    </>
  );
}
