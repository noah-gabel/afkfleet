// Option A: one class, made or changed in a sheet.
import { useState } from "react";
import { Sheet } from "../../shared/Sheet";
import type { ChatClass, Read, RuleSet } from "../../shared/world/chatRules";
import { ClassForm, KeepOrNot, missingIn } from "../ClassForm";

export function ClassSheet({
  start,
  set,
  sample,
  bot,
  fixedOrigin,
  onKeep,
  onClose,
}: {
  start: ChatClass;
  set: RuleSet;
  sample: Pick<Read, "kind" | "text" | "sender" | "origin">;
  bot: string;
  fixedOrigin: string | null;
  onKeep: (one: ChatClass) => void;
  onClose: () => void;
}) {
  const [one, setOne] = useState(start);
  const isNew = !set.classes.some(({ id }) => id === start.id);
  const missing = missingIn(one, set.classes);
  return (
    <Sheet
      name="class-sheet"
      title={isNew ? "A new class" : `Class “${start.name}”`}
      onClose={onClose}
      footer={
        <KeepOrNot
          keep={isNew ? "Add the class" : "Save"}
          disabled={missing !== null}
          onKeep={() => onKeep({ ...one, name: one.name.trim() })}
          onNot={onClose}
        />
      }
    >
      <ClassForm
        one={one}
        sample={sample}
        bot={bot}
        fixedOrigin={fixedOrigin}
        problem={one.name.trim() === "" ? null : missing}
        onChange={setOne}
      />
    </Sheet>
  );
}
