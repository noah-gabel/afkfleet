// "Choose a template": the list of one kind of templates by who made them, and the chosen one's form.
import { ChevronRightIcon } from "lucide-react";
import { useState } from "react";
import { NoPreset, PresetOff } from "../../shared/PresetOff";
import { usePreset } from "../../shared/preset";
import { Sheet } from "../../shared/Sheet";
import type { Bot } from "../../shared/world/types";
import type { TemplateSetup, Values } from "../own";
import { TemplateForm } from "./TemplateForm";
import { TEMPLATES, type Template, templateOf, valuesOf } from "./templates";

const GROUPS: readonly { author: Template["author"]; title: string }[] = [
  { author: "HugoSMP preset", title: "HugoSMP preset" },
  { author: "afkfleet", title: "Comes with afkfleet" },
  { author: "alex", title: "From the Workshop, by alex" },
];

/** `title`: before the bot's name. */
const TITLES: Record<Template["kind"], { title: string; without: string; why: string }> = {
  main: {
    title: "Choose a template for",
    without: "The templates that sell and auction",
    why: "for the templates that sell and auction",
  },
  background: {
    title: "Add a background template to",
    without: "Paying out and buying spawners",
    why: "to pay out and to buy spawners",
  },
  quick: {
    title: "Add a quick action to",
    without: "Quick actions",
    why: "to sell and pay out",
  },
};

export function ChooseTemplate({
  bot,
  kind,
  setup,
  submit,
  onChoose,
  onClose,
}: {
  bot: Bot;
  kind: Template["kind"];
  setup: TemplateSetup;
  submit: string;
  onChoose: (template: Template, values: Values) => void;
  onClose: () => void;
}) {
  const preset = usePreset()(bot);
  const [open, setOpen] = useState<string | null>(null);
  const added = [setup.template, ...setup.background.map((one) => one.template), ...setup.quick];
  if (open !== null) {
    const template = templateOf(open);
    return (
      <TemplateForm
        key={open}
        bot={bot}
        template={template}
        values={valuesOf(setup, template)}
        submit={submit}
        onSubmit={(values) => onChoose(template, values)}
        onBack={() => setOpen(null)}
        onClose={onClose}
      />
    );
  }
  const offered = TEMPLATES.filter(
    (one) => one.kind === kind && (preset === "on" || !one.needsPreset),
  );
  const { title, without, why } = TITLES[kind];
  return (
    <Sheet name="template-choices" title={`${title} ${bot.name}`} wide onClose={onClose}>
      {GROUPS.map((group) => {
        const templates = offered.filter((one) => one.author === group.author);
        return templates.length === 0 ? null : (
          <section key={group.author} aria-label={group.title} className="flex flex-col gap-1.5">
            <h3 className="text-note font-semibold text-muted-foreground">{group.title}</h3>
            <ul className="overflow-hidden rule-y surface-list">
              {templates.map((one) => {
                const has = added.includes(one.id);
                return (
                  <li key={one.id}>
                    <button
                      type="button"
                      data-name="template-choice"
                      disabled={has && kind !== "main"}
                      onClick={() => setOpen(one.id)}
                      className="flex w-full items-center gap-3 p-3 text-left -outline-offset-2 hover:bg-accent disabled:opacity-60 disabled:hover:bg-transparent"
                    >
                      <span className="flex min-w-0 flex-1 flex-col gap-0.5">
                        <span className="font-semibold">
                          {one.name}
                          {has ? (
                            <span className="font-normal text-muted-foreground">
                              {kind === "main" ? " · runs now" : " · added"}
                            </span>
                          ) : null}
                        </span>
                        <span className="text-muted-foreground">{one.about}</span>
                      </span>
                      <ChevronRightIcon
                        aria-hidden
                        className="size-4 shrink-0 text-muted-foreground"
                      />
                    </button>
                  </li>
                );
              })}
            </ul>
          </section>
        );
      })}
      {preset === "off" ? <PresetOff bot={bot} why={why} /> : null}
      {preset === "none" ? <NoPreset bot={bot} what={without} /> : null}
    </Sheet>
  );
}
