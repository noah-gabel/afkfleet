// The one thing that's wrong with a bot, in plain words, with the way to fix it where there is one.
import { TriangleAlertIcon } from "lucide-react";
import { useState } from "react";
import { useManages } from "../../frame/rights";
import { ChangeServer } from "../../today/ChangeServer";
import { HITCHES } from "../../today/hitch";
import { useActivity } from "../activity";
import { SignInAgain } from "../screens/SignInAgain";
import { useShell } from "../shell";
import { Button } from "../ui";
import { serverNameOf } from "../world/jobs";
import { serverFor } from "../world/known";
import { misfitWords } from "../world/presets";
import { fixerOf } from "../world/servers";
import { type Suggestion, suggestedTo } from "../world/suggest";
import { jobDoing } from "../world/turns";
import type { Bot, World } from "../world/types";
import { useWorld } from "../world/world";

/** Whether `bot`'s account must be signed in again. */
function needsSignIn(bot: Bot, world: World): boolean {
  return world.accounts.some((account) => account.name === bot.name && account.state === "sign-in");
}

/** What's wrong with `bot` itself, or was the last time; null if there's nothing. */
function problemOf(bot: Bot, world: World): string | null {
  if (needsSignIn(bot, world)) {
    return "Its Microsoft sign-in has ended. It stays online, but can't come back after a restart.";
  }
  return bot.problem;
}

/** What the job of `bot` waits for, since its server isn't as its preset says; null while it doesn't. */
export function heldWords(bot: Bot, world: World): string | null {
  const held = bot.turns?.held;
  const server = serverFor(world, bot);
  return held == null || server === null ? null : misfitWords(held.misfit, server.name);
}

/** What an admin suggests in the place of a command that `bot` types now. */
export const suggestionWords = ({ text, now }: Suggestion): string =>
  `An admin suggests ${text} in place of ${now}.`;

/** The suggested command that would let the job of `bot` go on; null while there's none. */
export function heldSuggestion(bot: Bot, world: World): Suggestion | null {
  const key = bot.turns?.held?.misfit.key;
  return suggestedTo(world, bot).find((one) => one.key === key) ?? null;
}

/** Who can put that right, in a short sentence. */
export function whoFixes(bot: Bot, world: World): string {
  const held = bot.turns?.held;
  if (held == null) {
    return "";
  }
  const suggestion = heldSuggestion(bot, world);
  if (suggestion !== null) {
    return suggestionWords(suggestion);
  }
  const fixer = fixerOf(world, bot, held.misfit.key);
  switch (fixer.who) {
    case "me":
      return "You can put that right.";
    case "admin":
      return "An admin can put that right for everyone.";
    case "suggests":
      return fixer.me
        ? "You can suggest another command."
        : "An admin can suggest another command.";
    case "owner":
      return `${fixer.name} can put that right.`;
    case "gone":
      return `${fixer.name} deleted this preset. It needs another one, or a copy.`;
    case "none":
      return "Someone with Manage can put one on it.";
  }
}

/** That the job of `bot` broke, in one sentence, and what to do about it. */
export function faultWords(bot: Bot, world: World): string {
  const { turns } = bot;
  const { persona } = world;
  const what = turns === null ? "The job" : jobDoing(turns.plan);
  return `${what} stopped because of a fault in the job. ${
    persona === "admin" ? "Its error ID leads to the reason." : "Tell an admin."
  }`;
}

/** What's wrong with `bot`'s job that only its person can put right; null if there's nothing. */
function jobProblem(bot: Bot, world: World): string | null {
  const { turns } = bot;
  if (turns === null || bot.state !== "online") {
    return null;
  }
  if (turns.fault !== null) {
    return faultWords(bot, world);
  }
  const held = heldWords(bot, world);
  if (held !== null) {
    return `${held} The job waits. ${whoFixes(bot, world)}`;
  }
  // Only who may say something to it is told; for the others the bot just goes on.
  return turns.unsure !== null && !turns.unsure.left
    ? `It paid out, but ${
        turns.unsure.from === null
          ? "the server's answer wasn't one its preset knows"
          : "no answer from the server was found"
      }. It won't pay again until somebody says so.`
    : (turns.needs?.text ?? null);
}

/** What's wrong with `bot`'s account or its way online, and still open. */
export function accountProblem(bot: Bot, world: World): string | null {
  return bot.hitch !== undefined
    ? HITCHES[bot.hitch].words(bot)
    : bot.state === "refused"
      ? "An admin refused its account."
      : needsSignIn(bot, world) || bot.state === "waiting"
        ? problemOf(bot, world)
        : null;
}

/** Why a Bedrock bot, or its job, stays stopped until its person does something. Its page says more. */
function endedProblem(bot: Bot, world: World): string | null {
  const how = world.bedrock?.ended[bot.name]?.how;
  return how === "kick"
    ? `${serverNameOf(bot)} sent it away, in words afkfleet doesn't know. It stays stopped until you start it.`
    : how === "logged-in"
      ? "Somebody is playing on its account. It tries again when you start it."
      : how === "window"
        ? "It waited for a window that a Bedrock bot can't open. Its job is stopped."
        : null;
}

/** What's wrong with `bot` and still open; a problem that's over is only on its page. */
export function openProblem(bot: Bot, world: World): string | null {
  return accountProblem(bot, world) ?? endedProblem(bot, world) ?? jobProblem(bot, world);
}

export function Problem({
  bot,
  boxed = false,
}: {
  bot: Bot;
  /** In a box of its own, not at a card's end. */
  boxed?: boolean;
}) {
  const { world, act } = useWorld();
  const { openPlace } = useShell();
  const { Fix } = useActivity().presets;
  const [signingIn, setSigningIn] = useState(false);
  const [moving, setMoving] = useState(false);
  const manages = useManages()(bot);
  const fix = bot.hitch === undefined ? undefined : HITCHES[bot.hitch].fix;
  // On its page a job's problem stands on the job itself.
  const open = boxed ? accountProblem(bot, world) : openProblem(bot, world);
  const text = open ?? problemOf(bot, world);
  const signIn = needsSignIn(bot, world);
  const urgent = open !== null;
  if (text === null) {
    return null;
  }
  return (
    <div
      data-name="problem"
      data-key="problem"
      className={`flex flex-wrap items-start gap-x-2 gap-y-1.5 ${boxed ? "surface-alert" : "rule-t pt-2.5"}`}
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
      {urgent && !signIn && bot.turns?.held != null ? <Fix bot={bot} variant="outline" /> : null}
      {bot.state === "waiting" && (fix ?? "machine") === "machine" && world.persona === "admin" ? (
        <Button variant="outline" size="sm" onClick={() => openPlace("admin", "machines")}>
          See the machines
        </Button>
      ) : null}
      {fix === "people" && world.persona === "admin" ? (
        <Button variant="outline" size="sm" onClick={() => openPlace("admin", "people")}>
          See the people
        </Button>
      ) : null}
      {fix === "seen" && manages ? (
        <Button
          variant="outline"
          size="sm"
          onClick={() => act({ type: "bot-is", bot: bot.name, change: { hitch: undefined } })}
        >
          Seen
        </Button>
      ) : null}
      {fix === "server" && manages ? (
        <Button variant="outline" size="sm" onClick={() => setMoving(true)}>
          Change its server
        </Button>
      ) : null}
      {moving ? <ChangeServer bot={bot} onClose={() => setMoving(false)} /> : null}
      {signingIn ? <SignInAgain account={bot.name} onClose={() => setSigningIn(false)} /> : null}
    </div>
  );
}
