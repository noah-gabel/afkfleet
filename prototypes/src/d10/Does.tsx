// "What it does": the steps, or the script with everything it may send and read, and what's wrong with it.
import { BookOpenIcon, CheckIcon, EyeIcon, FileCodeIcon, TriangleAlertIcon } from "lucide-react";
import { type Ref, useImperativeHandle, useRef, useState } from "react";
import { useIsCompact } from "../frame/window";
import { Help } from "../shared/Help";
import { Sheet } from "../shared/Sheet";
import { Button, cx } from "../shared/ui";
import { Sees } from "../today/Sees";
import { asScript } from "./asScript";
import { type Declared, DeclaredSheet } from "./Declares";
import { Editor, type EditorHandle } from "./editor/Editor";
import { KEYBOARD_HINT } from "./editor/texts";
import { fitOfMade } from "./fit";
import type { FormOf } from "./PartForm";
import { settingsIn } from "./parts";
import { ExamplesSheet, ReferenceSheet } from "./Reference";
import type { Mistake } from "./rhai/parse";
import { StepsRoom } from "./Steps";
import type { Made } from "./types";

export function Does({
  mistakes,
  ranOn,
  isNew,
  ref,
  ...form
}: FormOf & {
  mistakes: readonly Mistake[];
  /** It was never saved. */
  isNew: boolean;
  /** A Bedrock bot of the fleet has done it. */
  ranOn: boolean;
  ref?: Ref<EditorHandle>;
}) {
  const { made, change } = form;
  const [turning, setTurning] = useState(false);
  return (
    <>
      {made.does === "steps" ? (
        <StepsRoom {...form} onTurn={() => setTurning(true)} />
      ) : (
        <ScriptRoom
          {...form}
          mistakes={mistakes}
          ranOn={ranOn}
          {...(ref === undefined ? {} : { ref })}
        />
      )}
      {turning ? (
        <Sheet
          name="turn-sheet"
          title="Turn it into a script"
          onClose={() => setTurning(false)}
          footer={
            <>
              <Button variant="outline" onClick={() => setTurning(false)}>
                Cancel
              </Button>
              <Button
                className="flex-1"
                onClick={() => {
                  setTurning(false);
                  change(asScript);
                }}
              >
                Turn it into a script
              </Button>
            </>
          }
        >
          <p>It does the same as before, written as a script you can change.</p>
          <p className="text-muted-foreground">
            {isNew
              ? "There's no way back to steps."
              : "There's no way back to steps, except “Leave the changes” until you save."}
          </p>
          <pre className="rounded-md bg-console-bg p-3 font-mono text-xs leading-5 whitespace-pre-wrap text-console-fg">
            {asScript(made).script}
          </pre>
        </Sheet>
      ) : null}
    </>
  );
}

const LISTS: readonly { of: Declared; name: string; many: (made: Made) => number | null }[] = [
  { of: "messages", name: "Messages", many: ({ messages }) => messages.length },
  { of: "replies", name: "Chat lines", many: ({ replies }) => replies.length },
  { of: "signs", name: "Signs", many: ({ signs }) => signs.length },
  { of: "safety", name: "Limits", many: () => null },
];

function ScriptRoom({
  mistakes,
  ranOn,
  ref,
  ...form
}: FormOf & { mistakes: readonly Mistake[]; ranOn: boolean; ref?: Ref<EditorHandle> }) {
  const { made, change } = form;
  const editor = useRef<EditorHandle>(null);
  const isCompact = useIsCompact();
  const [open, setOpen] = useState<Declared | "reference" | "examples" | "sees" | null>(null);
  useImperativeHandle(ref, () => ({
    goTo: (line, column) => editor.current?.goTo(line, column),
    insert: (text) => editor.current?.insert(text),
  }));
  const settings = settingsIn(made);
  const fit = fitOfMade(made, ranOn);
  return (
    <div data-name="script-room" className="flex flex-col gap-2.5">
      <div className="flex flex-wrap items-center gap-1.5">
        {LISTS.map(({ of, name, many }) => {
          const count = many(made);
          return (
            <Button
              key={of}
              data-name={`open-${of}`}
              variant="outline"
              size="sm"
              onClick={() => setOpen(of)}
            >
              {name}
              {count === null ? null : (
                <span className="font-mono text-muted-foreground">{count}</span>
              )}
            </Button>
          );
        })}
        <span className="ml-auto flex flex-wrap gap-1.5">
          <Button data-name="open-sees" variant="ghost" size="sm" onClick={() => setOpen("sees")}>
            <EyeIcon aria-hidden />
            What a bot sees
          </Button>
          <Button variant="ghost" size="sm" onClick={() => setOpen("examples")}>
            <FileCodeIcon aria-hidden />
            Examples
          </Button>
          <Button
            data-name="look-it-up"
            variant="ghost"
            size="sm"
            onClick={() => setOpen("reference")}
          >
            <BookOpenIcon aria-hidden />
            Look it up
          </Button>
        </span>
      </div>
      <div className={cx("flex", isCompact ? "h-76" : "h-[29rem] @min-[100rem]/app:h-[44rem]")}>
        <Editor
          key={made.id}
          ref={editor}
          made={made}
          readOnly={false}
          onChange={(script) => change((one) => ({ ...one, script }))}
        />
      </div>
      {settings.length === 0 ? null : (
        <div className="flex flex-wrap items-center gap-1.5">
          <span className="text-note text-muted-foreground">Your settings:</span>
          {settings.map(({ key, label }) => (
            <button
              key={key}
              type="button"
              data-name="setting-chip"
              aria-label={`Put settings.${key} into the script: ${label}`}
              onClick={() => editor.current?.insert(`settings.${key}`)}
              className="h-6.5 rounded-lg border control-plain px-2 font-mono text-xs"
            >
              {key}
            </button>
          ))}
        </div>
      )}
      <div className="flex flex-wrap items-start gap-x-6 gap-y-2">
        <div data-name="mistakes" role="status" className="min-w-0 flex-1 basis-72">
          {mistakes.length === 0 ? (
            <p className="flex items-center gap-1.5 text-muted-foreground">
              <CheckIcon aria-hidden className="size-4 text-success" />
              No mistakes found
            </p>
          ) : (
            <ul className="flex flex-col">
              {mistakes.slice(0, 5).map(({ line, column, message }) => (
                <li key={`${line} ${column} ${message}`}>
                  <button
                    type="button"
                    data-name="mistake"
                    onClick={() => editor.current?.goTo(line, column)}
                    className="flex items-start gap-1.5 rounded-md py-0.5 pr-2 text-left hover:bg-accent"
                  >
                    <TriangleAlertIcon
                      aria-hidden
                      className="mt-0.5 size-4 shrink-0 text-destructive"
                    />
                    <span>
                      <span className="font-semibold">Line {line}:</span> {message}
                    </span>
                  </button>
                </li>
              ))}
              {mistakes.length > 5 ? (
                <li className="text-note text-muted-foreground">and {mistakes.length - 5} more</li>
              ) : null}
            </ul>
          )}
        </div>
        <span className="flex items-center gap-1 text-note text-muted-foreground">
          <span data-name="bedrock-fit">
            {fit.is === "works"
              ? "Works for Java and Bedrock bots"
              : fit.is === "not"
                ? "For Java bots only"
                : "For Java bots. Not known for Bedrock"}
          </span>
          <Help about="Who can run it">
            {fit.is === "works" ? fit.how : fit.is === "not" ? fit.needs : fit.why} The app reads
            that from the script. Every machine of this fleet is new enough to run it.
          </Help>
          <Help about="Keys in the editor">{KEYBOARD_HINT}</Help>
        </span>
      </div>
      {open === null ? null : open === "reference" ? (
        <ReferenceSheet
          onClose={() => setOpen(null)}
          onInsert={(text) => {
            setOpen(null);
            requestAnimationFrame(() => editor.current?.insert(text));
          }}
        />
      ) : open === "examples" ? (
        <ExamplesSheet
          made={made}
          onClose={() => setOpen(null)}
          onTake={(next) => {
            setOpen(null);
            change(() => next);
          }}
        />
      ) : open === "sees" ? (
        <Sees bot={null} onClose={() => setOpen(null)} />
      ) : (
        <DeclaredSheet {...form} of={open} onClose={() => setOpen(null)} />
      )}
    </div>
  );
}
