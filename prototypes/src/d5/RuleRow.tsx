// A rule in a list of them, in options A and D: what it is, which class it gives, how many of the lines shown
// it caught, and since when it catches none any more.
import {
  ArrowDownIcon,
  ArrowUpIcon,
  PencilIcon,
  Trash2Icon,
  TriangleAlertIcon,
} from "lucide-react";
import { useMemo, useState } from "react";
import { Confirm } from "../d9/Confirm";
import { useChatSwitches } from "../frame/chat";
import { count } from "../shared/format";
import { Button } from "../shared/ui";
import {
  type ChatClass,
  type ChatRule,
  inWords,
  type Read,
  stoppedSince,
} from "../shared/world/chatRules";
import { ClassMark } from "./looks";
import { ofShown } from "./reads";

export interface RowActions {
  /** Null where it can't go further; undefined where the order means nothing. */
  onUp?: (() => void) | null;
  onDown?: (() => void) | null;
  onEdit?: () => void;
  onDelete: () => void;
}

export function RuleRow({
  rule,
  gives,
  reads,
  isInWords = false,
  actions,
}: {
  rule: ChatRule;
  gives: ChatClass | null;
  reads: readonly Read[];
  /** Whether it's said in words, for somebody who never saw a pattern. */
  isInWords?: boolean;
  actions: RowActions | null;
}) {
  const allowed = useChatSwitches();
  const [asks, setAsks] = useState(false);
  const caught = reads.filter((read) => read.rule?.id === rule.id).length;
  const said = isInWords ? inWords(rule.pattern) : rule.pattern;
  return (
    <div data-rule={rule.id} data-many={caught} className="flex flex-col gap-2">
      <div className="flex items-start gap-2">
        <div className="flex min-w-0 flex-1 flex-col gap-0.5">
          <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
            <code
              data-name="rule-pattern"
              className="font-mono text-sm break-words whitespace-pre-wrap"
            >
              {said}
            </code>
            {gives === null ? null : <ClassMark one={gives} allowed={allowed} />}
          </div>
          <p data-name="rule-caught" className="text-note text-muted-foreground">
            {ofShown(caught, reads)}
            {rule.stays === true ? ". Never folded or put away." : ""}
          </p>
          <Stopped rule={rule} reads={reads} />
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
            ).map(([id, label, Icon, onClick]) =>
              onClick === undefined ? null : (
                <Button
                  key={id}
                  data-name={id}
                  variant="ghost"
                  size="icon-sm"
                  aria-label={`${label}: ${said}`}
                  disabled={onClick === null}
                  onClick={onClick ?? undefined}
                >
                  <Icon aria-hidden />
                </Button>
              ),
            )}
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
          {count(caught)} of the lines shown lose what it says of them, for everyone in the fleet.
        </Confirm>
      ) : null}
    </div>
  );
}

/** Since when nothing fits a rule any more, though it did often before; nothing while it still does. */
export function Stopped({ rule, reads }: { rule: ChatRule; reads: readonly Read[] }) {
  const since = useMemo(() => stoppedSince(reads, rule), [reads, rule]);
  return since === null ? null : (
    <p data-name="rule-stopped" className="flex items-center gap-1.5 text-note">
      <TriangleAlertIcon aria-hidden className="size-3.5 shrink-0 text-warning" />
      Nothing began so since {since}.
    </p>
  );
}
