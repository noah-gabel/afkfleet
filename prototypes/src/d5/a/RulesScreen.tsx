// Option A's rules, in the server's own settings, where today's chat formats are: the rules in their order, as
// text; the classes with their looks; and under them "Try a line". Everybody reads them, an admin changes them.
import { ArrowDownIcon, ArrowUpIcon, PencilIcon, PlusIcon, Trash2Icon } from "lucide-react";
import { Fragment, useState } from "react";
import { Confirm } from "../../d9/Confirm";
import { useChatSwitches } from "../../frame/chat";
import { useAppWindow } from "../../frame/window";
import { count, plural } from "../../shared/format";
import { Moves } from "../../shared/motion/Moves";
import { Badge, Button, Panel, ScreenHead } from "../../shared/ui";
import {
  type ChatClass,
  type ChatRule,
  classOf,
  otherRules,
  playersForms,
  type Read,
  type RuleSet,
} from "../../shared/world/chatRules";
import { serverOf } from "../../shared/world/jobs";
import { type ChatAction, setOf } from "../../shared/world/room";
import type { Bot, ServerId } from "../../shared/world/types";
import { useWorld } from "../../shared/world/world";
import { newClass, ORIGIN_NAMES } from "../ClassForm";
import { OneLine } from "../Line";
import { allowedLook, ClassMark } from "../looks";
import { readerOf, useReads } from "../reads";
import { TryLine } from "../TryLine";
import { ClassSheet } from "./ClassSheet";
import { RuleForm } from "./RuleForm";

/** A line for a class no line was of yet. */
const SAMPLE: Pick<Read, "kind" | "text" | "sender" | "origin"> = {
  kind: "system",
  text: "[Server] Such a line looks like this",
  sender: null,
  origin: "server",
};

export function RulesScreen({ server }: { server: ServerId }) {
  const { world } = useWorld();
  const { name } = serverOf(server);
  const bot = readerOf(world, server) ?? world.bots.find((one) => one.server === server);
  return (
    <div data-name="chat-rules-screen">
      <Moves className="flex flex-col gap-cards">
        <ScreenHead title={`Chat rules of ${name}`} />
        <p data-key="about">
          A rule says by a line's start what the line is, and the class says how it looks. The first
          rule that fits counts. Players' lines are told first, so nothing a player writes can look
          like the server's.
        </p>
        {bot === undefined ? (
          <p data-key="none" className="text-muted-foreground">
            No bot is on {name}, so there's no line to try a rule with.
          </p>
        ) : (
          <Parts server={server} bot={bot} />
        )}
      </Moves>
    </div>
  );
}

function Parts({ server, bot }: { server: ServerId; bot: Bot }) {
  const { world } = useWorld();
  const reads = useReads(bot);
  const set = setOf(world, server);
  const mayChange = world.persona === "admin";
  return (
    <>
      {mayChange ? null : (
        <p data-key="who" data-name="rules-who" className="text-muted-foreground">
          An admin changes these for the whole fleet. You can read them, and try a line.
        </p>
      )}
      <Rules server={server} bot={bot} set={set} reads={reads} mayChange={mayChange} />
      <Classes server={server} bot={bot} set={set} reads={reads} mayChange={mayChange} />
      <TryLine set={set} bot={bot} />
    </>
  );
}

interface PartProps {
  server: ServerId;
  bot: Bot;
  set: RuleSet;
  reads: readonly Read[];
  mayChange: boolean;
}

/** The last line `rule` caught, or a class has, to show its look on. */
const lastOf = (reads: readonly Read[], fitting: (read: Read) => boolean) =>
  reads.findLast(fitting) ?? null;

function Rules({ server, bot, set, reads, mayChange }: PartProps) {
  const { world, act } = useWorld();
  const { note } = useAppWindow();
  /** The rule that's changed; "new" for one that's made. */
  const [open, setOpen] = useState<string | null>(null);
  const step = (one: ChatAction) => act({ type: "chat", step: one });
  const form = (start: ChatRule) => (
    <RuleForm
      start={start}
      isNew={open === "new"}
      set={set}
      reads={reads}
      server={server}
      bot={bot}
      onKeep={(one) => {
        step({ do: "keep-rule", server, one });
        setOpen(null);
        note("Kept. Every line that begins so has its class now, the old ones too.");
      }}
      onNot={() => setOpen(null)}
    />
  );
  const groups = [
    { id: "players", title: "Players' lines, told first", rules: playersForms(set) },
    { id: "others", title: "The server's lines, and the bot's", rules: otherRules(set) },
  ];
  return (
    <Panel
      name="rules"
      title="Rules"
      aside={
        mayChange ? (
          <Button
            data-name="new-rule"
            variant="outline"
            size="sm"
            aria-expanded={open === "new"}
            onClick={() => setOpen(open === "new" ? null : "new")}
          >
            <PlusIcon aria-hidden />
            New rule
          </Button>
        ) : null
      }
    >
      <div className="flex flex-col gap-3">
        {open === "new"
          ? form({
              id: `rule-${world.nextId}`,
              pattern: "",
              origin: "server",
              gives: "",
              within: null,
            })
          : null}
        {groups.map(({ id, title, rules }) => (
          <div key={id} data-name={`rules-${id}`} className="flex flex-col gap-1">
            <h3 className="text-note font-semibold text-muted-foreground">{title}</h3>
            {rules.length === 0 ? (
              <p className="text-muted-foreground">
                {id === "players"
                  ? "None. Only what Minecraft marks as a player's is told from the server's."
                  : "None yet: each of its lines is shown as “Server”."}
              </p>
            ) : (
              <Moves as="ol" className="relative rule-y">
                {rules.map((rule, at) => (
                  <li key={rule.id} data-key={rule.id} data-name="rule" className="py-2">
                    {open === rule.id ? (
                      form(rule)
                    ) : (
                      <RuleRow
                        rule={rule}
                        nth={at + 1}
                        gives={classOf(set, rule.gives)}
                        reads={reads}
                        actions={
                          mayChange
                            ? {
                                onUp:
                                  at === 0
                                    ? null
                                    : () => step({ do: "move-rule", server, id: rule.id, by: -1 }),
                                onDown:
                                  at === rules.length - 1
                                    ? null
                                    : () => step({ do: "move-rule", server, id: rule.id, by: 1 }),
                                onEdit: () => setOpen(rule.id),
                                onDelete: () => step({ do: "delete-rule", server, id: rule.id }),
                              }
                            : null
                        }
                      />
                    )}
                  </li>
                ))}
              </Moves>
            )}
          </div>
        ))}
      </div>
    </Panel>
  );
}

interface RowActions {
  onUp: (() => void) | null;
  onDown: (() => void) | null;
  onEdit: () => void;
  onDelete: () => void;
}

function RuleRow({
  rule,
  nth,
  gives,
  reads,
  actions,
}: {
  rule: ChatRule;
  nth: number;
  gives: ChatClass | null;
  reads: readonly Read[];
  actions: RowActions | null;
}) {
  const allowed = useChatSwitches();
  const [asks, setAsks] = useState(false);
  const caught = reads.filter((read) => read.rule?.id === rule.id);
  return (
    <div className="flex flex-col gap-2">
      <div className="flex items-start gap-2">
        <span aria-hidden="true" className="w-5 shrink-0 pt-1 text-right text-muted-foreground">
          {nth}
        </span>
        <div className="flex min-w-0 flex-1 flex-col gap-0.5">
          <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
            <code
              data-name="rule-pattern"
              className="font-mono text-sm break-all whitespace-pre-wrap"
            >
              {rule.pattern}
            </code>
            {gives === null ? null : <ClassMark one={gives} allowed={allowed} />}
          </div>
          <p className="text-note text-muted-foreground">
            {rule.within === null ? "" : `Within ${rule.within} seconds after the bot's line. `}
            {caught.length === 0
              ? "No line so far."
              : `${plural(caught.length, "line")}, the last at ${caught.at(-1)?.time}.`}
          </p>
        </div>
        {actions === null ? null : (
          <span className="flex shrink-0">
            {(
              [
                ["rule-up", "Move up", ArrowUpIcon, actions.onUp],
                ["rule-down", "Move down", ArrowDownIcon, actions.onDown],
                ["rule-edit", "Change", PencilIcon, actions.onEdit],
                ["rule-delete", "Delete", Trash2Icon, () => setAsks((isAsking) => !isAsking)],
              ] as const
            ).map(([id, label, Icon, onClick]) => (
              <Button
                key={id}
                data-name={id}
                variant="ghost"
                size="icon-sm"
                aria-label={`${label}: ${rule.pattern}`}
                disabled={onClick === null}
                onClick={onClick ?? undefined}
              >
                <Icon aria-hidden />
              </Button>
            ))}
          </span>
        )}
      </div>
      {asks && actions !== null ? (
        <Confirm
          name="rule-asks"
          yes="Delete the rule"
          onYes={actions.onDelete}
          onNo={() => setAsks(false)}
        >
          Its {count(caught.length)} lines so far are then told by the rules after it, or are plain
          “Server”.
        </Confirm>
      ) : null}
    </div>
  );
}

function Classes({ server, bot, set, reads, mayChange }: PartProps) {
  const { world, act } = useWorld();
  const allowed = useChatSwitches();
  const { note } = useAppWindow();
  const [open, setOpen] = useState<ChatClass | null>(null);
  const [asks, setAsks] = useState<string | null>(null);
  const rulesFor = (one: ChatClass) => set.rules.filter(({ gives }) => gives === one.id).length;
  const sampleOf = (one: ChatClass) => lastOf(reads, ({ gives }) => gives?.id === one.id) ?? SAMPLE;
  return (
    <Panel
      name="classes"
      title="Classes"
      aside={
        mayChange ? (
          <Button
            data-name="new-class"
            variant="outline"
            size="sm"
            onClick={() => setOpen(newClass(`class-${world.nextId}`, "server"))}
          >
            <PlusIcon aria-hidden />
            New class
          </Button>
        ) : null
      }
    >
      <Moves as="ul" className="relative rule-y">
        {set.classes.map((one) => {
          const many = rulesFor(one);
          const read: Read = {
            id: 0,
            at: 0,
            time: "14:32",
            by: null,
            ...sampleOf(one),
            gives: one,
            rule: null,
            toBot: null,
          };
          return (
            <li
              key={one.id}
              data-key={one.id}
              data-name="class"
              className="flex flex-col gap-1.5 py-2"
            >
              <div className="flex items-center gap-2">
                <span className="flex min-w-0 flex-1 flex-wrap items-center gap-x-3 gap-y-1">
                  <span className="font-semibold">{one.name}</span>
                  <Badge>{ORIGIN_NAMES[one.origin]}</Badge>
                  <span className="text-note text-muted-foreground">
                    {many === 0 ? "No rule gives it yet" : plural(many, "rule")}
                  </span>
                </span>
                {mayChange ? (
                  <Fragment>
                    <Button
                      data-name="class-edit"
                      variant="ghost"
                      size="icon-sm"
                      aria-label={`Change the class ${one.name}`}
                      onClick={() => setOpen(one)}
                    >
                      <PencilIcon aria-hidden />
                    </Button>
                    <Button
                      data-name="class-delete"
                      variant="ghost"
                      size="icon-sm"
                      aria-label={`Delete the class ${one.name}`}
                      onClick={() => setAsks(asks === one.id ? null : one.id)}
                    >
                      <Trash2Icon aria-hidden />
                    </Button>
                  </Fragment>
                ) : null}
              </div>
              <OneLine read={read} look={allowedLook(one.style, allowed)} bot={bot.name} />
              {asks === one.id ? (
                <Confirm
                  name="class-asks"
                  yes="Delete the class"
                  onNo={() => setAsks(null)}
                  onYes={() => {
                    setAsks(null);
                    act({ type: "chat", step: { do: "delete-class", server, id: one.id } });
                  }}
                >
                  {many === 0
                    ? "No rule gives it."
                    : `${many === 1 ? "The rule that gives it goes" : `The ${many} rules that give it go`} with it.`}
                </Confirm>
              ) : null}
            </li>
          );
        })}
      </Moves>
      {set.classes.length === 0 ? (
        <p className="text-muted-foreground">None yet. A rule needs a class to give.</p>
      ) : null}
      {open === null ? null : (
        <ClassSheet
          start={open}
          set={set}
          sample={sampleOf(open)}
          bot={bot.name}
          fixedOrigin={rulesFor(open) === 0 ? null : "Its rules say so."}
          onClose={() => setOpen(null)}
          onKeep={(one) => {
            act({ type: "chat", step: { do: "keep-class", server, one } });
            setOpen(null);
            note(`Kept: “${one.name}”.`);
          }}
        />
      )}
    </Panel>
  );
}
