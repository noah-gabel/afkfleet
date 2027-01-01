// What's wrong with a script, as its author types: what the reader finds, a part that isn't there, and every
// name the job doesn't declare. The app asks its own compiler instead (`check_script`).
import { type Diagnostic, linter } from "@codemirror/lint";
import type { EditorView } from "@codemirror/view";
import {
  type Block,
  type Expr,
  type Mistake,
  type Program,
  read,
  type Statement,
} from "../rhai/parse";
import type { Made } from "../types";
import { describeTo, editedNow } from "./api";
import { memberProblems } from "./members";
import { markAt, offsetOf, placeOf } from "./places";

const DELAY_MS = 350;

/** What's wrong with `made`'s script, in the text's order. */
export function problemsOf(made: Made): readonly Mistake[] {
  describeTo(made);
  const text = made.script;
  const lines = text.split("\n");
  const at = (offset: number): { line: number; column: number } => {
    let left = offset;
    for (const [n, line] of lines.entries()) {
      if (left <= line.length) {
        return { line: n + 1, column: [...line.slice(0, left)].length + 1 };
      }
      left -= line.length + 1;
    }
    return { line: lines.length, column: 1 };
  };
  const got = read(text);
  const found: Mistake[] =
    "mistake" in got
      ? [got.mistake]
      : [...noSuchPart(got.program), ...noPartFor(got.program, made)];
  for (const { from, message } of memberProblems(text, {
    messages: made.messages.map(({ key }) => key),
    replies: made.replies.filter(({ always }) => !always).map(({ key }) => key),
    signs: made.signs.map(({ key }) => key),
  })) {
    found.push({ ...at(from), message });
  }
  return found.toSorted((one, other) => one.line - other.line || one.column - other.column);
}

/** A quick action that runs the script, and no part for it; a task nothing begins. */
function noPartFor(program: Program, made: Made): Mistake[] {
  const wants = [
    ...(made.id.startsWith("task:") ? (["on_run"] as const) : []),
    ...(made.actions.some(({ runs }) => runs.do === "part") ? (["on_press"] as const) : []),
  ];
  return wants
    .filter((name) => !program.has(name))
    .map((name) => ({
      line: 1,
      column: 1,
      message:
        name === "on_run"
          ? "Nothing begins it: a background task needs fn on_run() { … }."
          : "A quick action runs the script, which has no fn on_press(key) { … } yet.",
    }));
}

/** Every call of a part that isn't there. */
function noSuchPart(program: Program): Mistake[] {
  const found: Mistake[] = [];
  const expr = (one: Expr): void => {
    switch (one.is) {
      case "call":
        if (one.of.is === "name" && !program.has(one.of.name)) {
          const { name, line, column } = one.of;
          found.push({ line, column, message: `There's no part called ${name}.` });
        } else {
          expr(one.of);
        }
        one.args.forEach(expr);
        break;
      case "text":
        for (const part of one.parts) {
          if (typeof part !== "string") {
            expr(part);
          }
        }
        break;
      case "list":
        one.items.forEach(expr);
        break;
      case "map":
        for (const [, each] of one.entries) {
          expr(each);
        }
        break;
      case "member":
      case "not":
      case "minus":
        expr(one.of);
        break;
      case "index":
        expr(one.of);
        expr(one.at);
        break;
      case "both":
        expr(one.left);
        expr(one.right);
        break;
      case "if":
        expr(one.test);
        block(one.then);
        block(one.other ?? []);
        break;
      case "switch":
        expr(one.of);
        for (const { does } of one.cases) {
          expr(does);
        }
        break;
      case "block":
        block(one.body);
    }
  };
  const statement = (one: Statement): void => {
    switch (one.is) {
      case "let":
      case "return":
        if (one.value !== null) {
          expr(one.value);
        }
        break;
      case "set":
        expr(one.to);
        expr(one.value);
        break;
      case "do":
        expr(one.what);
        break;
      case "while":
        if (one.test !== null) {
          expr(one.test);
        }
        block(one.body);
        break;
      case "for":
        expr(one.of);
        block(one.body);
    }
  };
  const block = (body: Block): void => body.forEach(statement);
  for (const { body } of program.values()) {
    block(body);
  }
  return found;
}

/** The marks in the editor. */
export const marks = linter(
  (view: EditorView): Diagnostic[] => {
    const made = editedNow();
    const { doc } = view.state;
    return made === null
      ? []
      : problemsOf({ ...made, script: doc.toString() }).map(({ line, column, message }) => ({
          ...markAt(doc, offsetOf(doc, line, column)),
          severity: "error",
          message,
        }));
  },
  { delay: DELAY_MS },
);
export { offsetOf, placeOf };
