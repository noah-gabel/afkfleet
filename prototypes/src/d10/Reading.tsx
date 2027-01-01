// A job somebody else made, for an Admin: what it is and what it does, to read and to copy. Only who made it and the
// Owner change a shared job, as the server has it today.
import { Panel } from "../shared/ui";
import type { Bot } from "../shared/world/types";
import { Preview } from "./preview";
import type { Made, Step } from "./types";
import { stepWords } from "./words";

export function ReadFriends({ made, bot }: { made: Made; bot: Bot }) {
  return (
    <div data-name="read-friends" className="max-w-[32rem]">
      <Preview key={made.id} made={made} bot={bot} />
    </div>
  );
}

const PARTS: readonly { of: keyof Made["steps"]; title: string }[] = [
  { of: "join", title: "When it joins" },
  { of: "online", title: "While it's online" },
  { of: "respawn", title: "After it died and is back" },
];

export function ReadDoes({ made }: { made: Made }) {
  return (
    <div data-name="read-does" className="flex max-w-[44rem] flex-col gap-cards">
      {made.does === "steps" ? (
        PARTS.map(({ of, title }) => (
          <Panel key={of} name={`read-${of}`} title={title}>
            <StepList all={made.steps[of]} />
          </Panel>
        ))
      ) : (
        <>
          {made.messages.length === 0 ? null : (
            <Texts title="What it may type" all={made.messages.map(({ text }) => text)} />
          )}
          {made.replies.length === 0 ? null : (
            <Texts title="Chat lines it reads" all={made.replies.map(({ text }) => text)} />
          )}
          {made.signs.length === 0 ? null : (
            <Texts
              title="Signs it writes"
              all={made.signs.map(({ lines }) => lines.filter((line) => line !== "").join(" / "))}
            />
          )}
          <Panel name="read-script" title="The script">
            {/* It can be long, so it scrolls by itself, and the keyboard reaches it. */}
            <section
              aria-label="The script"
              // biome-ignore lint/a11y/noNoninteractiveTabindex: what scrolls is a stop of the Tab key
              tabIndex={0}
              className="max-h-[28rem] overflow-auto rounded-md bg-console-bg p-3"
            >
              <pre className="font-mono text-xs leading-5 text-console-fg select-text">
                {made.script}
              </pre>
            </section>
          </Panel>
        </>
      )}
    </div>
  );
}

function StepList({ all }: { all: readonly Step[] }) {
  return all.length === 0 ? (
    <p className="text-muted-foreground">Nothing.</p>
  ) : (
    <ol className="flex flex-col gap-1">
      {all.map((step) => (
        <li key={step.id}>{stepWords(step)}</li>
      ))}
    </ol>
  );
}

function Texts({ title, all }: { title: string; all: readonly string[] }) {
  return (
    <Panel name="read-texts" title={title}>
      <ul className="flex flex-col gap-1">
        {all.map((text) => (
          <li key={text} className="font-mono text-xs select-text">
            {text}
          </li>
        ))}
      </ul>
    </Panel>
  );
}
