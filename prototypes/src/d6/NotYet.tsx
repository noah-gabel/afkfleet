// A bot that can't play yet: it was started and waits for an admin's word, an admin refused its account, or
// nobody has said where it plays and what it does. Its page and its card show that one thing, what to do
// about it, and nothing it hasn't got yet.
import { type ReactNode, useState } from "react";
import { jobInfo } from "../d3/a/declared";
import { SetUpJob } from "../d3/a/SetUpJob";
import { setupOf } from "../d3/shared/useSetup";
import { Confirm } from "../d9/Confirm";
import { useActivity } from "../shared/activity";
import { useShell } from "../shared/shell";
import { Button, Panel } from "../shared/ui";
import { serverNameOf } from "../shared/world/jobs";
import type { Bot, World } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { approversLine } from "./Linking";
import { startsLater } from "./words";

/** The next step's own words. */
export function nextWords({ setup }: World, bot: Bot): string {
  const wants = setup?.wants[bot.name];
  return wants === "job" ? "Give it a job" : wants === "start" ? "Start it" : "Say where it plays";
}

/** On its page, in the place of its job, its status and its inventory. */
export function NotYet({ bot }: { bot: Bot }) {
  const { world, act } = useWorld();
  const { openLink, openSetup } = useShell();
  if (bot.state === "refused") {
    return (
      <Panel name="not-yet" title={`${bot.name} was refused`}>
        <WasRefused
          bot={bot}
          onAgain={() => {
            act({ type: "setup", step: { do: "remove", bot: bot.name } });
            openLink();
          }}
        />
      </Panel>
    );
  }
  if (bot.state === "approval") {
    return (
      <Panel name="not-yet" title="Waiting for an admin">
        <div className="flex flex-col items-start gap-3">
          <p>{startsLater(bot.name)}</p>
          <p>
            Ask {approversLine(world)} to approve it. Then it does {jobOf(bot)} on{" "}
            {serverNameOf(bot)}.
          </p>
          <WaitActions bot={bot} />
        </div>
      </Panel>
    );
  }
  const next = nextWords(world, bot);
  return (
    <Panel name="not-yet" title={next}>
      <div className="flex flex-col items-start gap-3">
        <p>
          {bot.name} is linked.{" "}
          {next === "Give it a job"
            ? "It needs a job, then you can start it."
            : "It needs a server and a job, then you can start it."}
        </p>
        <Button data-name="go-on" onClick={() => openSetup?.(bot.name)}>
          {next}
        </Button>
      </div>
    </Panel>
  );
}

const jobOf = (bot: Bot): string => jobInfo(setupOf(bot, "a").job).name;

/** While it waits: another job, which leaves its start as it is, and the way out. */
function WaitActions({ bot }: { bot: Bot }) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <Removing bot={bot}>
        <Button data-name="change-waiting" variant="outline" onClick={() => setOpen(true)}>
          Change what it does
        </Button>
      </Removing>
      {open ? <SetUpJob bot={bot} edit={false} onClose={() => setOpen(false)} /> : null}
    </>
  );
}

/** What an admin's no means, and the two ways on. */
export function WasRefused({ bot, onAgain }: { bot: Bot; onAgain: () => void }) {
  const { world } = useWorld();
  const by = world.setup?.refusedBy[bot.name] ?? "An admin";
  return (
    <div data-name="was-refused" className="flex flex-col items-start gap-3">
      <p>
        {by} didn't approve this account, so {bot.name} can't start. The server doesn't keep its
        sign-in.
      </p>
      <p>
        Ask {by} why. If it was a mistake, add the account again: {by} can approve it then.
      </p>
      <Removing bot={bot}>
        <Button data-name="add-again" onClick={onAgain}>
          Add it again
        </Button>
      </Removing>
    </div>
  );
}

/** What stands first, with "Remove" beside it, which is asked about under both. */
function Removing({ bot, children }: { bot: Bot; children: ReactNode }) {
  const { act } = useWorld();
  const [sure, setSure] = useState(false);
  return (
    <>
      <div className="flex flex-wrap gap-2">
        {children}
        <Button
          data-name="remove-bot"
          variant="outline"
          aria-expanded={sure}
          onClick={() => setSure(!sure)}
        >
          Remove {bot.name}
        </Button>
      </div>
      {sure ? (
        <Confirm
          name="remove-bot-confirm"
          yes="Remove it"
          onYes={() => act({ type: "setup", step: { do: "remove", bot: bot.name } })}
          onNo={() => setSure(false)}
        >
          {bot.name} goes from your bots and your accounts.
        </Confirm>
      ) : null}
    </>
  );
}

/** The same on its card. */
export function Next({ bot }: { bot: Bot }) {
  const { world } = useWorld();
  const { openBot, openSetup } = useShell();
  const leads = useActivity()?.setup?.opensHome(world) === true;
  if (bot.state === "approval") {
    return <p className="mt-auto text-muted-foreground">It starts by itself once it's approved.</p>;
  }
  const isRefused = bot.state === "refused";
  const next = isRefused ? "What to do" : nextWords(world, bot);
  return (
    <Button
      data-name={isRefused ? "see-refused" : "go-on"}
      size="sm"
      // Something over the cards leads on already: one button in the accent is enough.
      variant={leads ? "outline" : "default"}
      className="relative mt-auto self-start"
      aria-label={`${next}: ${bot.name}`}
      onClick={() => (isRefused ? openBot(bot.name) : openSetup?.(bot.name))}
    >
      {next}
    </Button>
  );
}
