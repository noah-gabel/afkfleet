// What a Bedrock account adds to the decided screens (D8-7): the two cards before Microsoft's code, its own
// sentences in "Add a bot", the choice of a server with what's known of each, "What works here" before the bot
// is added and behind the word "Bedrock" on its page, and what the page says when it stands still.
import {
  CheckIcon,
  ChevronRightIcon,
  CircleHelpIcon,
  ServerCrashIcon,
  TriangleAlertIcon,
  XIcon,
} from "lucide-react";
import { type ComponentProps, useLayoutEffect, useRef, useState } from "react";
import { jobInfo } from "../d3/a/declared";
import { Field, INPUT } from "../d3/shared/fields";
import { wrongAddress } from "../d6/AddBot";
import { SETUP } from "../d6/D6App";
import { VIEW_ACTIVITY } from "../d7/D7App";
import { RulesNote } from "../d9/Account";
import type { Activity, BedrockParts } from "../shared/activity";
import { ServerMark } from "../shared/icons";
import { useComing } from "../shared/motion/useComing";
import { Sheet } from "../shared/Sheet";
import { StepHead } from "../shared/StepHead";
import { Button, cx, EditionMark } from "../shared/ui";
import {
  cannotJoin,
  fitOf,
  jobOfBot,
  ONLY_FOR,
  otherOnline,
  SAME_PLAYER,
  SIGN_JOB,
  WINDOW,
} from "../shared/world/bedrock";
import { KNOWN, knownAt, LANTERN, presetIdOf } from "../shared/world/madeUp";
import type { Bot, Edition } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { type Line, placeOf, triedWords, type Verdict, worksFor } from "./works";

const D6_ADD = SETUP.AddBot;

/** The two cards: the edition is chosen when the account is linked (D8-2), before Microsoft's code. */
function AddBot(props: ComponentProps<typeof D6_ADD>) {
  const { world, act } = useWorld();
  const isMember = world.setup?.role === "Member";
  const isEarly = world.bedrock?.isEarly === true;
  // The early version: a Member's "Add a bot" has no Bedrock card at all (D8-8).
  const hasCards = props.bot === null && !(isEarly && isMember);
  const [chosen, setChosen] = useState(!hasCards);
  // Without the cards it's a Java account, whatever was chosen the last time.
  const isJava = useRef(props.bot === null && !hasCards);
  useLayoutEffect(() => {
    if (isJava.current) {
      isJava.current = false;
      act({ type: "bedrock", step: { do: "linking", edition: "java" } });
    }
  }, [act]);
  const choose = (edition: Edition) => {
    act({ type: "bedrock", step: { do: "linking", edition } });
    setChosen(true);
  };
  if (chosen) {
    return <D6_ADD {...props} />;
  }
  return (
    <Sheet
      name="add-bot-sheet"
      title="Add a bot"
      onClose={props.onClose}
      footer={
        <Button variant="outline" onClick={props.onClose}>
          Cancel
        </Button>
      }
    >
      <StepHead
        title="Which Minecraft does the account play?"
        line="You choose it here, once. The account keeps it."
      />
      <div className="flex flex-col gap-2">
        <button
          type="button"
          data-name="edition-java"
          onClick={() => choose("java")}
          className="flex w-full flex-col gap-0.5 surface-choice p-3 text-left"
        >
          <span className="font-semibold">Java</span>
          <span className="text-note text-muted-foreground">
            Minecraft: Java Edition, on a PC or a Mac
          </span>
        </button>
        <button
          type="button"
          data-name="edition-bedrock"
          onClick={() => choose("bedrock")}
          className="flex w-full flex-col gap-0.5 surface-choice p-3 text-left"
        >
          <span className="font-semibold">Bedrock</span>
          <span className="text-note text-muted-foreground">
            Minecraft on a phone, a console or from the Microsoft Store
          </span>
          {isEarly ? (
            <span data-name="admins-alone" className="text-note text-muted-foreground">
              In this version only the fleet's owner and its admins can link one.
            </span>
          ) : null}
        </button>
      </div>
      <p data-name="both-editions" className="text-muted-foreground">
        A Microsoft account that has both can be linked once as Java and once as Bedrock: that's two
        bots.
      </p>
    </Sheet>
  );
}

/** Under Microsoft's code, for a Bedrock account alone: the user's sentence about servers (T-9). */
function AtCode() {
  const { bedrock } = useWorld().world;
  return bedrock?.linking === "bedrock" ? (
    <p data-name="only-for" className="font-semibold">
      {ONLY_FOR}
    </p>
  ) : null;
}

/** The second edition of one Microsoft account: on some servers the two are one player (D8-1). */
function Signed({ bot }: { bot: Bot }) {
  const { world } = useWorld();
  const other = world.bedrock?.same[bot.name];
  return other !== undefined && world.accounts.some((one) => one.name === other) ? (
    <p data-name="same-player" role="status">
      This is the same Microsoft account as {other}. {SAME_PLAYER}
    </p>
  ) : null;
}

/**
 * Where a Bedrock bot plays. Every server here is made up: the one with a preset that has everything set up,
 * the others the fleet knows, or any other by its address.
 */
function Server({ bot }: { bot: Bot }) {
  const { world, act } = useWorld();
  const [other, setOther] = useState(bot.address !== undefined && bot.address !== LANTERN.address);
  const [typed, setTyped] = useState(bot.address === LANTERN.address ? "" : (bot.address ?? ""));
  const [wrong, setWrong] = useState<string | null>(null);
  const field = useRef<HTMLInputElement>(null);
  const playsAt = (address: string) => {
    act({
      type: "setup",
      step: { do: "plays-on", bot: bot.name, server: "other", address },
    });
    // One whose preset somebody made goes by it: selling needs a preset.
    const known = knownAt(address);
    if (known !== undefined && cannotJoin(known) === null) {
      act({ type: "pick-preset", bot: bot.name, id: presetIdOf(address) });
    }
  };
  const take = () => {
    const address = typed.trim().toLowerCase();
    const known = knownAt(address);
    const problem = wrongAddress(address) ?? (known === undefined ? null : cannotJoin(known));
    setWrong(problem);
    field.current?.focus();
    if (problem === null) {
      playsAt(address);
    }
  };
  return (
    <>
      <StepHead
        key="server"
        title={`Where does ${bot.name} play?`}
        line="Each bot has its own server. You can change it later."
      />
      <div className="flex flex-col gap-2">
        <button
          type="button"
          data-name="plays-on-lantern"
          onClick={() => playsAt(LANTERN.address)}
          className="flex w-full items-center gap-3 surface-choice p-3 text-left"
        >
          <ServerMark id="other" />
          <span className="flex min-w-0 flex-1 flex-col gap-0.5">
            <span className="font-semibold">{LANTERN.name}</span>
            <span className="text-note text-muted-foreground">
              A preset has everything set up for it, and says that Bedrock players can join
            </span>
            <span data-name="tried" className="text-note text-muted-foreground">
              {triedWords(world, { server: "other", address: LANTERN.address })}
            </span>
          </span>
        </button>
        <button
          type="button"
          data-name="plays-elsewhere"
          aria-expanded={other}
          onClick={() => setOther(!other)}
          className="flex w-full items-center gap-3 surface-choice p-3 text-left"
        >
          <ServerMark id="other" />
          <span className="flex min-w-0 flex-1 flex-col gap-0.5">
            <span className="font-semibold">Another server</span>
            <span className="text-note text-muted-foreground">
              One your fleet knows, or any other by its address
            </span>
          </span>
        </button>
      </div>
      <RulesNote />
      {other ? (
        <>
          <ul data-name="known-servers" className="flex flex-col gap-1.5">
            {KNOWN.filter((server) => server !== LANTERN).map((server) => {
              const cannot = cannotJoin(server);
              return (
                <li key={server.address}>
                  <button
                    type="button"
                    data-name="known-server"
                    data-joins={cannot === null}
                    disabled={cannot !== null}
                    onClick={() => playsAt(server.address)}
                    className="flex w-full flex-col gap-0.5 surface-choice px-3 py-2 text-left disabled:opacity-60"
                  >
                    <span>
                      <span className="font-semibold">{server.name}</span>{" "}
                      <span className="font-mono text-note text-muted-foreground">
                        {server.address}
                      </span>
                    </span>
                    <span className="text-note">
                      {cannot === null ? (
                        <span className="text-muted-foreground">
                          Its preset says that Bedrock players can join.{" "}
                          {triedWords(world, { server: "other", address: server.address })}
                        </span>
                      ) : (
                        <>
                          <span className="font-semibold">Not for a Bedrock bot. </span>
                          {cannot}
                        </>
                      )}
                    </span>
                  </button>
                </li>
              );
            })}
          </ul>
          <form
            className="flex flex-col gap-2"
            onSubmit={(event) => {
              event.preventDefault();
              take();
            }}
          >
            <Field
              name="server-address"
              label="Or its address"
              hint="As you type it in Minecraft. A server afkfleet knows nothing about can be chosen: whether a Bedrock bot can join shows at its first start."
              problem={wrong}
            >
              {({ id, describedBy, invalid }) => (
                <input
                  ref={field}
                  id={id}
                  type="text"
                  spellCheck={false}
                  autoComplete="off"
                  placeholder="play.example.com"
                  aria-describedby={describedBy}
                  aria-invalid={invalid}
                  value={typed}
                  onChange={(event) => {
                    setTyped(event.target.value);
                    setWrong(null);
                  }}
                  className={cx(INPUT, "w-full font-mono")}
                />
              )}
            </Field>
            <Button data-name="take-address" onClick={take}>
              Next
            </Button>
          </form>
        </>
      ) : null}
    </>
  );
}

const MARKS: Readonly<Record<Verdict, { Icon: typeof CheckIcon; tone: string; says: string }>> = {
  yes: { Icon: CheckIcon, tone: "text-success", says: "Works" },
  no: { Icon: XIcon, tone: "text-destructive", says: "Doesn't work" },
  open: { Icon: CircleHelpIcon, tone: "text-muted-foreground", says: "To know" },
};

function WorksLine({ line }: { line: Line }) {
  const { Icon, tone, says } = MARKS[line.is];
  return (
    <li data-name="works-line" data-is={line.is} data-line={line.id} className="flex gap-2">
      <Icon aria-label={says} className={cx("mt-0.5 size-4 shrink-0", tone)} />
      <span className="min-w-0">
        <span className="font-semibold">{line.title}. </span>
        {line.words}
      </span>
    </li>
  );
}

/** The list for exactly this bot: it changes when its server or its job does. */
function Works({ bot }: { bot: Bot }) {
  const { world } = useWorld();
  return (
    <section
      data-name="what-works"
      aria-label="What works here"
      className="flex flex-col gap-2 surface-quiet p-3"
    >
      <div>
        <h3 className="font-semibold">What works here</h3>
        <p className="text-note text-muted-foreground">
          What's known for {bot.name} on {placeOf(bot)} with the job {jobInfo(jobOfBot(bot)).name}.
          Nothing here is a promise of the server's.
        </p>
      </div>
      <ul className="flex flex-col gap-1.5 text-note">
        {worksFor(world, bot).map((line) => (
          <WorksLine key={line.id} line={line} />
        ))}
      </ul>
    </section>
  );
}

/** Beside a bot's name: "Java", or "Bedrock", which leads to what works for that bot. */
function EditionOf({ bot }: { bot: Bot }) {
  const [open, setOpen] = useState(false);
  if (bot.edition !== "bedrock") {
    return <EditionMark edition={bot.edition} />;
  }
  return (
    <>
      <button
        type="button"
        data-name="edition-bedrock-mark"
        aria-label="Bedrock: what works for this bot"
        aria-expanded={open}
        onClick={() => setOpen(true)}
        className="badge-box inline-flex h-5 shrink-0 items-center gap-0.5 text-mark whitespace-nowrap text-muted-foreground motion-fade hover:text-foreground"
      >
        Bedrock
        <ChevronRightIcon aria-hidden className="size-3" />
      </button>
      {open ? (
        <Sheet
          name="what-works-sheet"
          title={`${bot.name} is a Bedrock bot`}
          onClose={() => setOpen(false)}
          footer={
            <Button variant="outline" className="flex-1" onClick={() => setOpen(false)}>
              Done
            </Button>
          }
        >
          <Works bot={bot} />
        </Sheet>
      ) : null}
    </>
  );
}

const unfit: BedrockParts["unfit"] = (bot, job) => {
  if (bot.edition !== "bedrock") {
    return null;
  }
  const fit = fitOf(job);
  return fit.is === "works"
    ? null
    : fit.is === "not"
      ? { is: "not", words: fit.needs }
      : { is: "unknown", words: fit.why };
};

/** The most of a server's words that are shown before "Show all of it". */
const WORDS_MOST = 140;

/** A server's own words at a kick: always as the server's, cut, and never in the app's own look. */
function ServerSaid({ bot, words }: { bot: Bot; words: string }) {
  const [whole, setWhole] = useState(false);
  const isLong = words.length > WORDS_MOST;
  return (
    <div
      data-name="server-said"
      className="flex flex-col gap-1 rounded-md border border-dashed p-2"
    >
      <p className="text-note text-muted-foreground">
        {placeOf(bot)} wrote this. afkfleet didn't, and can't check it:
      </p>
      <p data-name="server-words" className="font-mono text-note break-words">
        “{isLong && !whole ? `${words.slice(0, WORDS_MOST)}…` : words}”
      </p>
      {isLong ? (
        <Button
          data-name="show-all-words"
          variant="link"
          size="sm"
          className="self-start px-0!"
          aria-expanded={whole}
          onClick={() => setWhole(!whole)}
        >
          {whole ? "Show less" : "Show all of it"}
        </Button>
      ) : null}
    </div>
  );
}

/** Under the page's head: why a Bedrock bot stands still, and the question before its other edition starts. */
function Notices({ bot }: { bot: Bot }) {
  const { world, act } = useWorld();
  const coming = useComing<HTMLDivElement>();
  const { bedrock } = world;
  if (bedrock === null) {
    return null;
  }
  const start = (
    <Button
      data-name="start-again"
      size="sm"
      className="self-start"
      onClick={() => act({ type: "start", bot: bot.name })}
    >
      Start it again
    </Button>
  );
  if (bedrock.asks === bot.name) {
    const twin = otherOnline(world, bot.name);
    return twin === null ? null : (
      <div
        ref={coming}
        data-name="same-account-ask"
        role="alertdialog"
        aria-label={`Start ${bot.name} anyway?`}
        className="flex flex-col gap-2 surface-alert"
      >
        <p className="flex items-start gap-2">
          <TriangleAlertIcon aria-hidden className="mt-0.5 size-4 shrink-0 text-warning" />
          <span>
            {twin.name} is online on {placeOf(twin)}. There the two may be the same player. Starting{" "}
            {bot.name} can put {twin.name} off, and it then stays stopped.
          </span>
        </p>
        <div className="flex gap-2">
          <Button
            data-name="start-anyway"
            size="sm"
            onClick={() => act({ type: "bedrock", step: { do: "start-anyway", bot: bot.name } })}
          >
            Start it anyway
          </Button>
          <Button
            data-name="leave-it"
            variant="outline"
            size="sm"
            onClick={() => act({ type: "bedrock", step: { do: "leave-it" } })}
          >
            Leave it
          </Button>
        </div>
      </div>
    );
  }
  const ended = bedrock.ended[bot.name];
  if (ended === undefined) {
    return null;
  }
  const Icon = ended.how === "translator" ? ServerCrashIcon : TriangleAlertIcon;
  return (
    <div
      ref={coming}
      data-name="bedrock-notice"
      data-how={ended.how}
      role="status"
      className="flex items-start gap-2 surface-alert"
    >
      <Icon aria-hidden className="mt-0.5 size-4 shrink-0 text-warning" />
      <div className="flex min-w-0 flex-1 flex-col gap-2">
        {ended.how === "kick" ? (
          <>
            <p className="font-semibold">
              {placeOf(bot)} sent {bot.name} away.
            </p>
            <ServerSaid bot={bot} words={ended.words} />
            <p>afkfleet doesn't know these words, so {bot.name} doesn't try again by itself.</p>
            {start}
          </>
        ) : ended.how === "logged-in" ? (
          <>
            <p>
              <span className="font-semibold">Somebody is playing on {bot.name}'s account. </span>
              The bot waits and pushes nobody out. It tries again when you start it.
            </p>
            {start}
          </>
        ) : ended.how === "translator" ? (
          <p>
            <span className="font-semibold">Its machine's Bedrock connection restarted. </span>
            {bot.name} is coming back by itself.
          </p>
        ) : (
          <p>
            <span className="font-semibold">{WINDOW} </span>
            Another job, or another setting of this one, may get there without that window.
          </p>
        )}
      </div>
    </div>
  );
}

const shared = VIEW_ACTIVITY.setup;
const presets = VIEW_ACTIVITY.presets;

/** D8-4: whether the menu keeps its items, at the sell job and nowhere else. */
function Keeps({ bot }: { bot: Bot }) {
  const { world } = useWorld();
  if (bot.edition !== "bedrock" || jobOfBot(bot) !== "sell") {
    return null;
  }
  const line = worksFor(world, bot).find((one) => one.id === "keeps");
  return line === undefined ? null : (
    <p data-name="menu-keeps" className="text-note text-muted-foreground">
      {line.title}: {line.words.charAt(0).toLowerCase()}
      {line.words.slice(1)}
    </p>
  );
}

/** What D8 has in the places of D7's and D6's parts. */
export const BEDROCK_ACTIVITY: Partial<Activity> = {
  bedrock: {
    AtCode,
    Signed,
    Server,
    Works,
    unfit,
    alsoHas: (bot) =>
      bot.edition === "bedrock" && knownAt(bot.address) !== undefined ? [SIGN_JOB] : [],
    Edition: EditionOf,
  },
  ...(shared === undefined
    ? {}
    : {
        setup: {
          ...shared,
          AddBot,
          Game: ({ bot }) => (
            <>
              <shared.Game bot={bot} />
              <Notices bot={bot} />
            </>
          ),
          CardPlay: ({ bot }) => (
            <>
              <shared.CardPlay bot={bot} />
              <Notices bot={bot} />
            </>
          ),
        },
      }),
  ...(presets === undefined
    ? {}
    : {
        presets: {
          ...presets,
          Held: ({ bot }) => (
            <>
              <presets.Held bot={bot} />
              <Keeps bot={bot} />
            </>
          ),
        },
      }),
};
