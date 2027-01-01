// A copy of the app's own (packages/ui/src/features/scripts/complete.ts), for the prototype.
// The editor's completion, from the generated description alone:
// - after a game object's dot, its members, each with its signature and summary; a method's
//   parameters become fields to fill in (`hold_for(ms)`), and after `keys.forward.` an input's;
// - after a call that answers a map, the map's keys: `menu.slot(13).` offers a slot's fields,
//   `clock.local(zone).` a time's;
// - `on_` at a line's start, or after `fn `, offers each hook with its parameters and an empty
//   body (`fn on_join(first) { }`);
// - any other name offers the game objects.
// Nothing inside a comment or a text. Pure but for CodeMirror's types.
import {
  type Completion,
  type CompletionContext,
  type CompletionResult,
  snippetCompletion,
} from "@codemirror/autocomplete";
import { syntaxTree } from "@codemirror/language";

import type { ScriptApiMember } from "../../../../packages/ui/src/generated/ScriptApiMember";
import {
  type ChainPart,
  editedNow,
  GAME_OBJECTS,
  hooksNow,
  objectNamed,
  resolveCalls,
} from "./api";

/**
 * The chain before a dot at the end of `before`: `keys.forward.` is `keys`, `forward`;
 * `menu.slot(13).` is `menu`, then `slot` called. A call's arguments may hold no parentheses of
 * their own.
 */
function chainBefore(before: string): ChainPart[] | null {
  const match = /((?:[A-Za-z_]\w*\s*(?:\([^()]*\)\s*)?\.\s*)+)$/.exec(before);
  if (match?.[1] === undefined) {
    return null;
  }
  return [...match[1].matchAll(/([A-Za-z_]\w*)\s*(\([^()]*\))?\s*\./g)].map((part) => ({
    name: part[1] ?? "",
    called: part[2] !== undefined,
  }));
}

/** A snippet's text for `signature`: each parameter a field, `hold_for(${ms})`. */
function callTemplate(signature: string): string {
  return signature.replace(/\(([^)]*)\)/, (_, parameters: string) => {
    const fields = parameters
      .split(",")
      .map((parameter) => parameter.trim())
      .filter((parameter) => parameter !== "")
      .map((parameter) => `\${${parameter}}`);
    return `(${fields.join(", ")})`;
  });
}

/** `member` as an option after a dot: a method with its signature beside it, a value without. */
function memberOption(member: ScriptApiMember): Completion {
  const common = { label: member.name, info: member.summary };
  return member.kind === "method"
    ? snippetCompletion(callTemplate(member.signature), {
        ...common,
        detail: member.signature,
        type: "method",
      })
    : { ...common, type: "property" };
}

/** A hook as an option: its definition with its parameters and an empty body. */
function hookOption(hook: ScriptApiMember, afterFn: boolean): Completion {
  const definition = afterFn ? hook.signature.replace(/^fn /, "") : hook.signature;
  return snippetCompletion(`${definition} {\n\t\${}\n}`, {
    label: hook.name,
    detail: hook.signature,
    info: hook.summary,
    type: "function",
  });
}

/** Inside `chat.send("…` and its like: the keys the job declares. */
function keysAt(context: CompletionContext): CompletionResult | null {
  const made = editedNow();
  const typed = context.matchBefore(/\b(?:chat|menu|sign|status|count)\.\w+\("\w*/);
  const [, object, method] = /^(\w+)\.(\w+)/.exec(typed?.text ?? "") ?? [];
  if (made === null || typed === null) {
    return null;
  }
  const keys =
    object === "status"
      ? made.says.map((one) => ({ label: one.key, detail: one.text }))
      : object === "count"
        ? made.counts.map((one) => ({ label: one.key, detail: one.label }))
        : object === "sign"
          ? made.signs.map((one) => ({ label: one.key, detail: one.lines[0] }))
          : method === "expect"
            ? made.replies
                .filter((one) => !one.always)
                .map((one) => ({ label: one.key, detail: one.text }))
            : method === "send" || method === "rename"
              ? made.messages.map((one) => ({ label: one.key, detail: one.text }))
              : [];
  return { from: typed.from + typed.text.lastIndexOf('"') + 1, options: keys, validFor: /^\w*$/ };
}

/** The editor's completions at `context`; see the module comment. */
export function scriptCompletions(context: CompletionContext): CompletionResult | null {
  const named = keysAt(context);
  if (named !== null) {
    return named;
  }
  const node = syntaxTree(context.state).resolveInner(context.pos, -1);
  if (node.name === "comment" || node.name === "string") {
    return null;
  }
  const word = context.matchBefore(/[A-Za-z_]\w*/);
  const from = word?.from ?? context.pos;
  const line = context.state.doc.lineAt(context.pos);
  const before = line.text.slice(0, from - line.from);

  const chain = chainBefore(before);
  if (chain !== null) {
    const object = resolveCalls(chain);
    return object === undefined
      ? null
      : { from, options: object.members.map(memberOption), validFor: /^\w*$/ };
  }
  const typed = word?.text ?? "";
  if (typed.startsWith("on")) {
    const afterFn = /\bfn\s+$/.test(before);
    if (afterFn || /^\s*$/.test(before)) {
      return {
        from,
        options: hooksNow().map((hook) => hookOption(hook, afterFn)),
        validFor: /^\w*$/,
      };
    }
  }
  if (word === null && !context.explicit) {
    return null;
  }
  return {
    from,
    options: [...GAME_OBJECTS].map((name) => ({
      label: name,
      type: "variable",
      info: objectNamed(name)?.summary ?? "",
    })),
    validFor: /^\w*$/,
  };
}
