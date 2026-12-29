// Option A's rules, in the server's own settings, where today's chat formats are: the rules in their order, as
// text; the classes with their looks; and under them "Try a line". Everybody reads them, an admin changes them.
import { PencilIcon, PlusIcon, Trash2Icon } from "lucide-react";
import { Fragment, useState } from "react";
import { Confirm } from "../../d9/Confirm";
import { useChatSwitches } from "../../frame/chat";
import { useAppWindow } from "../../frame/window";
import { plural } from "../../shared/format";
import { Moves } from "../../shared/motion/Moves";
import { Badge, Button, Panel, ScreenHead } from "../../shared/ui";
import {
  type ChatClass,
  type ChatRule,
  classOf,
  type How,
  type Read,
  type RuleSet,
  rulesOfKind,
  standsOut,
} from "../../shared/world/chatRules";
import { serverOf } from "../../shared/world/jobs";
import { type ChatAction, setOf } from "../../shared/world/room";
import type { Bot, ServerId } from "../../shared/world/types";
import { useWorld } from "../../shared/world/world";
import { lastOf, MEANING_WORDS, newClass, sampleOf } from "../ClassForm";
import { ClassSheet } from "../ClassSheet";
import { OneLine } from "../Line";
import { classLook } from "../looks";
import { PrivateNote } from "../PrivateNote";
import { RuleForm } from "../RuleForm";
import { RuleRow } from "../RuleRow";
import { readerOf, useReads } from "../reads";
import { TryLine } from "../TryLine";

export function RulesScreen({ server }: { server: ServerId }) {
  const { world } = useWorld();
  const { name } = serverOf(server);
  const bot = readerOf(world, server) ?? world.bots.find((one) => one.server === server);
  return (
    <div data-name="chat-rules-screen">
      <Moves className="flex flex-col gap-cards">
        <ScreenHead title={`Chat rules of ${name}`} />
        <p data-key="about">
          A rule says what kind of line one is, and its class how that looks. A player's line is
          known by where the name stands, and nothing the player writes behind it can look like
          another. What only has to begin so is quiet; what stands out has to fit as a whole.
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
        note("Kept. Every line like that has its class now, the old ones too.", "stream");
      }}
      onNot={() => setOpen(null)}
    />
  );
  const groups: readonly { how: How; title: string; none: string }[] = [
    {
      how: "form",
      title: "Players' lines, by where the name stands",
      none: "None. Only the players the server names itself are known.",
    },
    { how: "whole", title: "Lines that stand out, as a whole", none: "None yet." },
    { how: "start", title: "Lines put away, by how they begin", none: "None yet." },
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
              how: "start",
              pattern: "",
              gives: "",
            })
          : null}
        {groups.map(({ how, title, none }) => {
          const rules = rulesOfKind(set, how);
          return (
            <div key={how} data-name={`rules-${how}`} className="flex flex-col gap-1">
              <h3 className="text-note font-semibold text-muted-foreground">{title}</h3>
              {rules.length === 0 ? <p className="text-muted-foreground">{none}</p> : null}
              <Moves as="ol" className="relative rule-y">
                {rules.map((rule, at) => (
                  <li key={rule.id} data-key={rule.id} data-name="rule" className="py-2">
                    {open === rule.id ? (
                      form(rule)
                    ) : (
                      <RuleRow
                        rule={rule}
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
              {how === "form" ? <PrivateNote set={set} /> : null}
            </div>
          );
        })}
      </div>
    </Panel>
  );
}

function Classes({ server, bot, set, reads, mayChange }: PartProps) {
  const { world, act } = useWorld();
  const allowed = useChatSwitches();
  const { note } = useAppWindow();
  const [open, setOpen] = useState<ChatClass | null>(null);
  const [asks, setAsks] = useState<string | null>(null);
  const rulesFor = (one: ChatClass) => set.rules.filter(({ gives }) => gives === one.id).length;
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
            onClick={() => setOpen(newClass(`class-${world.nextId}`, "noise"))}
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
                  <Badge>{MEANING_WORDS[one.meaning]}</Badge>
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
                    {/* What stands out is the app's own: only its rules can go. */}
                    {standsOut(one.meaning) ? null : (
                      <Button
                        data-name="class-delete"
                        variant="ghost"
                        size="icon-sm"
                        aria-label={`Delete the class ${one.name}`}
                        onClick={() => setAsks(asks === one.id ? null : one.id)}
                      >
                        <Trash2Icon aria-hidden />
                      </Button>
                    )}
                  </Fragment>
                ) : null}
              </div>
              <OneLine
                read={sampleOf(one, lastOf(reads, one))}
                look={classLook(one, allowed)}
                bot={bot.name}
              />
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
          sample={lastOf(reads, open)}
          server={server}
          bot={bot.name}
          onClose={() => setOpen(null)}
          onKeep={(one) => {
            act({ type: "chat", step: { do: "keep-class", server, one } });
            setOpen(null);
            note(`Kept: “${one.name}”.`, "stream");
          }}
        />
      )}
    </Panel>
  );
}
