// On a bot's page, the preset it goes by: its name, and the way to another one. What became of it stands
// under it, for who can do something about it: a command an admin suggests, a newer version that was left
// aside, or that its owner deleted it. A question comes once; after that there's only a quiet hint.
import { ChevronRightIcon } from "lucide-react";
import { type ReactNode, useState } from "react";
import { useManages } from "../frame/rights";
import { useAppWindow } from "../frame/window";
import { suggestionWords } from "../shared/bot/Problem";
import { Moves } from "../shared/motion/Moves";
import { useComing } from "../shared/motion/useComing";
import { Sheet } from "../shared/Sheet";
import { useShell } from "../shared/shell";
import { Button, Panel } from "../shared/ui";
import { isLost } from "../shared/world/facts";
import { serverNameOf } from "../shared/world/jobs";
import { type GoesBy, goesBy } from "../shared/world/known";
import { copyName, newsFor } from "../shared/world/servers";
import { type LeftCommand, leftCommands, suggestedTo } from "../shared/world/suggest";
import type { Bot, World } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { Confirm } from "./Confirm";
import { Differences } from "./Differences";
import { ONLY_THE_NAME, useSeesInside } from "./inside";
import { PickSheet } from "./PickSheet";
import { ownScreen, shippedScreen } from "./screens";
import { UseSuggested } from "./UseSuggested";

/** What stands on the line, and the screen it leads to; null where there's nothing to read. */
function lineFor(
  world: World,
  bot: Bot,
  by: GoesBy,
  { sees, hinted }: { sees: boolean; hinted: boolean },
): { text: string; screen: string | null } {
  const name = serverNameOf(bot);
  switch (by.what) {
    case "none":
      return { text: "Preset: none", screen: null };
    case "shipped":
      return { text: `Preset: ${name} (shipped)`, screen: shippedScreen(bot.server) };
    case "deleted":
      return sees
        ? {
            text: `Preset: ${by.pick.name} (deleted by ${by.pick.owner})`,
            screen: ownScreen(by.pick.id),
          }
        : { text: `Preset: ${by.pick.name}`, screen: null };
    case "own": {
      const { preset } = by;
      const older = !hinted && newsFor(world, bot) !== null ? ", an older version" : "";
      const whose = preset.owner === world.me ? "yours" : `by ${preset.owner}`;
      return sees
        ? { text: `Preset: ${preset.name} (${whose}${older})`, screen: ownScreen(preset.id) }
        : { text: `Preset: ${preset.name}`, screen: null };
    }
  }
}

export function PresetLine({ bot }: { bot: Bot }) {
  const { world } = useWorld();
  const { openServer } = useShell();
  const manages = useManages()(bot);
  const sees = useSeesInside()(bot);
  const [open, setOpen] = useState<"pick" | "newer" | null>(null);
  const by = goesBy(world, bot);
  const news = newsFor(world, bot);
  const hinted = manages && news !== null && !news.asks;
  const { text, screen } = lineFor(world, bot, by, { sees, hinted });
  const isAsked = by.what === "deleted" && !by.pick.stays;
  const suggestions = manages ? suggestedTo(world, bot) : [];
  return (
    <div className="flex flex-col gap-1.5">
      <div className="flex flex-wrap items-center gap-x-3 text-note text-muted-foreground">
        {screen === null ? (
          <span data-name="bot-preset">{text}</span>
        ) : (
          <button
            type="button"
            data-name="bot-preset"
            onClick={() => openServer?.(screen)}
            className="flex items-center gap-0.5 rounded-sm text-left underline-offset-4 hover:text-foreground hover:underline"
          >
            {text}
            <ChevronRightIcon aria-hidden className="size-3.5" />
          </button>
        )}
        {hinted ? (
          <button
            type="button"
            data-name="newer-version"
            onClick={() => setOpen("newer")}
            className="rounded-sm underline underline-offset-4 hover:text-foreground"
          >
            There's a newer version
          </button>
        ) : null}
        {manages && !isAsked ? (
          <Button
            data-name="use-another"
            variant="link"
            size="sm"
            className="h-auto px-0!"
            disabled={isLost(world)}
            onClick={() => setOpen("pick")}
          >
            {by.what === "none" ? "Use one" : "Use another"}
          </Button>
        ) : null}
        {manages && by.what === "deleted" && by.pick.stays ? (
          <OwnCopy bot={bot} by={by} variant="link" />
        ) : null}
      </div>
      {sees ? null : (
        <p data-name="only-the-name" className="text-note text-muted-foreground">
          {ONLY_THE_NAME}
        </p>
      )}
      {suggestions.map((suggestion) => (
        <Remark key={suggestion.key} name="suggested-command">
          <p className="font-semibold">{suggestionWords(suggestion)}</p>
          <UseSuggested bot={bot} suggestion={suggestion} variant="outline" />
        </Remark>
      ))}
      {leftCommands(world, bot).map((left) => (
        <Left key={left.key} bot={bot} left={left} manages={manages} />
      ))}
      {manages && by.what === "deleted" && isAsked ? (
        <Deleted bot={bot} by={by} onPick={() => setOpen("pick")} />
      ) : null}
      {open === "pick" ? <PickSheet bot={bot} onClose={() => setOpen(null)} /> : null}
      {open === "newer" ? <NewerVersion bot={bot} onClose={() => setOpen(null)} /> : null}
    </div>
  );
}

/** Something under the line that comes and goes by itself. */
function Remark({ name, children }: { name: string; children: ReactNode }) {
  const coming = useComing<HTMLDivElement>();
  return (
    <div
      ref={coming}
      data-name={name}
      className="relative flex flex-wrap items-center gap-x-3 gap-y-1.5"
    >
      {children}
    </div>
  );
}

/** It types a command whose suggestion an admin took back: it keeps that until somebody goes back. */
function Left({
  bot,
  left: { key, text, ships },
  manages,
}: {
  bot: Bot;
  left: LeftCommand;
  manages: boolean;
}) {
  const { act } = useWorld();
  const { note } = useAppWindow();
  const [asks, setAsks] = useState(false);
  return (
    <Remark name="left-command">
      <p>
        {bot.name} types <span className="font-mono">{text}</span> in place of{" "}
        <span className="font-mono">{ships}</span>. An admin doesn't suggest that any more.
      </p>
      {manages ? (
        <Button
          data-name="leave-command"
          variant="outline"
          size="sm"
          aria-expanded={asks}
          onClick={() => setAsks(!asks)}
        >
          Go back to {ships}
        </Button>
      ) : null}
      {asks ? (
        <Confirm
          name="leave-asks"
          yes={`Go back to ${ships}`}
          onNo={() => setAsks(false)}
          onYes={() => {
            act({ type: "leave-command", key, bot: bot.name });
            note(`${bot.name} types ${ships} again from its next turn on.`);
          }}
        >
          From its next turn on {bot.name} types what the preset says. {text} isn't offered to it
          any more.
        </Confirm>
      ) : null}
    </Remark>
  );
}

/** Its owner deleted the preset. The bot keeps the version it has, and there are three ways on. */
function Deleted({
  bot,
  by,
  onPick,
}: {
  bot: Bot;
  by: Extract<GoesBy, { what: "deleted" }>;
  onPick: () => void;
}) {
  const { act } = useWorld();
  return (
    <Remark name="preset-deleted">
      <p className="w-full">
        <span className="font-semibold">{by.pick.owner} deleted this preset.</span> {bot.name} keeps
        the version it has, but nobody can put anything right in it any more.
      </p>
      <Button
        data-name="keep-deleted"
        variant="outline"
        size="sm"
        onClick={() => act({ type: "keep-deleted", bot: bot.name })}
      >
        Keep it
      </Button>
      <Button data-name="pick-another" variant="outline" size="sm" onClick={onPick}>
        Pick another
      </Button>
      <OwnCopy bot={bot} by={by} variant="outline" />
    </Remark>
  );
}

/** Makes what the bot keeps of a deleted preset the person's own, on this bot at once. */
export function OwnCopy({
  bot,
  by,
  variant,
}: {
  bot: Bot;
  by: Extract<GoesBy, { what: "deleted" }>;
  variant: "outline" | "link";
}) {
  const { act } = useWorld();
  const { note } = useAppWindow();
  return (
    <Button
      data-name="own-deleted"
      variant={variant}
      size="sm"
      {...(variant === "link" ? { className: "h-auto px-0!" } : {})}
      onClick={() => {
        act({ type: "own-deleted", bot: bot.name, id: `own-${Date.now()}` });
        note(`“${copyName(by.pick.name)}” is yours now, and ${bot.name} goes by it.`);
      }}
    >
      Make it my own copy
    </Button>
  );
}

/** What the owner of the bot's preset changed, each value as the bot has it and as it's now. */
function WhatChanged({ news }: { news: NonNullable<ReturnType<typeof newsFor>> }) {
  return (
    <Moves as="ul" className="rule-y">
      {news.keys.map((key) => (
        <li key={key} className="py-2.5">
          <Differences
            of={key}
            one={{ label: "Now", value: news.before[key] }}
            other={{ label: "New", value: news.preset.details[key] }}
          />
        </li>
      ))}
    </Moves>
  );
}

/** The two answers to that. */
function Answers({ bot, onDone }: { bot: Bot; onDone?: () => void }) {
  const { act } = useWorld();
  const { note } = useAppWindow();
  const answer = (takes: boolean) => {
    act({ type: "answer-change", bot: bot.name, takes });
    note(
      takes
        ? `${bot.name} goes by the new version from its next turn on.`
        : `${bot.name} keeps the old version. The newer one stays at its preset's line.`,
    );
    onDone?.();
  };
  return (
    <div className="flex flex-wrap gap-2">
      <Button data-name="accept-change" size="sm" onClick={() => answer(true)}>
        Accept
      </Button>
      <Button data-name="keep-old" variant="outline" size="sm" onClick={() => answer(false)}>
        Keep the old one
      </Button>
    </div>
  );
}

/** The owner of the bot's preset changed it. The bot keeps the old one until someone with Manage accepts. */
export function PresetNews({ bot }: { bot: Bot }) {
  const { world } = useWorld();
  const manages = useManages()(bot);
  const news = newsFor(world, bot);
  if (news === null || !news.asks || !manages) {
    return null;
  }
  return (
    <Panel name="preset-changed" title={`${news.preset.owner}'s preset has changed`}>
      <p className="text-muted-foreground">
        {bot.name} goes by the old version of “{news.preset.name}” until you accept.
      </p>
      <WhatChanged news={news} />
      <Answers bot={bot} />
    </Panel>
  );
}

/** The same once more, whenever somebody asks for it: the old version may stay for good (D9-11). */
function NewerVersion({ bot, onClose }: { bot: Bot; onClose: () => void }) {
  const { world } = useWorld();
  const news = newsFor(world, bot);
  if (news === null) {
    return null;
  }
  return (
    <Sheet
      name="newer-version-sheet"
      title="There's a newer version"
      onClose={onClose}
      footer={<Answers bot={bot} onDone={onClose} />}
    >
      <p>
        {news.preset.owner} changed “{news.preset.name}”. {bot.name} goes by the old version for as
        long as you like.
      </p>
      <WhatChanged news={news} />
    </Sheet>
  );
}
