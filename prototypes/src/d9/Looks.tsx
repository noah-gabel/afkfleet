// Making a preset by pointing (D9-5): the sheets that show what one of the person's bots sees right now,
// its server's sidebar, a menu it opens, and what the server said to it, so that a click fills a value in.
// Nothing on the server is ever clicked, and nothing that's shown is kept.
import { LoaderCircleIcon, TriangleAlertIcon } from "lucide-react";
import { type ReactNode, useEffect, useRef } from "react";
import { mainWords } from "../d3/shared/words";
import { useManages } from "../frame/rights";
import { countdown, timeOfDay } from "../shared/format";
import { Sheet } from "../shared/Sheet";
import { Button } from "../shared/ui";
import { serverOf } from "../shared/world/jobs";
import { isOnSpot } from "../shared/world/post";
import {
  type DetailKey,
  guessedKind,
  inWords,
  type LookAt,
  sidebarOf,
  withBlanks,
} from "../shared/world/presets";
import { lookedTooOften } from "../shared/world/servers";
import type { Bot } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { GameMenu } from "./GameMenu";
import { GameSidebar } from "./GameSidebar";
import { Pattern } from "./Value";
import { presetsOf } from "./words";

/** Why the person can't look through `bot` now, in plain words; null if they can. */
export function useRefused(): (bot: Bot, what: LookAt) => string | null {
  const manages = useManages();
  const { world } = useWorld();
  return (bot, what) => {
    if (!manages(bot)) {
      return `Only someone with Manage can look through ${bot.name}. ${bot.sharedBy} can give you that right. You can still type the value.`;
    }
    if (bot.state !== "online") {
      return `${bot.name} isn't online, so it sees nothing. You can still type the value.`;
    }
    const often = lookedTooOften(world, what);
    return often === null
      ? null
      : `That was often enough for now, so the server doesn't take ${bot.name} for a machine. It's possible again at ${timeOfDay(often.againAt + 59)}, in ${countdown(often.againAt - world.clock)}. You can still type the value.`;
  };
}

/** Why a sheet shows nothing. */
export function Refused({ children }: { children: ReactNode }) {
  return (
    <div data-name="look-refused" role="status" className="flex items-start gap-2 surface-alert">
      <TriangleAlertIcon aria-hidden className="mt-0.5 size-4 shrink-0 text-warning" />
      <p className="min-w-0 flex-1">{children}</p>
    </div>
  );
}

/** What the bot does all the time, in the middle of a sentence: `farming sweet berries`. */
function goingOn(bot: Bot): string {
  const words = bot.turns === null ? "its job" : mainWords(bot.turns.plan.main, bot.turns);
  return `${words.charAt(0).toLowerCase()}${words.slice(1)}`;
}

/** The sidebar as the bot sees it now: a click on a line fills in its name and how it's read. */
export function SidebarSheet({
  bot,
  line,
  now,
  onPick,
  onClose,
}: {
  bot: Bot;
  /** Which value is asked for. */
  line: "money" | "starsLine";
  now: string;
  onPick: (label: string, kind: string) => void;
  onClose: () => void;
}) {
  const { world, act } = useWorld();
  const why = useRefused()(bot, "sidebar");
  // Whether it may be looked at is asked once, when the sheet opens: what's shown then stays.
  const refused = useRef(why);
  const asked = useRef(false);
  const manages = useManages()(bot);
  useEffect(() => {
    if (!asked.current && refused.current === null) {
      asked.current = true;
      act({ type: "look-sidebar", bot: bot.name });
    }
  }, [act, bot.name]);
  const no = manages ? refused.current : why;
  const { title, lines } = sidebarOf(presetsOf(world).real[bot.server], bot);
  return (
    <Sheet
      name="sidebar-sheet"
      title={line === "money" ? "Which line is the balance?" : "Which line are the stars?"}
      wide
      onClose={onClose}
    >
      {no !== null ? (
        <Refused>{no}</Refused>
      ) : (
        <>
          <p>What {bot.name} sees right now. Click the line: its name is filled in for you.</p>
          <GameSidebar
            title={title}
            lines={lines}
            now={now}
            onPick={({ label, value }) => onPick(label, guessedKind(value))}
          />
          <p className="text-note text-muted-foreground">
            Only the sidebar is read. {bot.name} goes on {goingOn(bot)}. Only you see this, and
            nothing of it is kept but the line's name.
          </p>
        </>
      )}
    </Sheet>
  );
}

/** What opens when the bot types the command: a click on a button fills in its name and the title. */
export function MenuSheet({
  bot,
  command,
  now,
  onPick,
  onClose,
}: {
  bot: Bot;
  command: string;
  /** The button that's filled in already. */
  now: string;
  onPick: (title: string, button: string) => void;
  onClose: () => void;
}) {
  const { world, act } = useWorld();
  const why = useRefused()(bot, "menu");
  const refused = useRef(why);
  const asked = useRef(false);
  const manages = useManages()(bot);
  const look = presetsOf(world).look;
  useEffect(() => {
    if (!asked.current && refused.current === null) {
      asked.current = true;
      act({ type: "look-menu", bot: bot.name, command });
    }
  }, [act, bot.name, command]);
  const close = () => {
    act({ type: "look-over" });
    onClose();
  };
  const no = manages ? refused.current : why;
  const own = look?.bot === bot.name && look.command === command ? look : null;
  const { name } = serverOf(bot.server);
  return (
    <Sheet name="menu-sheet" title={`What ${command} opens`} wide onClose={close}>
      {no !== null ? (
        <Refused>{no}</Refused>
      ) : own === null || own.state === "opens" ? (
        <Busy>
          {bot.name} types <span className="font-mono">{command}</span>…
        </Busy>
      ) : own.state === "waits" ? (
        <Waits bot={bot} command={command} />
      ) : own.opened?.what === "menu" ? (
        <OpenMenu
          bot={bot}
          title={own.opened.title}
          slots={own.opened.slots}
          now={now}
          onPick={(title, button) => {
            act({ type: "look-over" });
            onPick(title, button);
          }}
        />
      ) : own.opened?.what === "said" ? (
        <>
          <p>
            No menu opened. {bot.name} typed <span className="font-mono">{command}</span>, and{" "}
            {name} said: “{own.opened.text}”
          </p>
          {bot.turns !== null && !isOnSpot(bot.turns) ? (
            <p data-name="off-its-spot">
              {bot.name} isn't on its spot any more. Its job rests until it's back.
            </p>
          ) : null}
          <p className="text-muted-foreground">
            Try another command, or type the menu's title and the button's name by hand.
          </p>
        </>
      ) : (
        <Refused>
          {bot.name} went offline before the menu opened. Try again once it's back, or type the
          values.
        </Refused>
      )}
    </Sheet>
  );
}

function Busy({ children }: { children: ReactNode }) {
  return (
    <p data-name="menu-opens" role="status" className="flex items-center gap-2">
      <LoaderCircleIcon aria-hidden className="size-4 shrink-0 animate-spin text-primary" />
      <span>{children}</span>
    </p>
  );
}

/** A running payout is never disturbed: the menu waits, and says so. */
function Waits({ bot, command }: { bot: Bot; command: string }) {
  const kind =
    bot.turns?.turn?.kind ?? bot.turns?.plan.tasks.find((one) => isAsked(bot, one.key))?.kind;
  return (
    <div data-name="menu-waits" className="flex flex-col gap-1.5">
      <Busy>
        {kind === "payout"
          ? `Waits until ${bot.name}'s payout is finished.`
          : `Waits until ${bot.name} is done with what it's doing.`}
      </Busy>
      <p className="text-muted-foreground">
        {kind === "payout" ? "Nothing may come between a payout and its answer. " : ""}Then it types{" "}
        <span className="font-mono">{command}</span>, and the menu opens here by itself.
      </p>
    </div>
  );
}

const isAsked = (bot: Bot, key: string): boolean =>
  bot.turns?.waiting.some((one) => one.key === key && one.clicked) === true;

function OpenMenu({
  bot,
  title,
  slots,
  now,
  onPick,
}: {
  bot: Bot;
  title: string;
  slots: Parameters<typeof GameMenu>[0]["slots"];
  now: string;
  onPick: (title: string, button: string) => void;
}) {
  return (
    <>
      <p>
        Which button sells? Click it: its name and the menu's title are filled in. Point at one to
        read its name.
      </p>
      <GameMenu title={title} slots={slots} now={now} onPick={(button) => onPick(title, button)} />
      <p className="text-note text-muted-foreground">
        A picture of what {bot.name} saw. It has clicked nothing, has closed the menu again and goes
        on {goingOn(bot)}. Only you see this, and nothing of it is kept but the two names.
      </p>
    </>
  );
}

/** The sentences with an amount that the server said to `bot` lately, the newest first. */
function answersFor(bot: Bot, key: "reply" | "paid") {
  const { turns } = bot;
  const players = turns?.plan.tasks.flatMap((one) => (one.to === "" ? [] : [one.to])) ?? [];
  const kinds = key === "reply" ? ["sold"] : ["paid", "unsure"];
  const texts = [
    ...(turns?.exchanges ?? [])
      .filter((one) => !one.sent && kinds.includes(one.kind))
      .map((one) => ({ time: timeOfDay(one.at), text: one.detail ?? one.text })),
    ...bot.chat
      .filter((one) => one.from === null)
      .map((one) => ({ time: one.time, text: one.text }))
      .toReversed(),
  ];
  const found = new Map<string, { time: string; text: string; pattern: string }>();
  for (const { time, text } of texts) {
    const pattern = withBlanks(key, text, players);
    // A payout's answer names who got it; a sale's what was sold.
    const isOne = pattern?.includes(key === "paid" ? "{player}" : "{item}") === true;
    if (pattern !== null && isOne && !found.has(pattern)) {
      found.set(pattern, { time, text, pattern });
    }
  }
  return [...found.values()].slice(0, 6);
}

/** What the server answered lately: a click takes the sentence, with blanks for what differs each time. */
export function AnswersSheet({
  bot,
  of,
  onPick,
  onClose,
}: {
  bot: Bot;
  of: "reply" | "paid";
  onPick: (pattern: string) => void;
  onClose: () => void;
}) {
  const manages = useManages()(bot);
  const { name } = serverOf(bot.server);
  const all = manages ? answersFor(bot, of) : [];
  const what = of === "reply" ? "sale" : "payout";
  return (
    <Sheet name="answers-sheet" title={`What ${name} says after a ${what}`} wide onClose={onClose}>
      {all.length === 0 ? (
        <>
          <p>
            {name} hasn't answered a {what} of {bot.name} lately, so there's nothing to take yet.
          </p>
          <p className="text-muted-foreground">
            Type the sentence as it stands in the chat. Once {bot.name} has{" "}
            {of === "reply" ? "sold something" : "paid out"}, the real answer is here to take.
          </p>
        </>
      ) : (
        <>
          <p>
            What {name} said to {bot.name} lately. Take the sentence that answers a {what}: what's
            different each time becomes a blank.
          </p>
          <ul className="flex flex-col gap-2">
            {all.map(({ time, text, pattern }) => (
              <li
                key={pattern}
                data-name="server-answer"
                className="flex flex-col items-start gap-2 surface-list p-3"
              >
                <p>
                  <span className="font-mono text-note text-muted-foreground">{time}</span> “{text}”
                </p>
                <p className="text-muted-foreground">
                  <Pattern of={of} value={pattern} />
                </p>
                <Button
                  data-name="use-with-blanks"
                  variant="outline"
                  size="sm"
                  aria-label={`Use that, with blanks: ${text}`}
                  onClick={() => onPick(pattern)}
                >
                  Use that, with blanks
                </Button>
              </li>
            ))}
          </ul>
        </>
      )}
    </Sheet>
  );
}

/** The values a click can fill in, and what each is filled in from. */
export const pointedAt = (key: DetailKey): "sidebar" | "answers" | null =>
  key === "money" || key === "starsLine"
    ? "sidebar"
    : key === "reply" || key === "paid"
      ? "answers"
      : null;

/** For a screen reader: `Pick the balance's line from what BerryBot sees`. */
export const pickLabel = (key: DetailKey, bot: Bot): string =>
  `Pick ${inWords(key)} from what ${bot.name} sees`;
