// D8: Bedrock accounts, in two options. A, "told once": the edition is chosen, one page says what a Bedrock bot
// can do, and after that it's treated like any other bot; a job it can't do fails when it runs. C, "What works
// here": no such page; each limit stands at the step where it bites, and before the bot is added the app shows
// what works for exactly this account, server and job. Both share everything else (D8-1 to D8-6, T-8, T-9).
// The world here is the topic's own and small: it pretends the linking, the servers and what happens to a bot.
import { CheckIcon, CircleHelpIcon, XIcon } from "lucide-react";
import { type ReactNode, useEffect, useState } from "react";
import { BotHead } from "../shared/icons";
import { Sheet } from "../shared/Sheet";
import { Badge, Button, ChoiceCard, cx, Segmented, StatusLine, type Tone } from "../shared/ui";
import {
  CODE_WARNING,
  type Edition,
  JOBS,
  type JobId,
  jobOf,
  joining,
  KICKS,
  type Line,
  NO_PLAY,
  NO_VIEW,
  NO_XBOX,
  ONLY_FOR,
  SAME_PLAYER,
  SERVERS,
  type ServerId,
  SIGNERS,
  type Signer,
  STOP_FIRST,
  STOP_FIRST_JAVA,
  serverOf,
  TOLD_ONCE,
  type Verdict,
  WORDS_MOST,
  whatWorks,
} from "./facts";

export type BedrockOption = "a" | "c";

type State =
  | "stopped"
  | "online"
  | "refused"
  | "kicked"
  | "waiting"
  | "back-soon"
  | "put-off"
  | "aside";
interface Bot {
  id: number;
  name: string;
  edition: Edition;
  signer: Signer | "berry";
  server: ServerId;
  job: JobId;
  state: State;
  /** What the app says about the state. */
  note: string;
  /** The server's own words of a kick. */
  said: string;
  /** Whether this server's sell menu keeps the items: known after the first sale. */
  keeps: boolean | null;
  /** Its job stopped by itself, with why. */
  jobStopped: string;
}

const bot = (
  id: number,
  name: string,
  edition: Edition,
  signer: Bot["signer"],
  job: JobId,
): Bot => ({
  id,
  name,
  edition,
  signer,
  server: "hugo",
  job,
  state: "online",
  note: "",
  said: "",
  keeps: job === "sell" ? true : null,
  jobStopped: "",
});
const START: readonly Bot[] = [
  bot(1, "BerryBot", "java", "berry", "sell"),
  bot(2, "MossyFox", "java", "own", "afk"),
];

type Step = "edition" | "about" | "code" | "server" | "job" | "works";
interface Adding {
  step: Step;
  edition: Edition | null;
  signer: Signer | null;
  server: ServerId | null;
  job: JobId | null;
}
const NOT_ADDING: Adding = {
  step: "edition",
  edition: null,
  signer: null,
  server: null,
  job: null,
};

type JobsShown = "option" | "dimmed" | "plain" | "hidden";
interface Switches {
  role: "member" | "admin";
  jobs: JobsShown;
  who: "everyone" | "admins";
}

const TONE: Record<State, Tone> = {
  stopped: "neutral",
  online: "success",
  refused: "destructive",
  kicked: "destructive",
  waiting: "warning",
  "back-soon": "info",
  "put-off": "neutral",
  aside: "neutral",
};
const STATE_NAME: Record<State, string> = {
  stopped: "Stopped",
  online: "Online",
  refused: "Didn't join",
  kicked: "Kicked, and stopped",
  waiting: "Waiting",
  "back-soon": "Back in a moment",
  "put-off": "Stopped",
  aside: "Stepped aside",
};

const MARK: Record<Verdict, { Icon: typeof CheckIcon; tone: string; word: string }> = {
  yes: { Icon: CheckIcon, tone: "text-success", word: "Yes" },
  no: { Icon: XIcon, tone: "text-destructive", word: "No" },
  open: { Icon: CircleHelpIcon, tone: "text-muted-foreground", word: "Good to know" },
};

function Lines({ lines }: { lines: readonly Line[] }) {
  return (
    <ul data-name="lines" className="flex flex-col">
      {lines.map(({ id, is, title, words }) => {
        const { Icon, tone, word } = MARK[is];
        return (
          <li
            key={id}
            data-name={`line-${id}`}
            data-is={is}
            className="flex items-start gap-2.5 rule-t py-1.5 text-sm first:border-t-0"
          >
            <Icon aria-hidden className={cx("mt-0.5 size-4 shrink-0", tone)} />
            <span className="min-w-0 flex-1">
              <span className="sr-only">{word}: </span>
              <span className="font-semibold">{title}.</span>{" "}
              <span className="text-muted-foreground">{words}</span>
            </span>
          </li>
        );
      })}
    </ul>
  );
}

function Mark({ edition, onPress }: { edition: Edition; onPress?: () => void }) {
  const name = edition === "bedrock" ? "Bedrock" : "Java";
  return onPress === undefined ? (
    <Badge>{name}</Badge>
  ) : (
    <button
      type="button"
      data-name="edition-mark"
      aria-label={`${name}: what that means for this bot`}
      onClick={onPress}
      className="rounded-full -outline-offset-1 hover:opacity-80"
    >
      <Badge>{name}</Badge>
    </button>
  );
}

function Card({ name, children }: { name: string; children: ReactNode }) {
  return (
    <section data-name={name} className="flex flex-col gap-2 surface-card pad-card">
      {children}
    </section>
  );
}

/** The server's own words: in their own look, cut, and never as afkfleet's sentence. */
function ServerSaid({ server, words }: { server: string; words: string }) {
  const [isWhole, setWhole] = useState(false);
  const isLong = words.length > WORDS_MOST;
  return (
    <div data-name="server-said" className="flex flex-col gap-1">
      <span className="text-note text-muted-foreground">
        {server} wrote this. afkfleet didn't, and can't check it:
      </span>
      <blockquote className="rounded-md border border-input bg-console-bg px-2 py-1.5 font-mono text-xs leading-5 break-words text-console-fg">
        “{isLong && !isWhole ? `${words.slice(0, WORDS_MOST)}…` : words}”
      </blockquote>
      {isLong ? (
        <button
          type="button"
          data-name="said-whole"
          onClick={() => setWhole(!isWhole)}
          className="self-start text-note underline underline-offset-4"
        >
          {isWhole ? "Show less" : "Show all of it"}
        </button>
      ) : null}
    </div>
  );
}

export function D8App({ option }: { option: BedrockOption }) {
  const [bots, setBots] = useState<readonly Bot[]>(START);
  const [open, setOpen] = useState<number | null>(null);
  const [adding, setAdding] = useState<Adding | null>(null);
  const [asking, setAsking] = useState<number | null>(null);
  const [about, setAbout] = useState<number | null>(null);
  const [switches, setSwitches] = useState<Switches>({
    role: "member",
    jobs: "option",
    who: "everyone",
  });
  const [happened, setHappened] = useState("");
  const jobsShown: Exclude<JobsShown, "option"> =
    switches.jobs === "option" ? (option === "c" ? "dimmed" : "plain") : switches.jobs;
  const mayBedrock = switches.who === "everyone" || switches.role === "admin";
  const change = (id: number, next: Partial<Bot>) =>
    setBots((all) => all.map((one) => (one.id === id ? { ...one, ...next } : one)));
  const shown = bots.find(({ id }) => id === open) ?? null;

  // Time moves: a job that meets a window it can't open stops after its wait, the first sale shows whether the
  // menu keeps the items, and a bot whose machine's Bedrock part restarted comes back.
  useEffect(() => {
    const timers = bots.flatMap((one) => {
      const job = jobOf(one.job);
      const server = serverOf(one.server);
      if (one.state === "back-soon") {
        return [setTimeout(() => change(one.id, { state: "online", note: "" }), 6_000)];
      }
      if (one.state !== "online" || one.edition !== "bedrock" || one.jobStopped !== "") {
        return [];
      }
      if (job.needs !== null) {
        return [
          setTimeout(
            () =>
              change(one.id, {
                jobStopped:
                  "It waited for a window that a Bedrock bot can't open. The job is stopped.",
              }),
            3_000,
          ),
        ];
      }
      if (job.id === "sell" && one.keeps === null) {
        const keeps = server.keeps ?? true;
        return [
          setTimeout(
            () =>
              change(one.id, {
                keeps,
                jobStopped: keeps
                  ? ""
                  : `The sell menu here doesn't keep what ${one.name} puts in. It can't sell on ${server.name}.`,
              }),
            4_000,
          ),
        ];
      }
      return [];
    });
    return () => timers.forEach(clearTimeout);
  });

  /** Starts `one`, or says why it doesn't join. `anyway`: the person was warned about the other bot. */
  const start = (one: Bot, anyway = false) => {
    const server = serverOf(one.server);
    const join = joining(server);
    if (one.edition === "bedrock" && join.is === "no") {
      // Refused before it ever joins: no "connecting" in between.
      change(one.id, {
        state: "refused",
        note: `${one.name} didn't join ${server.name}. ${join.words}`,
      });
      return;
    }
    const other = bots.find(
      (two) =>
        two.id !== one.id &&
        two.signer === one.signer &&
        two.server === one.server &&
        two.state === "online",
    );
    if (other !== undefined && !anyway) {
      setAsking(one.id);
      return;
    }
    setAsking(null);
    if (other !== undefined) {
      change(other.id, {
        state: "put-off",
        note: `${server.name} put ${other.name} off when ${one.name} joined: there they're the same player. It stays stopped.`,
      });
    }
    change(one.id, {
      state: "online",
      note: "",
      said: "",
      jobStopped: "",
      keeps: one.job === "sell" ? one.keeps : null,
    });
  };

  const finish = () => {
    if (adding === null || adding.edition === null || adding.signer === null) {
      return;
    }
    const id = Math.max(...bots.map((one) => one.id)) + 1;
    const name = SIGNERS.find((one) => one.id === adding.signer)?.name[adding.edition] ?? "NewBot";
    const made: Bot = {
      ...bot(id, name, adding.edition, adding.signer, adding.job ?? "afk"),
      server: adding.server ?? "hugo",
      state: "stopped",
      keeps: null,
    };
    setBots([...bots, made]);
    setAdding(null);
    setOpen(id);
  };

  return (
    <div data-name="d8" className="flex h-full min-h-0 flex-col">
      <header className="flex shrink-0 items-center gap-2 rule-b px-4 py-2">
        <span className="mr-2 font-semibold">afkfleet</span>
        <Button
          data-name="all-bots"
          variant={open === null && adding === null ? "default" : "outline"}
          size="sm"
          onClick={() => {
            setOpen(null);
            setAdding(null);
          }}
        >
          All bots
        </Button>
        <Button
          data-name="add-a-bot"
          variant={adding === null ? "outline" : "default"}
          size="sm"
          onClick={() => {
            setOpen(null);
            setAdding(NOT_ADDING);
          }}
        >
          Add a bot
        </Button>
        <span className="ml-auto text-note text-muted-foreground">
          {bots.length} of 10 accounts
        </span>
      </header>
      <main className="flex min-h-0 flex-1 flex-col gap-3 overflow-auto p-4">
        {adding !== null ? (
          <AddBot
            option={option}
            adding={adding}
            set={(next) => setAdding({ ...adding, ...next })}
            mayBedrock={mayBedrock}
            jobsShown={jobsShown}
            hasOwnOnline={bots.some((one) => one.signer === "own")}
            onDone={finish}
            onCancel={() => setAdding(null)}
          />
        ) : shown === null ? (
          <Card name="bots">
            <h2 className="text-lg font-semibold">All bots</h2>
            <ul className="flex flex-col">
              {bots.map((one) => (
                <li key={one.id} className="rule-t first:border-t-0">
                  <button
                    type="button"
                    data-name={`bot-${one.name}`}
                    onClick={() => setOpen(one.id)}
                    className="flex w-full items-center gap-3 rounded-md px-1 py-2 text-left hover:bg-accent"
                  >
                    <BotHead name={one.name} className="size-8 rounded-md" />
                    <span className="font-mono font-semibold">{one.name}</span>
                    <Mark edition={one.edition} />
                    <span className="text-note text-muted-foreground">
                      {serverOf(one.server).name} · {jobOf(one.job).name}
                    </span>
                    <span className="ml-auto">
                      <StatusLine tone={TONE[one.state]} bare>
                        {STATE_NAME[one.state]}
                      </StatusLine>
                    </span>
                  </button>
                </li>
              ))}
            </ul>
          </Card>
        ) : (
          <BotPage
            one={shown}
            role={switches.role}
            isAsking={asking === shown.id}
            other={bots.find(
              (two) =>
                two.id !== shown.id &&
                two.signer === shown.signer &&
                two.server === shown.server &&
                two.state === "online",
            )}
            onStart={() => start(shown)}
            onAnyway={() => start(shown, true)}
            onLeave={() => setAsking(null)}
            onStop={() => change(shown.id, { state: "stopped", note: "", said: "" })}
            onMark={() => setAbout(shown.id)}
          />
        )}
      </main>
      <OwnStrip
        switches={switches}
        setSwitches={setSwitches}
        shown={shown}
        happened={happened}
        onHappen={(what, next) => {
          setHappened(what);
          if (shown !== null && next !== null) {
            change(shown.id, next);
          }
        }}
      />
      {about === null
        ? null
        : (() => {
            const one = bots.find(({ id }) => id === about);
            if (one === undefined) {
              return null;
            }
            const isA = option === "a";
            return (
              <Sheet
                name="edition-sheet"
                title={
                  one.edition === "java"
                    ? `${one.name} is a Java bot`
                    : isA
                      ? "What a Bedrock bot can do"
                      : `What works here, for ${one.name}`
                }
                wide
                onClose={() => setAbout(null)}
                footer={
                  <Button data-name="cancel" variant="outline" onClick={() => setAbout(null)}>
                    Close
                  </Button>
                }
              >
                <div className="flex flex-col gap-3">
                  {one.edition === "bedrock" ? (
                    <p data-name="only-for" className="text-sm font-semibold">
                      {ONLY_FOR}
                    </p>
                  ) : null}
                  <Lines
                    lines={
                      one.edition === "bedrock" && isA
                        ? TOLD_ONCE
                        : whatWorks(one.edition, serverOf(one.server), jobOf(one.job), one.keeps)
                    }
                  />
                </div>
              </Sheet>
            );
          })()}
    </div>
  );
}

function AddBot({
  option,
  adding,
  set,
  mayBedrock,
  jobsShown,
  hasOwnOnline,
  onDone,
  onCancel,
}: {
  option: BedrockOption;
  adding: Adding;
  set: (next: Partial<Adding>) => void;
  mayBedrock: boolean;
  jobsShown: Exclude<JobsShown, "option">;
  hasOwnOnline: boolean;
  onDone: () => void;
  onCancel: () => void;
}) {
  const { step, edition, signer, server, job } = adding;
  const isBedrock = edition === "bedrock";
  const steps: readonly Step[] = [
    "edition",
    ...(option === "a" && isBedrock ? (["about"] as const) : []),
    "code",
    "server",
    "job",
    ...(option === "c" ? (["works"] as const) : []),
  ];
  const at = steps.indexOf(step);
  const back = () => (at <= 0 ? onCancel() : set({ step: steps[at - 1] ?? "edition" }));
  const next = () => {
    const to = steps[at + 1];
    if (to === undefined) {
      onDone();
    } else {
      set({ step: to });
    }
  };
  const isLast = at === steps.length - 1;
  const name = SIGNERS.find((one) => one.id === signer)?.name[edition ?? "java"] ?? "";
  const noXbox = isBedrock && signer === "no-xbox";
  const can =
    step === "edition"
      ? edition !== null
      : step === "code"
        ? signer !== null && !noXbox
        : step === "server"
          ? server !== null
          : step === "job"
            ? job !== null
            : true;
  return (
    <Card name={`add-${step}`}>
      <div className="flex items-baseline justify-between gap-3">
        <h2 className="text-lg font-semibold">
          {
            {
              edition: "Add a bot: which Minecraft is the account for?",
              about: "What a Bedrock bot can do",
              code: "Link the account",
              server: "Which server?",
              job: "What should it do?",
              works: `What works here, for ${name}`,
            }[step]
          }
        </h2>
        <span className="shrink-0 text-note text-muted-foreground">
          Step {at + 1} of {steps.length}
        </span>
      </div>

      {step === "edition" ? (
        <div className="grid gap-2 @md:grid-cols-2">
          <ChoiceCard
            title="Java"
            about="Minecraft: Java Edition, on a PC or a Mac"
            chosen={edition === "java"}
            onChoose={() => set({ edition: "java" })}
          />
          {mayBedrock ? (
            <ChoiceCard
              title="Bedrock"
              about="Minecraft on a phone, a console, or Bedrock Edition on Windows"
              chosen={edition === "bedrock"}
              onChoose={() => set({ edition: "bedrock" })}
            />
          ) : null}
          <p className="text-note text-muted-foreground @md:col-span-2">
            An account is linked as one of the two. A Microsoft account that has both can be linked
            once as Java and once as Bedrock: that's two bots.
          </p>
        </div>
      ) : null}

      {step === "about" ? (
        <>
          <p data-name="only-for" className="text-sm font-semibold">
            {ONLY_FOR}
          </p>
          <Lines lines={TOLD_ONCE} />
        </>
      ) : null}

      {step === "code" ? (
        <>
          <p data-name="code-warning" className="text-sm font-semibold">
            {CODE_WARNING}
          </p>
          {isBedrock ? (
            <p data-name="only-for" className="text-sm">
              {ONLY_FOR}
            </p>
          ) : null}
          <p className="text-sm">
            Enter this code at Microsoft's page:{" "}
            <span className="rounded-md bg-muted px-2 py-1 font-mono text-base font-semibold">
              K7QD-M2XP
            </span>
          </p>
          <div
            data-name="pretended"
            className="flex flex-col gap-1.5 rounded-md border border-dashed border-input p-2"
          >
            <span className="text-note text-muted-foreground">
              Pretended here, in place of Microsoft's page: who signs in?
            </span>
            <div className="flex flex-wrap gap-1.5">
              {SIGNERS.map((one) => (
                <Button
                  key={one.id}
                  data-name={`signer-${one.id}`}
                  variant={signer === one.id ? "default" : "outline"}
                  size="sm"
                  onClick={() => set({ signer: one.id })}
                >
                  {one.label}
                </Button>
              ))}
            </div>
          </div>
          {signer === null ? null : noXbox ? (
            <p data-name="no-xbox" className="text-sm text-destructive">
              {NO_XBOX} Nothing was linked.
            </p>
          ) : (
            <div data-name="linked" className="flex flex-col gap-1 text-sm">
              <span className="flex items-center gap-2">
                <BotHead name={name} className="size-7 rounded-md" />
                Linked: <span className="font-mono font-semibold">{name}</span>
                <Mark edition={edition ?? "java"} />
              </span>
              {signer === "own" && isBedrock && hasOwnOnline ? (
                <span data-name="same-player">{SAME_PLAYER}</span>
              ) : null}
              {isBedrock ? (
                <span className="text-note text-muted-foreground">
                  Its picture is drawn by afkfleet: a Bedrock account has no skin it can fetch.
                </span>
              ) : null}
            </div>
          )}
        </>
      ) : null}

      {step === "server" ? (
        <ul className="flex flex-col gap-1.5">
          {SERVERS.map((one) => {
            const join = joining(one);
            // C: each limit stands at the step where it bites. A: it's a server like any other until the start.
            const isLocked = option === "c" && isBedrock && join.is === "no";
            return (
              <li key={one.id}>
                <button
                  type="button"
                  data-name={`server-${one.id}`}
                  aria-pressed={server === one.id}
                  aria-disabled={isLocked}
                  onClick={() => (isLocked ? undefined : set({ server: one.id }))}
                  className={cx(
                    "flex w-full flex-col gap-0.5 surface-choice px-3 py-2 text-left",
                    isLocked && "cursor-not-allowed opacity-60",
                  )}
                >
                  <span className="flex items-center gap-2">
                    <span className="font-semibold">{one.name}</span>
                    <span className="text-note text-muted-foreground">{one.about}</span>
                  </span>
                  {option === "c" && isBedrock ? (
                    <span
                      data-name="server-says"
                      className={cx(
                        "text-note",
                        join.is === "no" ? "text-destructive" : "text-muted-foreground",
                      )}
                    >
                      {join.words}
                    </span>
                  ) : null}
                </button>
              </li>
            );
          })}
        </ul>
      ) : null}

      {step === "job" ? (
        <ul className="flex flex-col gap-1.5">
          {JOBS.filter((one) => !(isBedrock && jobsShown === "hidden" && one.needs !== null)).map(
            (one) => {
              const isLocked = isBedrock && jobsShown === "dimmed" && one.needs !== null;
              return (
                <li key={one.id}>
                  <button
                    type="button"
                    data-name={`job-${one.id}`}
                    aria-pressed={job === one.id}
                    aria-disabled={isLocked}
                    onClick={() => (isLocked ? undefined : set({ job: one.id }))}
                    className={cx(
                      "flex w-full flex-col gap-0.5 surface-choice px-3 py-2 text-left",
                      isLocked && "cursor-not-allowed opacity-60",
                    )}
                  >
                    <span className="flex items-center gap-2">
                      <span className="font-semibold">{one.name}</span>
                      <span className="text-note text-muted-foreground">{one.how}</span>
                    </span>
                    {isLocked ? (
                      <span data-name="job-needs" className="text-note text-destructive">
                        Not for a Bedrock bot. {one.needs} {one.instead ?? ""}
                      </span>
                    ) : null}
                  </button>
                </li>
              );
            },
          )}
        </ul>
      ) : null}

      {step === "works" && edition !== null ? (
        <>
          {isBedrock ? (
            <p data-name="only-for" className="text-sm font-semibold">
              {ONLY_FOR}
            </p>
          ) : null}
          <Lines
            lines={whatWorks(edition, serverOf(server ?? "hugo"), jobOf(job ?? "afk"), null)}
          />
          <p className="text-note text-muted-foreground">
            This is what afkfleet knows today. It stays behind the word “
            {isBedrock ? "Bedrock" : "Java"}” on the bot's page.
          </p>
        </>
      ) : null}

      <div className="flex flex-wrap gap-2 pt-1">
        <Button data-name="next" disabled={!can} onClick={next}>
          {isLast ? "Add the bot" : "Go on"}
        </Button>
        <Button data-name="back" variant="outline" onClick={back}>
          {at <= 0 ? "Cancel" : "Back"}
        </Button>
      </div>
    </Card>
  );
}

function BotPage({
  one,
  role,
  isAsking,
  other,
  onStart,
  onAnyway,
  onLeave,
  onStop,
  onMark,
}: {
  one: Bot;
  role: Switches["role"];
  isAsking: boolean;
  other: Bot | undefined;
  onStart: () => void;
  onAnyway: () => void;
  onLeave: () => void;
  onStop: () => void;
  onMark: () => void;
}) {
  const server = serverOf(one.server);
  const job = jobOf(one.job);
  const isBedrock = one.edition === "bedrock";
  const isOn = one.state === "online" || one.state === "back-soon";
  return (
    <>
      <Card name="bot-head">
        <div className="flex flex-wrap items-center gap-3">
          <BotHead name={one.name} className="size-10 rounded-md" />
          <span className="font-mono text-lg font-semibold">{one.name}</span>
          <Mark edition={one.edition} onPress={onMark} />
          <StatusLine tone={TONE[one.state]}>{STATE_NAME[one.state]}</StatusLine>
          <span className="text-note text-muted-foreground">{server.name}</span>
          <span className="ml-auto flex flex-wrap items-center gap-2">
            {isBedrock ? (
              <span data-name="no-play" className="max-w-56 text-note text-muted-foreground">
                {NO_PLAY}
              </span>
            ) : (
              <Button data-name="play-as" variant="outline" disabled={!isOn}>
                Play as this bot
              </Button>
            )}
            {isOn ? (
              <Button data-name="stop" variant="outline" onClick={onStop}>
                Stop
              </Button>
            ) : (
              <Button data-name="start" onClick={onStart}>
                {one.state === "kicked" ? "Start it again" : "Start"}
              </Button>
            )}
          </span>
        </div>
        {isAsking && other !== undefined ? (
          <div data-name="same-player-ask" className="flex flex-col gap-2 rule-t pt-2 text-sm">
            <p>
              <span className="font-semibold">
                {other.name} is online on {server.name}.
              </span>{" "}
              There the two may be the same player. Starting {one.name} can put {other.name} off,
              and it then stays stopped.
            </p>
            <div className="flex gap-2">
              <Button data-name="start-anyway" onClick={onAnyway}>
                Start it anyway
              </Button>
              <Button data-name="leave-it" variant="outline" onClick={onLeave}>
                Leave it
              </Button>
            </div>
          </div>
        ) : null}
        {one.note === "" ? null : (
          <p data-name="bot-note" className="rule-t pt-2 text-sm">
            {one.note}
          </p>
        )}
        {one.said === "" ? null : (
          <>
            <ServerSaid server={server.name} words={one.said} />
            <p className="text-note text-muted-foreground">
              afkfleet doesn't know these words, so {one.name} doesn't try again by itself.
            </p>
          </>
        )}
        {role === "admin" && isBedrock ? (
          <p data-name="machine" className="rule-t pt-2 text-note text-muted-foreground">
            Its machine, “the big one”, can run Bedrock bots. That's set up on the machine, not
            here, and takes about 740 MB of memory for the first Bedrock bot.
          </p>
        ) : null}
      </Card>

      <Card name="bot-job">
        <h3 className="font-semibold">
          Job: {job.name} <span className="text-note text-muted-foreground">{job.how}</span>
        </h3>
        {one.jobStopped !== "" ? (
          <p data-name="job-stopped" className="text-sm text-destructive">
            {one.jobStopped}
          </p>
        ) : (
          <p className="text-sm text-muted-foreground">
            {one.state === "online" ? "It's running." : "It runs while the bot is online."}
          </p>
        )}
        {isBedrock && job.id === "sell" ? (
          <p data-name="menu-keeps" className="text-sm">
            The sell menu on {server.name} keeps the items:{" "}
            <span className="font-semibold">
              {one.keeps === null ? "not known yet" : one.keeps ? "yes" : "no"}
            </span>
            {one.keeps === null ? ". It shows at the first sale." : "."}
          </p>
        ) : null}
      </Card>

      <Card name="bot-view">
        <h3 className="font-semibold">Live view</h3>
        <p data-name="no-view" className="text-sm text-muted-foreground">
          {isBedrock ? NO_VIEW : "The picture of what's around it is D7's, and isn't drawn here."}
        </p>
      </Card>

      <p data-name="stop-first" className="px-1 text-note text-muted-foreground">
        {isBedrock ? STOP_FIRST : STOP_FIRST_JAVA}
      </p>
    </>
  );
}

/** The prototype's own, not the app's: who looks, three open questions as switches, and what can happen. */
function OwnStrip({
  switches,
  setSwitches,
  shown,
  happened,
  onHappen,
}: {
  switches: Switches;
  setSwitches: (next: Switches) => void;
  shown: Bot | null;
  happened: string;
  onHappen: (what: string, next: Partial<Bot> | null) => void;
}) {
  const [isOpen, setOpen] = useState(false);
  const server = shown === null ? "" : serverOf(shown.server).name;
  const isBedrock = shown?.edition === "bedrock";
  const can = shown !== null && shown.state === "online";
  return (
    <aside
      data-name="prototype-own"
      aria-label="The prototype's own switches"
      className="shrink-0 border-t border-dashed border-input bg-muted/40 px-4 py-1.5 text-note"
    >
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
        <button
          type="button"
          data-name="own-toggle"
          aria-expanded={isOpen}
          onClick={() => setOpen(!isOpen)}
          className="font-semibold underline underline-offset-4"
        >
          The prototype's own: make it happen, and switches
        </button>
        {happened === "" ? null : (
          <span data-name="happened" className="min-w-0 flex-1 text-muted-foreground">
            {happened}
          </span>
        )}
      </div>
      {isOpen ? (
        <div className="flex flex-col gap-2 pt-2">
          <div className="flex flex-wrap items-center gap-2">
            <span className="w-40 shrink-0">You are</span>
            <Segmented
              label="You are"
              values={[
                { value: "member", label: "A Member" },
                { value: "admin", label: "An admin" },
              ]}
              value={switches.role}
              onChange={(role) => setSwitches({ ...switches, role })}
            />
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <span className="w-40 shrink-0">A job a Bedrock bot can't do</span>
            <Segmented
              label="A job it can't do"
              values={[
                { value: "option", label: "As the option has it" },
                { value: "dimmed", label: "Dimmed, with why" },
                { value: "plain", label: "Like every job" },
                { value: "hidden", label: "Not shown" },
              ]}
              value={switches.jobs}
              onChange={(jobs) => setSwitches({ ...switches, jobs })}
            />
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <span className="w-40 shrink-0">Who may link Bedrock</span>
            <Segmented
              label="Who may link a Bedrock account"
              values={[
                { value: "everyone", label: "Everyone" },
                { value: "admins", label: "Admins alone (the early version)" },
              ]}
              value={switches.who}
              onChange={(who) => setSwitches({ ...switches, who })}
            />
          </div>
          <div className="flex flex-wrap items-center gap-1.5">
            <span className="w-40 shrink-0">
              {shown === null ? "Open a bot that's online first" : `Happens to ${shown.name}`}
            </span>
            <Button
              data-name="happen-owner"
              variant="outline"
              size="sm"
              disabled={!can}
              onClick={() =>
                isBedrock
                  ? onHappen(
                      `${shown?.name}'s owner tried to join ${server} and was turned away. The bot heard nothing, so its page shows nothing.`,
                      null,
                    )
                  : onHappen(`${shown?.name}'s owner joined ${server}.`, {
                      state: "aside",
                      note: `Its owner joined ${server}. ${shown?.name} stepped aside and stays off until somebody starts it.`,
                    })
              }
            >
              Its owner tries to join
            </Button>
            {KICKS.map((kick) => (
              <Button
                key={kick.id}
                data-name={`happen-kick-${kick.id}`}
                variant="outline"
                size="sm"
                disabled={!can}
                onClick={() =>
                  onHappen(`${server} kicked ${shown?.name} ${kick.label}.`, {
                    state: "kicked",
                    note: `${server} sent ${shown?.name} away. It stays stopped until somebody starts it.`,
                    said: kick.words,
                  })
                }
              >
                A kick {kick.label}
              </Button>
            ))}
            <Button
              data-name="happen-logged-in"
              variant="outline"
              size="sm"
              disabled={!can}
              onClick={() =>
                onHappen(`${server} says the account is already logged in.`, {
                  state: "waiting",
                  note: `${server} says this account is online there already. ${shown?.name} waits and pushes nobody out. It tries again when you press Start.`,
                })
              }
            >
              “Already logged in”
            </Button>
            <Button
              data-name="happen-translator"
              variant="outline"
              size="sm"
              disabled={!can || !isBedrock}
              onClick={() =>
                onHappen("The part of its machine that speaks Bedrock restarted.", {
                  state: "back-soon",
                  note: `The part of its machine that speaks Bedrock restarted. ${shown?.name} is back in about half a minute.`,
                })
              }
            >
              Its machine's Bedrock part restarts
            </Button>
          </div>
        </div>
      ) : null}
    </aside>
  );
}
