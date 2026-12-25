// What a bot's own screens say where its preset doesn't fit: that the job waits since the server isn't as the
// preset says, that a payout's answer wasn't one it knows, and that it goes by no preset at all. Everybody
// reads the same sentences; only who can do something about it gets the button. The preset's own line is in
// PresetLine.tsx.
import { PlusIcon, TriangleAlertIcon } from "lucide-react";
import { type ReactNode, useState } from "react";
import { whenOf } from "../d3/a/Fault";
import { useControls, useManages } from "../frame/rights";
import { heldSuggestion, heldWords, whoFixes } from "../shared/bot/Problem";
import { amount } from "../shared/format";
import { useComing } from "../shared/motion/useComing";
import { useShell } from "../shared/shell";
import { Button } from "../shared/ui";
import { serverOf } from "../shared/world/jobs";
import { goesBy, isSameRef, knownTo } from "../shared/world/known";
import { answersIn, type DetailKey, type PresetRef } from "../shared/world/presets";
import { fixerOf } from "../shared/world/servers";
import { isDeclined, mayChange, replyOf } from "../shared/world/suggest";
import type { Bot, World } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { CopyOut } from "./CopyOut";
import { offeredTo, PickSheet } from "./PickSheet";
import { OwnCopy } from "./PresetLine";
import { editScreen, newScreen, ownScreen, shippedScreen } from "./screens";
import { UseSuggested } from "./UseSuggested";
import { ofWhom } from "./words";

function Alert({ name, children }: { name: string; children: ReactNode }) {
  return (
    <div data-name={name} role="status" className="flex items-start gap-2 surface-alert">
      <TriangleAlertIcon aria-hidden className="mt-0.5 size-4 shrink-0 text-warning" />
      <div className="flex min-w-0 flex-1 flex-col gap-2">{children}</div>
    </div>
  );
}

/** On its job: the server isn't as its preset says. It waits, and goes on by itself once that fits again. */
export function HeldJob({ bot }: { bot: Bot }) {
  const { world } = useWorld();
  const manages = useManages()(bot);
  const held = bot.turns?.held;
  const words = heldWords(bot, world);
  if (held == null || words === null || bot.state !== "online") {
    return null;
  }
  const fixer = fixerOf(world, bot, held.misfit.key);
  const suggestion = heldSuggestion(bot, world);
  const by = goesBy(world, bot);
  const { name } = serverOf(bot.server);
  const fixes = whoFixes(bot, world);
  return (
    <Alert name="held-job">
      <p>
        <span className="font-semibold">{words}</span>{" "}
        {suggestion !== null
          ? "The job waits."
          : fixer.who === "none"
            ? "The job waits until it has one."
            : "The job waits, and goes on by itself once that's put right."}{" "}
        {fixes}
        {suggestion !== null && !manages
          ? ` ${bot.name} is ${bot.sharedBy}'s, and waits until ${bot.sharedBy} accepts that.`
          : null}
      </p>
      <div className="flex flex-wrap items-center gap-2 empty:hidden">
        {suggestion !== null && manages ? (
          <UseSuggested bot={bot} suggestion={suggestion} variant="default" />
        ) : by.what === "deleted" ? (
          manages ? (
            <OwnCopy bot={bot} by={by} variant="outline" />
          ) : null
        ) : fixer.who === "me" || (fixer.who === "suggests" && fixer.me && suggestion === null) ? (
          <PutItRight bot={bot} variant="default" />
        ) : fixer.who === "none" ? null : (
          <CopyOut
            name="tell-who-fixes"
            label="Copy what to tell them"
            text={`${bot.name} on ${name}: ${words} ${suggestion === null ? "" : `${fixes} `}${whenOf(held.at)}`}
          />
        )}
      </div>
    </Alert>
  );
}

/** Where the value `key` of the preset `ref` is put right. */
const fixScreen = (ref: PresetRef, key: DetailKey): string =>
  "own" in ref ? editScreen(ref.own, key) : shippedScreen(ref.server, key);

/** What puts it right, for who can do that: a suggested command to take, or the way to the value. */
export function PutItRight({ bot, variant }: { bot: Bot; variant: "default" | "outline" }) {
  const { world } = useWorld();
  const { openServer } = useShell();
  const manages = useManages()(bot);
  const key = bot.turns?.held?.misfit.key;
  const suggestion = heldSuggestion(bot, world);
  if (key === undefined) {
    return null;
  }
  if (suggestion !== null) {
    return manages ? (
      <UseSuggested bot={bot} suggestion={suggestion} variant={variant} named={false} />
    ) : null;
  }
  const fixer = fixerOf(world, bot, key);
  const suggests = fixer.who === "suggests" && fixer.me;
  if (fixer.who !== "me" && !suggests) {
    return null;
  }
  const preset = fixer.who === "me" ? fixer.preset : { server: bot.server };
  return (
    <Button
      data-name="put-it-right"
      variant={variant}
      size="sm"
      onClick={() => openServer?.(fixScreen(preset, key))}
    >
      {suggests ? "Suggest another command" : "Put it right"}
    </Button>
  );
}

/** What became of the answer once somebody said that the payout arrived (D9-7). */
interface Told {
  /** Where it's suggested; null where nothing is. */
  reply: { preset: PresetRef; text: string } | null;
  words: string;
}

/** What "It arrived: go on" does with the answer, in one line. */
function toldBy(world: World, bot: Bot): Told {
  const reply = replyOf(world, bot);
  const by = goesBy(world, bot);
  if (reply === null) {
    const words =
      by.what === "deleted"
        ? `Nothing is suggested: ${by.pick.owner} deleted this preset, so nobody can add the answer.`
        : "No answer from the server was found, so nothing is suggested.";
    return { reply, words };
  }
  const fixer = fixerOf(world, bot, "paid");
  if (isDeclined(world, reply)) {
    const who =
      fixer.who === "me" && "own" in reply.preset
        ? "You"
        : fixer.who === "owner"
          ? fixer.name
          : "An admin";
    return {
      reply: null,
      words: `${who} said that this isn't an answer to a payout, so it isn't suggested again.`,
    };
  }
  const words =
    fixer.who === "me"
      ? "This answer is suggested at your preset now: add it there with one click."
      : fixer.who === "owner"
        ? `Suggested to ${fixer.name}, who can add this answer with one click.`
        : "Suggested to the admins: they can add this answer with one click.";
  const isShipped = "server" in reply.preset;
  return {
    reply,
    words:
      fixer.who === "me" && isShipped
        ? "Suggested to the admins, and you're one: add this answer to the preset with one click."
        : words,
  };
}

/** A payout went out, and nobody knows whether it arrived. It's never sent again by itself. */
export function UnsurePayout({ bot }: { bot: Bot }) {
  const { world, act } = useWorld();
  const { openServer } = useShell();
  const manages = useManages()(bot);
  const controls = useControls()(bot);
  /** Said after the press, for as long as the person stays here. */
  const [told, setTold] = useState<Told | null>(null);
  const unsure = bot.turns?.unsure;
  if (unsure == null) {
    return told === null || !manages ? null : <Suggested told={told} />;
  }
  const { name } = serverOf(bot.server);
  const fixer = fixerOf(world, bot, "paid");
  const answered = unsure.from === null;
  // Who was paid, and how much, leaves the bot's page as blanks only (D9-7).
  const blank = replyOf(world, bot)?.text ?? null;
  const isKnown = blank !== null && answersIn(knownTo(world, bot).paid).includes(blank);
  const again = !answered
    ? "Only a line of the server's counts as its answer, so there's nothing to add to the preset."
    : isKnown
      ? "The preset knows this answer now, so the next one goes on by itself."
      : fixer.who === "me"
        ? "The next one stops here too, until the preset knows this answer."
        : fixer.who === "owner"
          ? `The next one stops here too, until ${fixer.name} adds this answer to the preset.`
          : fixer.who === "gone"
            ? `The next one stops here too: ${fixer.name} deleted this preset, so nobody can add this answer.`
            : "The next one stops here too, until an admin adds this answer to the preset.";
  const answer = (arrived: boolean) => {
    setTold(arrived ? toldBy(world, bot) : null);
    act({ type: "payout-answered", bot: bot.name, arrived });
  };
  return (
    <Alert name="unsure-payout">
      <p>
        <span className="font-semibold">
          {answered
            ? "It paid, but the server's answer wasn't one this preset knows."
            : "It paid, but no answer from the server was found."}{" "}
          It won't pay again until {manages ? "you say" : "someone with Manage says"} so.
        </span>{" "}
        {unsure.left ? "It's left stopped. " : ""}The rest of its job goes on.
      </p>
      {manages ? (
        <>
          <p data-name="unsure-said" className="text-note text-muted-foreground">
            {whenOf(unsure.at)}: {amount(unsure.money)} to{" "}
            <span className="font-mono">{unsure.to}</span>.{" "}
            {answered
              ? `${name} said: “${unsure.said}”`
              : `After it there was only a player's chat. ${unsure.from} wrote: “${unsure.said}”`}
          </p>
          <div className="flex flex-wrap items-center gap-2">
            <Button data-name="it-arrived" size="sm" onClick={() => answer(true)}>
              It arrived: go on
            </Button>
            {unsure.left ? null : (
              <Button
                data-name="leave-stopped"
                variant="outline"
                size="sm"
                onClick={() => answer(false)}
              >
                Leave it stopped
              </Button>
            )}
            {!answered || isKnown ? null : fixer.who === "me" ? (
              <Button
                data-name="add-the-answer"
                variant="link"
                size="sm"
                onClick={() => openServer?.(fixScreen(fixer.preset, "paid"))}
              >
                Add this answer to the preset
              </Button>
            ) : blank === null ? null : (
              <CopyOut
                name="tell-who-fixes"
                label="Copy what to tell them"
                text={`${name} answers a payout in other words now: “${blank}”`}
              />
            )}
          </div>
          <p className="text-note text-muted-foreground">{again}</p>
        </>
      ) : controls ? (
        <p className="text-note text-muted-foreground">
          Only someone with Manage sees who was paid, and can say whether it arrived.
        </p>
      ) : null}
    </Alert>
  );
}

/** The one quiet line after "It arrived". It goes once the answer is in the preset. */
function Suggested({ told: { reply, words } }: { told: Told }) {
  const { world } = useWorld();
  const { openServer } = useShell();
  const coming = useComing<HTMLDivElement>();
  const isOpen = world.presets?.replies.some(
    (one) => reply !== null && one.text === reply.text && isSameRef(one.preset, reply.preset),
  );
  if (reply !== null && !isOpen) {
    return null;
  }
  return (
    <div
      ref={coming}
      data-name="suggested-to"
      role="status"
      className="relative flex flex-wrap items-baseline gap-x-3 gap-y-1 text-note text-muted-foreground"
    >
      <p>{words}</p>
      {reply !== null && mayChange(world, reply.preset) ? (
        <Button
          data-name="see-suggested"
          variant="link"
          size="sm"
          className="h-auto px-0!"
          onClick={() =>
            openServer?.(
              "own" in reply.preset
                ? ownScreen(reply.preset.own, "paid")
                : shippedScreen(reply.preset.server, "paid"),
            )
          }
        >
          Show it
        </Button>
      ) : null}
    </div>
  );
}

/** What can be done for a bot that goes by no preset. */
export function NoneYet({ bot }: { bot: Bot }) {
  const { world } = useWorld();
  const { openServer } = useShell();
  const manages = useManages()(bot);
  const [choosing, setChoosing] = useState(false);
  const offered = offeredTo(world, bot);
  const { name } = serverOf(bot.server);
  if (!manages) {
    return <p className="text-muted-foreground">Someone with Manage can put one on {bot.name}.</p>;
  }
  return (
    <div className="flex flex-wrap gap-2">
      {offered.length === 0 ? null : (
        <Button
          data-name="use-a-preset"
          variant="outline"
          size="sm"
          onClick={() => setChoosing(true)}
        >
          Use {offered.length === 1 && offered[0] !== undefined ? ofWhom(world, offered[0]) : "one"}
        </Button>
      )}
      <Button
        data-name="new-preset"
        variant="outline"
        size="sm"
        onClick={() => openServer?.(newScreen(bot.server))}
      >
        <PlusIcon aria-hidden />
        New preset for {name}
      </Button>
      {choosing ? <PickSheet bot={bot} onClose={() => setChoosing(false)} /> : null}
    </div>
  );
}
