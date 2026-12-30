// One class, made or changed in a sheet.
import { useState } from "react";
import { Sheet } from "../shared/Sheet";
import type { ChatClass, RuleSet } from "../shared/world/chatRules";
import type { ServerId } from "../shared/world/types";
import { ClassForm, KeepOrNot, missingIn, type Sample, tidied } from "./ClassForm";
import { ForWhom } from "./Would";

export function ClassSheet({
  start,
  set,
  sample,
  server,
  bot,
  onKeep,
  onClose,
}: {
  start: ChatClass;
  set: RuleSet;
  sample: Sample;
  server: ServerId;
  bot: string;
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
        <>
          <KeepOrNot
            keep={isNew ? "Add the class" : "Save"}
            disabled={missing !== null}
            onKeep={() => onKeep(tidied(one))}
            onNot={onClose}
          />
          <ForWhom server={server} />
        </>
      }
    >
      <ClassForm one={one} sample={sample} bot={bot} problem={missing} onChange={setOne} />
    </Sheet>
  );
}
