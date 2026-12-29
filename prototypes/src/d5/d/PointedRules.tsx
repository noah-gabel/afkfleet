// Option D, "Chat rules": everything that's known of the server's lines, in words. What was put away can be
// brought back; lines that stand out are changed here and nowhere else, by an admin; and what somebody sets
// only for themself stands apart.
import { PlusIcon } from "lucide-react";
import { type ReactNode, useState } from "react";
import { useChatSwitches } from "../../frame/chat";
import { Sheet } from "../../shared/Sheet";
import { Button } from "../../shared/ui";
import {
  type ChatRule,
  classOf,
  type How,
  type Read,
  rulesOfKind,
} from "../../shared/world/chatRules";
import { serverOf } from "../../shared/world/jobs";
import { type ChatAction, setOf } from "../../shared/world/room";
import type { Bot } from "../../shared/world/types";
import { useWorld } from "../../shared/world/world";
import { foldsAtAll } from "../foldRows";
import { OwnSwitches } from "../OwnSwitches";
import { PrivateNote } from "../PrivateNote";
import { RuleForm } from "../RuleForm";
import { RuleRow } from "../RuleRow";
import { TryLine } from "../TryLine";
import { ForWhom } from "../Would";
import { wordsOf } from "./words";

export function PointedRules({
  bot,
  reads,
  onClose,
}: {
  bot: Bot;
  reads: readonly Read[];
  onClose: () => void;
}) {
  const { world, act } = useWorld();
  const switches = useChatSwitches();
  const { server } = bot;
  const set = setOf(world, server);
  const mayChange = world.persona === "admin";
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
      kinds={["whole"]}
      onKeep={(one) => {
        step({ do: "keep-rule", server, one });
        setOpen(null);
      }}
      onNot={() => setOpen(null)}
    />
  );
  const list = (how: How, none: string) => {
    const rules = rulesOfKind(set, how);
    return rules.length === 0 ? (
      <p className="text-muted-foreground">{none}</p>
    ) : (
      <ul className="rule-y">
        {rules.map((rule) => (
          <li key={rule.id} data-name="rule" className="py-1.5">
            {open === rule.id ? (
              form(rule)
            ) : (
              <RuleRow
                rule={rule}
                gives={classOf(set, rule.gives)}
                reads={reads}
                isInWords
                actions={
                  mayChange
                    ? {
                        ...(how === "whole" ? { onEdit: () => setOpen(rule.id) } : {}),
                        onDelete: () => step({ do: "delete-rule", server, id: rule.id }),
                      }
                    : null
                }
              />
            )}
          </li>
        ))}
      </ul>
    );
  };
  return (
    <Sheet
      name="pointed-rules"
      title={`Chat rules of ${serverOf(server).name}`}
      wide
      onClose={onClose}
    >
      {mayChange ? (
        <p className="flex">
          <ForWhom server={server} />
        </p>
      ) : (
        <p data-name="rules-who" className="text-muted-foreground">
          An admin changes these, for everyone in the fleet. You can read them, and try a line.
        </p>
      )}
      <Part name="rules-start" title="Quiet lines, by how they begin">
        {list("start", "Nothing yet.")}
        {mayChange ? (
          <p className="text-note text-muted-foreground">
            Press on a line in the chat to put more away.
          </p>
        ) : null}
      </Part>
      <Part
        name="rules-whole"
        title="Lines that stand out, as a whole"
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
              New line
            </Button>
          ) : null
        }
      >
        {open === "new"
          ? form({ id: `rule-${world.nextId}`, how: "whole", pattern: "", gives: "" })
          : null}
        {list("whole", "None. They come with a server's preset.")}
      </Part>
      <Part name="rules-form" title="Players' lines, by where the name stands">
        {list("form", "Only the players the server names itself are known.")}
        <PrivateNote set={set} />
      </Part>
      <Part name="try" title="Try a line">
        <TryLine set={set} bot={bot} headline={false} />
      </Part>
      <OwnSwitches
        folds={set.classes.flatMap(({ id, meaning, name }) =>
          foldsAtAll({ switches, mine: { unfolded: [] }, hasSales: false }, meaning)
            ? [{ id, them: wordsOf(name).them }]
            : [],
        )}
      />
    </Sheet>
  );
}

function Part({
  name,
  title,
  aside,
  children,
}: {
  name: string;
  title: string;
  aside?: ReactNode;
  children: ReactNode;
}) {
  return (
    <section data-name={name} className="flex flex-col gap-1.5">
      <div className="flex min-h-7 items-center justify-between gap-2">
        <h3 className="type-section">{title}</h3>
        {aside}
      </div>
      {children}
    </section>
  );
}
