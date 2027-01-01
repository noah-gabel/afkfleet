// The five tasks to try, under the prototype's bar and outside the app, so nobody takes them for a part of it.
import { XIcon } from "lucide-react";
import { TASK_IDS, TASKS, type TaskId } from "./tasks";

export function TaskStrip({
  task,
  onTask,
}: {
  task: TaskId;
  /** Opens a task, which starts the app anew for it; null puts them away and leaves the app as it is. */
  onTask: (task: TaskId | null) => void;
}) {
  const { text, done } = TASKS[task];
  return (
    <section
      data-slot="task"
      aria-label={`Task ${task} of ${TASK_IDS.length}`}
      className="flex shrink-0 items-center gap-4 border-t border-frame-accent bg-frame px-3 py-2 text-sm text-frame-foreground"
    >
      <ol aria-label="Tasks" className="flex shrink-0 gap-1">
        {TASK_IDS.map((one) => (
          <li key={one}>
            <button
              type="button"
              aria-label={`Task ${one}: ${TASKS[one].name}`}
              aria-current={one === task ? "step" : undefined}
              title={TASKS[one].name}
              onClick={() => onTask(one)}
              className="size-7 rounded-full border border-frame-muted font-semibold hover:bg-frame-accent aria-[current=step]:bg-frame-foreground aria-[current=step]:text-frame"
            >
              {one}
            </button>
          </li>
        ))}
      </ol>
      <p className="min-w-0 flex-1 leading-snug">
        {text} <span className="text-frame-muted">Done when {done}</span>
      </p>
      <button
        type="button"
        aria-label="Put the tasks away"
        title="Put the tasks away"
        onClick={() => onTask(null)}
        className="inline-flex size-7 shrink-0 items-center justify-center rounded-md hover:bg-frame-accent"
      >
        <XIcon aria-hidden className="size-4" />
      </button>
    </section>
  );
}
