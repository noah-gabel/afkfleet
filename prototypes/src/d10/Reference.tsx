// What a script can say, to look up and to put in: the app's own description of it, this job's settings first. And
// the examples a script can begin from.
import { ChevronRightIcon, SearchIcon } from "lucide-react";
import { useState } from "react";
import type { ScriptApiObject } from "../../../packages/ui/src/generated/ScriptApiObject";
import { INPUT } from "../d3/shared/fields";
import { Sheet } from "../shared/Sheet";
import { Button, cx } from "../shared/ui";
import { EXAMPLES, reference } from "./editor/api";
import type { Made } from "./types";

/** What's typed for `member` of `of`. */
const codeOf = (
  of: ScriptApiObject,
  { kind, signature }: ScriptApiObject["members"][number],
): string =>
  of.kind === "hooks"
    ? `${signature} {\n    \n}\n`
    : of.kind === "value"
      ? signature
      : `${of.name}.${signature}${kind === "method" ? ";" : ""}`;

export function ReferenceSheet({
  onInsert,
  onClose,
}: {
  onInsert: (text: string) => void;
  onClose: () => void;
}) {
  const [search, setSearch] = useState("");
  const [open, setOpen] = useState<string | null>(null);
  const all = reference();
  const wanted = search.trim().toLowerCase();
  const shown = all.find(({ name }) => name === open);
  const found =
    wanted === ""
      ? []
      : all.flatMap((of) =>
          of.members
            .filter(({ signature, summary }) =>
              `${of.name}.${signature} ${summary}`.toLowerCase().includes(wanted),
            )
            .map((member) => ({ of, member })),
        );
  return (
    <Sheet name="reference" title={shown?.name ?? "Look it up"} wide onClose={onClose}>
      {shown === undefined ? (
        <>
          <span className="relative">
            <SearchIcon
              aria-hidden
              className="absolute top-2 left-2.5 size-4 text-muted-foreground"
            />
            <input
              type="search"
              aria-label="Look for"
              placeholder="chat, every, count…"
              value={search}
              onChange={({ target }) => setSearch(target.value)}
              className={cx(INPUT, "w-full pl-8")}
            />
          </span>
          {wanted === "" ? (
            <ul className="rule-y surface-nest">
              {all.map(({ name, summary }) => (
                <li key={name}>
                  <button
                    type="button"
                    data-name="reference-row"
                    onClick={() => setOpen(name)}
                    className="flex w-full items-center gap-3 px-3 py-2 text-left -outline-offset-2 hover:bg-accent"
                  >
                    <code className="w-20 shrink-0 font-mono text-note font-semibold">{name}</code>
                    <span className="min-w-0 flex-1 truncate text-note text-muted-foreground">
                      {summary}
                    </span>
                    <ChevronRightIcon
                      aria-hidden
                      className="size-4 shrink-0 text-muted-foreground"
                    />
                  </button>
                </li>
              ))}
            </ul>
          ) : found.length === 0 ? (
            <p className="text-muted-foreground">Nothing is called that.</p>
          ) : (
            <Members all={found.slice(0, 40)} onInsert={onInsert} />
          )}
        </>
      ) : (
        <>
          <Button
            variant="ghost"
            size="sm"
            className="-ml-1 self-start"
            onClick={() => setOpen(null)}
          >
            Everything
          </Button>
          <p className="text-muted-foreground">{shown.summary}</p>
          {shown.members.length === 0 ? (
            <p>Nothing yet. What you add under “Settings” stands here.</p>
          ) : (
            <Members
              all={shown.members.map((member) => ({ of: shown, member }))}
              onInsert={onInsert}
            />
          )}
        </>
      )}
    </Sheet>
  );
}

function Members({
  all,
  onInsert,
}: {
  all: readonly { of: ScriptApiObject; member: ScriptApiObject["members"][number] }[];
  onInsert: (text: string) => void;
}) {
  return (
    <ul className="rule-y surface-nest">
      {all.map(({ of, member }) => (
        <li key={`${of.name} ${member.name}`} className="flex items-center gap-3 px-3 py-2">
          <span className="flex min-w-0 flex-1 flex-col">
            <code className="font-mono text-note font-semibold break-words">
              {codeOf(of, member).split(" {")[0]}
            </code>
            <span className="text-note text-muted-foreground">{member.summary}</span>
          </span>
          <Button variant="ghost" size="sm" onClick={() => onInsert(codeOf(of, member))}>
            Put in
          </Button>
        </li>
      ))}
    </ul>
  );
}

/** One of the reference's examples in the place of the script, with what it sends and reads. */
function withExample(made: Made, { script }: (typeof EXAMPLES)[number]): Made {
  const values = (all: (typeof script.messages)[number]["values"]) =>
    all.map(({ name, type, min, max, places, options }) => ({
      name,
      is: type === "integer" ? ("whole" as const) : type,
      from: min ?? 0,
      to: max ?? 64,
      places: places ?? 2,
      words: options ?? [],
      setting: "",
    }));
  return {
    ...made,
    does: "script",
    script: script.source,
    messages: script.messages.map(({ key, text, values: all }) => ({
      key,
      text,
      values: values(all),
    })),
    replies: script.patterns.map(({ key, text, when, captures }) => ({
      key,
      text,
      always: when === "any_time",
      captures: captures.map(({ name, type, min, max, decimal_mark, options }) => ({
        name,
        is: type === "integer" ? ("whole" as const) : type,
        mark: decimal_mark === "," ? ("," as const) : ("." as const),
        from: min ?? 0,
        to: max ?? 1_000_000,
        words: options ?? [],
      })),
    })),
    signs: script.signs.map(({ key, lines, values: all }) => ({
      key,
      lines: [lines[0] ?? "", lines[1] ?? "", lines[2] ?? "", lines[3] ?? ""],
      values: values(all),
    })),
    safety: { ...made.safety, leash: script.leash, tool: script.tool_guard },
  };
}

export function ExamplesSheet({
  made,
  onTake,
  onClose,
}: {
  made: Made;
  onTake: (made: Made) => void;
  onClose: () => void;
}) {
  return (
    <Sheet name="examples" title="Begin from an example" onClose={onClose}>
      <p className="text-muted-foreground">
        It takes the place of your script, its messages and its lines. Ctrl+Z in the script brings
        the text back.
      </p>
      <ul className="rule-y surface-nest">
        {EXAMPLES.map((one) => (
          <li key={one.id} className="flex items-center gap-3 px-3 py-2">
            <span className="min-w-0 flex-1 font-semibold">{one.title}</span>
            <Button variant="outline" size="sm" onClick={() => onTake(withExample(made, one))}>
              Take it
            </Button>
          </li>
        ))}
      </ul>
    </Sheet>
  );
}
