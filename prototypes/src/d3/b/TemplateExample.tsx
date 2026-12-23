// Option B in the Workshop: the declaration of one of alex's templates, and the form the app draws from
// it, with alex's own labels on it.
import { useWorld } from "../../shared/world/world";
import { Declared } from "../shared/Declared";
import { Counters } from "../shared/Doing";
import { Fields } from "./TemplateForm";
import { PLAIN_TEMPLATES, templateOf, valuesOf } from "./templates";

export function TemplateExample() {
  const { world } = useWorld();
  const template = templateOf("cobble-gen");
  const [bot] = world.bots;
  return (
    <Declared
      declaration={{
        name: template.name,
        about: template.about,
        settings: [
          { label: "Pos", kind: "a position", starts: "not set" },
          { label: "Break delay", kind: "a number, ticks", starts: "4" },
          { label: "Tool slot", kind: "a number, 0-8", starts: "0" },
          { label: "Stop at dura", kind: "a number, %", starts: "5" },
        ],
        counters: ["Blocks"],
      }}
    >
      <p className="text-[0.8rem] text-muted-foreground">Under “Choose a template”:</p>
      <div className="flex flex-col gap-0.5 rounded-lg border bg-card p-3">
        <span className="font-semibold">{template.name}</span>
        <span className="text-muted-foreground">{template.about}</span>
      </div>
      <p className="text-[0.8rem] text-muted-foreground">Its form, with your labels:</p>
      <div className="rounded-lg border p-3">
        {bot === undefined ? null : (
          <Fields
            bot={bot}
            fields={template.fields}
            values={valuesOf(PLAIN_TEMPLATES, template)}
            missing={[]}
            onChange={() => {}}
          />
        )}
      </div>
      <p className="text-[0.8rem] text-muted-foreground">On the bot's page, while it runs:</p>
      <div className="flex flex-col gap-2 rounded-lg border p-3">
        <span className="font-semibold">Template: {template.name}</span>
        <span>{template.status}</span>
        <Counters all={[{ label: "Blocks", value: "24.310" }]} />
      </div>
    </Declared>
  );
}
