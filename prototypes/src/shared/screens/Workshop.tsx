// The Workshop (D10): the jobs and background tasks this fleet made itself. A row says what it is and who can pick
// it, and opens it; the rest stands there.
import { ChevronRightIcon, FileCodeIcon, ListChecksIcon, PlusIcon, SearchIcon } from "lucide-react";
import { useState } from "react";
import { JOBS } from "../../d3/a/declared";
import { FaultLookup } from "../../d3/a/Fault";
import { PictureSlot } from "../../d3/a/JobSlot";
import { Maker } from "../../d10/Maker";
import { emptyJob } from "../../d10/ours";
import { begin, type From, pickable, setDraft, usersOf, useShelf } from "../../d10/shelf";
import { isTask, type Shelved } from "../../d10/types";
import { plural } from "../format";
import { Help } from "../Help";
import { Sheet } from "../Sheet";
import { useShell } from "../shell";
import { Button, ChoiceCard, Rows, ScreenHead, StatusLine } from "../ui";
import type { ShippedJobId } from "../world/types";
import { useWorld } from "../world/world";

export function Workshop({ script }: { script: string | null }) {
  const [id, room] = script?.split("/") ?? [];
  return id === undefined ? <Shelf /> : <Maker key={id} id={id} room={room ?? null} />;
}

function Shelf() {
  const { world } = useWorld();
  const { items } = useShelf();
  const [open, setOpen] = useState<"job" | "task" | "fault" | null>(null);
  const seen = items.filter((one) => one.isShared || one.by === world.me);
  const jobs = seen.filter(({ now }) => !isTask(now));
  const tasks = seen.filter(({ now }) => isTask(now));
  return (
    <div data-name="workshop" className="flex flex-col gap-4">
      <ScreenHead title="Workshop">
        <span className="flex items-center gap-2">
          <Button variant="ghost" onClick={() => setOpen("fault")}>
            <SearchIcon aria-hidden />
            Look up an error ID
          </Button>
          <Button data-name="new-job" onClick={() => setOpen("job")}>
            <PlusIcon aria-hidden />
            New job
          </Button>
        </span>
      </ScreenHead>
      <section className="flex flex-col gap-2">
        <h2 className="flex items-center gap-1 px-1 type-section">
          Jobs
          <Help about="Jobs of your own">
            A job you make stands beside ours when somebody changes a bot's job, and looks like
            every other one.
          </Help>
        </h2>
        <List all={jobs} />
      </section>
      <section className="flex flex-col gap-2">
        <div className="flex items-center justify-between gap-2 px-1">
          <h2 className="flex items-center gap-1 type-section">
            Background tasks
            <Help about="Background tasks of your own">
              What a bot does now and then beside its job. Every job says which of them may run
              beside it.
            </Help>
          </h2>
          <Button data-name="new-task" variant="outline" size="sm" onClick={() => setOpen("task")}>
            <PlusIcon aria-hidden />
            New background task
          </Button>
        </div>
        <List all={tasks} />
      </section>
      {open === "fault" ? (
        <Sheet name="fault-sheet" title="Look up an error ID" onClose={() => setOpen(null)}>
          <FaultLookup />
        </Sheet>
      ) : open === null ? null : (
        <NewSheet what={open} onClose={() => setOpen(null)} />
      )}
    </div>
  );
}

function List({ all }: { all: readonly Shelved[] }) {
  const { world } = useWorld();
  const { openScript } = useShell();
  return all.length === 0 ? (
    <p className="px-1 text-muted-foreground">None yet.</p>
  ) : (
    <Rows>
      {all.map(({ now, draft, isShared, isNew, by }) => {
        const many = usersOf(world, now.id).length;
        const { name, picture } = draft ?? now;
        return (
          <li key={now.id} data-key={now.id}>
            <button
              type="button"
              data-name="script-row"
              onClick={() => openScript(now.id)}
              className="flex w-full items-center gap-3 px-3 py-2 text-left -outline-offset-2 hover:bg-accent"
            >
              <PictureSlot item={picture} />
              <span className="flex min-w-0 flex-1 flex-col">
                <span className="truncate font-semibold">{name === "" ? "No name yet" : name}</span>
                <span className="truncate text-note text-muted-foreground">
                  {[
                    by === world.me ? null : `by ${by}`,
                    many === 0 ? "no bot has it" : plural(many, "bot has it", "bots have it"),
                  ]
                    .filter(Boolean)
                    .join(" · ")}
                </span>
              </span>
              <StatusLine
                tone={isNew || draft !== null ? "info" : isShared ? "success" : "neutral"}
                bare
              >
                {isNew
                  ? "Not saved yet"
                  : draft !== null
                    ? "Changed"
                    : isShared
                      ? "Shared"
                      : "Only you"}
              </StatusLine>
              <ChevronRightIcon aria-hidden className="size-4 shrink-0 text-muted-foreground" />
            </button>
          </li>
        );
      })}
    </Rows>
  );
}

/** What a new one begins with. */
function NewSheet({ what, onClose }: { what: "job" | "task"; onClose: () => void }) {
  const { world } = useWorld();
  const { openScript } = useShell();
  useShelf();
  const own = pickable(world.me, what);
  const go = (from: From, steps = false) => {
    const id = begin(what, from, world.me);
    if (steps) {
      setDraft(id, (made) => ({ ...made, does: "steps", script: emptyJob(id).script }));
    }
    onClose();
    openScript(id);
  };
  return (
    <Sheet
      name="new-sheet"
      title={what === "job" ? "A new job" : "A new background task"}
      wide
      onClose={onClose}
    >
      <section className="flex flex-col gap-2">
        <h3 className="type-section">Empty</h3>
        {what === "job" ? (
          <ChoiceCard
            title="From a list of steps"
            about="Look around, jump, hold right-click, write in the chat. No code."
            chosen={false}
            onChoose={() => go({ is: "empty" }, true)}
          >
            <ListChecksIcon aria-hidden className="size-5 shrink-0 text-primary" />
          </ChoiceCard>
        ) : null}
        <ChoiceCard
          title="With a script"
          about="It can read the chat, press in menus and count."
          chosen={false}
          onChoose={() => go({ is: "empty" })}
        >
          <FileCodeIcon aria-hidden className="size-5 shrink-0 text-primary" />
        </ChoiceCard>
      </section>
      {what === "job" ? (
        <section className="flex flex-col gap-2">
          <h3 className="type-section">From one of our jobs</h3>
          <ul className="grid gap-2 @min-[40rem]/app:grid-cols-2">
            {JOBS.map((job) => (
              <Start
                key={job.id}
                item={OUR_PICTURES[job.id as ShippedJobId]}
                name={job.name}
                onStart={() => go({ is: "ours", job: job.id as ShippedJobId })}
              />
            ))}
          </ul>
        </section>
      ) : null}
      {own.length === 0 ? null : (
        <section className="flex flex-col gap-2">
          <h3 className="type-section">From a copy</h3>
          <ul className="grid gap-2 @min-[40rem]/app:grid-cols-2">
            {own.map(({ now }) => (
              <Start
                key={now.id}
                item={now.picture}
                name={now.name}
                onStart={() => go({ is: "copy", id: now.id })}
              />
            ))}
          </ul>
        </section>
      )}
    </Sheet>
  );
}
const OUR_PICTURES: Readonly<Record<ShippedJobId, string>> = {
  afk: "Torch",
  sell: "Sweet berries",
  auction: "Gold ingot",
  click: "Iron axe",
  mine: "Diamond pickaxe",
  place: "Stone",
};

function Start({ item, name, onStart }: { item: string; name: string; onStart: () => void }) {
  return (
    <li>
      <button
        type="button"
        data-name="start-from"
        onClick={onStart}
        className="flex w-full items-center gap-3 surface-choice p-2 text-left"
      >
        <PictureSlot item={item} />
        <span className="min-w-0 truncate font-semibold">{name}</span>
      </button>
    </li>
  );
}
