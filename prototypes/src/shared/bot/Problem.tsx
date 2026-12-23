// The one thing that's wrong with a bot, in plain words, with the way to fix it where there is one.
import { TriangleAlertIcon } from "lucide-react";
import { useState } from "react";
import { SignInAgain } from "../screens/LinkAccount";
import { useShell } from "../shell";
import { Button } from "../ui";
import type { Bot, World } from "../world/types";
import { useWorld } from "../world/world";

/** Whether `bot`'s account must be signed in again. */
function needsSignIn(bot: Bot, world: World): boolean {
  return world.accounts.some((account) => account.name === bot.name && account.state === "sign-in");
}

/** What's wrong with `bot`, or null. */
function problemOf(bot: Bot, world: World): string | null {
  if (needsSignIn(bot, world)) {
    return "Its Microsoft sign-in has ended. It stays online, but can't come back after a restart.";
  }
  return bot.problem;
}

/** What's wrong with `bot` and still open; a problem that's over is only on its page. */
export function openProblem(bot: Bot, world: World): string | null {
  return needsSignIn(bot, world) || bot.state === "waiting" ? problemOf(bot, world) : null;
}

export function Problem({
  bot,
  boxed = false,
}: {
  bot: Bot;
  /** In a box of its own, not at a card's end. */
  boxed?: boolean;
}) {
  const { world } = useWorld();
  const { openPlace } = useShell();
  const [signingIn, setSigningIn] = useState(false);
  const text = problemOf(bot, world);
  const signIn = needsSignIn(bot, world);
  const urgent = openProblem(bot, world) !== null;
  if (text === null) {
    return null;
  }
  return (
    <div
      data-name="problem"
      className={`flex flex-wrap items-start gap-x-2 gap-y-1.5 ${boxed ? "rounded-lg border border-warning bg-card px-3 py-2" : "border-t pt-2.5"}`}
    >
      <TriangleAlertIcon
        aria-hidden
        className={`mt-0.5 size-4 shrink-0 ${urgent ? "text-warning" : "text-muted-foreground"}`}
      />
      <p className={`min-w-0 flex-1 basis-48 ${urgent ? "" : "text-muted-foreground"}`}>
        <span className="sr-only">Last problem: </span>
        {text}
      </p>
      {signIn ? (
        <Button
          data-name="sign-in-button"
          variant="outline"
          size="sm"
          onClick={() => setSigningIn(true)}
        >
          Sign in again
        </Button>
      ) : null}
      {bot.state === "waiting" && world.persona === "admin" ? (
        <Button variant="outline" size="sm" onClick={() => openPlace("admin", "agents")}>
          See the agents
        </Button>
      ) : null}
      {signingIn ? <SignInAgain account={bot.name} onClose={() => setSigningIn(false)} /> : null}
    </div>
  );
}
