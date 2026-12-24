// A job that broke, for who isn't its author (D3-12): one sentence that says what stopped and what to do,
// and a link that copies when, and the number an admin finds the reason under. Nothing of the job's
// insides is said here, or copied.
import { CheckIcon, CopyIcon, SearchIcon, TriangleAlertIcon } from "lucide-react";
import { useId, useState } from "react";
import { copyText } from "../../frame/copy";
import { useActivity } from "../../shared/activity";
import { faultWords } from "../../shared/bot/Problem";
import { timeOfDay } from "../../shared/format";
import { useShell } from "../../shared/shell";
import { Button, Panel } from "../../shared/ui";
import { dateOf } from "../../shared/world/events";
import type { Bot } from "../../shared/world/types";
import { useWorld } from "../../shared/world/world";

export const whenOf = (at: number) => `${dateOf(at, 0, true)}, ${timeOfDay(at)}`;

export function JobFault({ bot }: { bot: Bot }) {
  const { world, act } = useWorld();
  const { openPlace } = useShell();
  const presets = useActivity()?.presets;
  const [copied, setCopied] = useState<boolean | null>(null);
  const fault = bot.turns?.fault;
  if (fault == null) {
    return null;
  }
  if (fault.misfit !== undefined && presets !== undefined) {
    return <presets.Misfit bot={bot} />;
  }
  const text = `${whenOf(fault.at)}, ${fault.id}`;
  return (
    <div data-name="job-fault" role="status" className="flex items-start gap-2 surface-alert">
      <TriangleAlertIcon aria-hidden className="mt-0.5 size-4 shrink-0 text-warning" />
      <div className="flex min-w-0 flex-1 flex-col gap-1.5">
        <p>{faultWords(bot, world)}</p>
        <div className="flex flex-wrap items-center gap-x-3 gap-y-1.5">
          <Button variant="outline" size="sm" onClick={() => act({ type: "again", bot: bot.name })}>
            Start the job again
          </Button>
          <Button
            data-name="copy-fault"
            variant="link"
            size="sm"
            className="h-auto px-0!"
            onClick={() => void copyText(text).then(setCopied)}
          >
            {copied === true ? <CheckIcon aria-hidden /> : <CopyIcon aria-hidden />}
            Copy the time and error ID
          </Button>
          {world.persona === "admin" ? (
            <Button
              variant="link"
              size="sm"
              className="h-auto px-0!"
              onClick={() => openPlace("workshop")}
            >
              Look it up in the Workshop
            </Button>
          ) : null}
        </div>
        <output className="text-note text-muted-foreground empty:hidden">
          {copied === null ? null : (
            <>
              {copied ? "Copied: " : "It couldn't be copied. It is: "}
              <span data-name="fault-copied" className="font-mono select-text">
                {text}
              </span>
            </>
          )}
        </output>
      </div>
    </div>
  );
}

/** The admin's way from an error ID to the whole story, a stub in the Workshop. */
export function FaultLookup() {
  const { world } = useWorld();
  const id = useId();
  const [typed, setTyped] = useState("");
  const wanted =
    typed
      .trim()
      .toUpperCase()
      .split(/[\s,]+/)
      .at(-1) ?? "";
  const found = world.faults.find((one) => one.id === wanted);
  return (
    <Panel name="fault-lookup" title="Look up an error ID">
      <div className="flex flex-col gap-2.5">
        <label htmlFor={id} className="text-muted-foreground">
          Somebody whose job stopped can copy its error ID for you. Paste it here:
        </label>
        <span className="relative">
          <SearchIcon
            aria-hidden
            className="absolute top-2 left-2.5 size-4 text-muted-foreground"
          />
          <input
            id={id}
            type="text"
            spellCheck={false}
            autoComplete="off"
            placeholder="F-1A2-03C"
            value={typed}
            onChange={(event) => setTyped(event.target.value)}
            className="h-8 w-64 max-w-full rounded-lg border border-input bg-field pr-2 pl-8 font-mono text-sm placeholder:text-muted-foreground"
          />
        </span>
        {found === undefined ? (
          <p className="text-note text-muted-foreground">
            {typed.trim() === ""
              ? world.faults.length === 0
                ? "No job has had a fault. The bar's “Make it happen” can cause one."
                : `The last one: ${world.faults[0]?.id}, ${world.faults[0]?.bot}.`
              : "Nothing under that ID."}
          </p>
        ) : (
          <div data-name="fault-log" className="flex flex-col gap-1.5">
            <p>
              <span className="font-semibold">{found.job}</span> on{" "}
              <span className="font-mono">{found.bot}</span>, {whenOf(found.at)}
            </p>
            <pre className="rounded-md bg-console-bg p-3 font-mono text-xs leading-5 whitespace-pre-wrap text-console-fg">
              {found.log?.join("\n") ??
                `${timeOfDay(found.at)}  menu "Shop" opened, 54 slots\n${timeOfDay(found.at)}  line 48: no button "Sell all" in the menu\n${timeOfDay(found.at)}  stopped, error ${found.id}`}
            </pre>
            <p className="text-note text-muted-foreground">
              Made up here. In the app this is the script's own log, for who may edit it.
            </p>
          </div>
        )}
      </div>
    </Panel>
  );
}
