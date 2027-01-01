// The script editor: the app's own CodeMirror, in the redesign's frame. The app mounts it in a shadow root for
// its CSP; here it stands in the page.
import { Compartment, EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { type Ref, useEffect, useImperativeHandle, useRef } from "react";
import type { Made } from "../types";
import { describeTo } from "./api";
import { offsetOf } from "./places";
import { scriptExtensions } from "./setup";
import "./editor.css";

export interface EditorHandle {
  /** Puts the cursor on a place and shows it. */
  goTo: (line: number, column: number) => void;
  /** Types `text` where the cursor is. */
  insert: (text: string) => void;
}

export function Editor({
  made,
  readOnly,
  onChange,
  ref,
}: {
  made: Made;
  readOnly: boolean;
  onChange: (script: string) => void;
  ref?: Ref<EditorHandle>;
}) {
  const host = useRef<HTMLDivElement>(null);
  const view = useRef<EditorView | null>(null);
  const changed = useRef(onChange);
  changed.current = onChange;
  const lock = useRef(new Compartment());
  describeTo(made);
  const first = useRef({ script: made.script, name: made.name });
  useEffect(() => {
    if (host.current === null) {
      return;
    }
    const editor = new EditorView({
      parent: host.current,
      state: EditorState.create({
        doc: first.current.script,
        extensions: [
          scriptExtensions(`The script of ${first.current.name}`),
          lock.current.of([]),
          EditorView.updateListener.of((update) => {
            if (update.docChanged) {
              changed.current(update.state.doc.toString());
            }
          }),
        ],
      }),
    });
    view.current = editor;
    return () => {
      view.current = null;
      editor.destroy();
    };
  }, []);
  // An example, or the last version: the text comes from outside.
  useEffect(() => {
    const editor = view.current;
    if (editor !== null && editor.state.doc.toString() !== made.script) {
      editor.dispatch({
        changes: { from: 0, to: editor.state.doc.length, insert: made.script },
      });
    }
  }, [made.script]);
  useEffect(() => {
    view.current?.dispatch({
      effects: lock.current.reconfigure(EditorState.readOnly.of(readOnly)),
    });
  }, [readOnly]);
  useImperativeHandle(ref, () => ({
    goTo: (line, column) => {
      const editor = view.current;
      if (editor !== null) {
        const anchor = offsetOf(editor.state.doc, line, column);
        editor.dispatch({
          selection: { anchor },
          effects: EditorView.scrollIntoView(anchor, { y: "center" }),
        });
        editor.focus();
      }
    },
    insert: (text) => {
      const editor = view.current;
      if (editor !== null) {
        editor.dispatch(editor.state.replaceSelection(text));
        editor.focus();
      }
    },
  }));
  return (
    <div
      ref={host}
      data-name="script-editor"
      className="editor-box min-h-0 min-w-0 flex-1 overflow-hidden"
    />
  );
}
