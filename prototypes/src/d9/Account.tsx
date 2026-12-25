// What a job types on the account because of the preset its bot goes by, and the note on the server's own
// rules: they stand where a job is set on a bot (D9-3).
import { ArrowDownLeftIcon, ArrowUpRightIcon, ScaleIcon } from "lucide-react";
import { useControls } from "../frame/rights";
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
  const controls = useControls()(bot);
  if (kind === null) {
    return <RulesNote />;
  }
  const typed = typedBy(knownTo(world, bot), kind);
  if (typed.length === 0) {
    return null;
  }
  const title = `What it types on ${bot.sharedBy === null ? "your" : `${bot.sharedBy}'s`} account`;
  // What's in the preset is only for who manages the bot (D9-9). Whoever sets a job on the account still
  // learns which commands it will type there, by their names and nothing more (D9-14).
  if (!sees) {
    const names = [...new Set(typed.map(({ command }) => command.split(/\s/)[0] ?? command))];
    return (
      <section data-name="types-on-account" className="flex w-full flex-col gap-2 rule-t pt-3">
        <h3 className="text-note font-semibold">{title}</h3>
        {controls ? (
          <p data-name="command-names" className="flex items-start gap-2">
            <ArrowUpRightIcon aria-hidden className="mt-0.5 size-4 shrink-0 text-primary" />
            <span className="font-mono font-semibold">{names.join(", ")}</span>
          </p>
        ) : null}
        <p data-name="only-the-name" className="text-muted-foreground">
          {controls ? "The rest is in" : "It's in"} its preset “{nameOfPreset(world, bot)}”.{" "}
          {ONLY_THE_NAME}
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
