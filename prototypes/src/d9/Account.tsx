// What a job types on the account because of the preset its bot goes by, and the note on the server's own
// rules: they stand where a job is set on a bot (D9-3).
import { ArrowDownLeftIcon, ArrowUpRightIcon, ScaleIcon } from "lucide-react";
import { knownTo, nameOfPreset } from "../shared/world/known";
import { RULES_NOTE } from "../shared/world/presets";
import type { Bot } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { ONLY_THE_NAME, useSeesInside } from "./inside";
import { readFor, type Typing, typedBy } from "./words";

/** `kind` null: no job is chosen yet, so there's only the note. */
export function Types({ bot, kind }: { bot: Bot; kind: Typing | null }) {
  const { world } = useWorld();
  const sees = useSeesInside()(bot);
  if (kind === null) {
    return <RulesNote />;
  }
  const typed = typedBy(knownTo(world, bot), kind);
  if (typed.length === 0) {
    return null;
  }
  const title = `What it types on ${bot.sharedBy === null ? "your" : `${bot.sharedBy}'s`} account`;
  // The commands are what's in the preset, and that's only for who manages the bot (D9-9).
  if (!sees) {
    return (
      <section data-name="types-on-account" className="flex w-full flex-col gap-2 rule-t pt-3">
        <h3 className="text-note font-semibold">{title}</h3>
        <p data-name="only-the-name" className="text-muted-foreground">
          What its preset “{nameOfPreset(world, bot)}” says. {ONLY_THE_NAME}
        </p>
        <RulesNote />
      </section>
    );
  }
  return (
    <section data-name="types-on-account" className="flex w-full flex-col gap-2 rule-t pt-3">
      <h3 className="text-note font-semibold">{title}</h3>
      <ul className="flex flex-col gap-1">
        {typed.map(({ command, does }) => (
          <li key={command} className="flex items-start gap-2">
            <ArrowUpRightIcon aria-hidden className="mt-0.5 size-4 shrink-0 text-primary" />
            <span>
              <span className="font-mono font-semibold">{command}</span> {does}
            </span>
          </li>
        ))}
        <li className="flex items-start gap-2">
          <ArrowDownLeftIcon aria-hidden className="mt-0.5 size-4 shrink-0 text-success" />
          <span>It reads {readFor(kind)}.</span>
        </li>
      </ul>
      <RulesNote />
    </section>
  );
}

/** What every preset says about its server's own rules. */
export function RulesNote() {
  return (
    <p data-name="rules-note" className="flex items-start gap-2 font-semibold">
      <ScaleIcon aria-hidden className="mt-0.5 size-4 shrink-0 text-warning" />
      {RULES_NOTE}
    </p>
  );
}
