// A job, or a background task, in the Workshop (D10): what friends see of it, what it does, and a try on one of the
// person's own bots. Nothing of a change reaches a bot before it's saved.
import {
  CopyIcon,
  EllipsisIcon,
  EyeIcon,
  type LucideIcon,
  RotateCcwIcon,
  Trash2Icon,
  UndoIcon,
  UsersIcon,
} from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { PictureSlot } from "../d3/a/JobSlot";
import { useAppWindow } from "../frame/window";
import { isHere } from "../shared/bot/state";
import { together } from "../shared/format";
import { Menu } from "../shared/Menu";
import { Sheet } from "../shared/Sheet";
import { useShell } from "../shared/shell";
import { Button, cx, ScreenTitle, Segmented, StatusLine } from "../shared/ui";
import { useWorld } from "../shared/world/world";
import { Does } from "./Does";
import { problemsOf } from "./editor/check";
import type { EditorHandle } from "./editor/Editor";
import { Friends } from "./Friends";
import { wantsOf } from "./parts";
import { Preview } from "./preview";
import { ReadDoes, ReadFriends } from "./Reading";
import { SaveSheet } from "./SaveSheet";
import {
  begin,
  draftId,
  dropDraft,
  goBack,
  isOld,
  mayChange,
  remove,
  setDraft,
  share,
  shelvedOf,
  usersOf,
  useShelf,
} from "./shelf";
import { TryIt } from "./TryIt";
import { isTask, type Shelved } from "./types";

type Room = "friends" | "does" | "try";

export function Maker({ id, room: first }: { id: string; room: string | null }) {
  useShelf();
  const one = shelvedOf(id);
  return one === null ? (
    <p>It's gone from the Workshop.</p>
  ) : (
    <Open key={id} one={one} first={first} />
  );
}

function Open({ one, first }: { one: Shelved; first: string | null }) {
  const { world } = useWorld();
  const { note } = useAppWindow();
  const { openScript, openPlace } = useShell();
  const line = Number(/^line-(\d+)$/.exec(first ?? "")?.[1] ?? 0);
  const [room, setRoom] = useState<Room>(line > 0 ? "does" : first === "try" ? "try" : "friends");
  const [asks, setAsks] = useState<"save" | "remove" | "drop" | null>(null);
  const [sees, setSees] = useState(false);
  const editor = useRef<EditorHandle>(null);
  const [goTo, setGoTo] = useState<{ line: number; column: number } | null>(
    line > 0 ? { line, column: 1 } : null,
  );
  const { now, draft } = one;
  const { id } = now;
  const made = draft ?? now;
  const mistakes = useMemo(() => (made.does === "script" ? problemsOf(made) : []), [made]);
  const wants = wantsOf(made, mistakes.length);
  const users = usersOf(world, id);
  const bot = world.bots.find((each) => each.sharedBy === null && isHere(each)) ?? world.bots[0];
  const what = isTask(made) ? "background task" : "job";
  const may = mayChange(world, one);
  const old = isOld(world, one);
  // The editor is there only once its room is.
  useEffect(() => {
    if (goTo !== null && room === "does") {
      editor.current?.goTo(goTo.line, goTo.column);
      setGoTo(null);
    }
  }, [goTo, room]);
  if (bot === undefined) {
    return <p>Add a bot first: a job is made with one at hand.</p>;
  }
  const form = {
    bot,
    made,
    change: (change: Parameters<typeof setDraft>[1]) => setDraft(id, change),
  };
  const copy = (of: string) =>
    openScript(begin(isTask(made) ? "task" : "job", { is: "copy", id: of }, world.me));
  const onNewTask = () => openScript(begin("task", { is: "empty" }, world.me));
  const item = (key: string, Icon: LucideIcon, label: string, onChoose: () => void) => ({
    key,
    current: false,
    label: (
      <>
        <Icon aria-hidden className="size-4 text-muted-foreground" />
        {label}
      </>
    ),
    onChoose,
  });
  return (
    <div data-name="maker" className="@container/maker flex flex-col gap-3">
      <div className="flex flex-wrap items-center gap-x-3 gap-y-2">
        <PictureSlot item={made.picture} />
        <div className="flex min-w-0 flex-1 basis-48 flex-col">
          <ScreenTitle>{made.name === "" ? `New ${what}` : made.name}</ScreenTitle>
          <span className="flex flex-wrap items-center gap-x-2 text-note text-muted-foreground">
            <StatusLine tone={draft !== null ? "info" : one.isShared ? "success" : "neutral"} bare>
              {one.isNew
                ? "Not saved yet"
                : draft !== null
                  ? "Changed, not saved"
                  : one.isShared
                    ? "Everybody can pick it"
                    : one.by === world.me
                      ? "Only you can pick it"
                      : `Only ${one.by} can pick it`}
            </StatusLine>
            {users.length === 0 ? null : (
              <span>
                · {together(users.map(({ name }) => name))} {users.length === 1 ? "has" : "have"} it
              </span>
            )}
            {one.by === world.me ? null : <span>· made by {one.by}</span>}
          </span>
        </div>
        {may ? null : (
          <Button data-name="copy-made" variant="outline" onClick={() => copy(id)}>
            <CopyIcon aria-hidden />
            Make a copy
          </Button>
        )}
        {old ? (
          <Button variant="outline" onClick={() => setAsks("remove")}>
            <Trash2Icon aria-hidden />
            Delete it
          </Button>
        ) : null}
        <span className={cx("items-center gap-2", may ? "flex" : "hidden")}>
          <Menu
            name="maker-menu"
            label="More"
            side="below"
            align="right"
            triggerClassName="inline-flex size-8 items-center justify-center rounded-lg border control-plain"
            trigger={<EllipsisIcon aria-hidden className="size-4" />}
            items={[
              ...(draft === null || one.isNew
                ? []
                : [item("drop", UndoIcon, "Leave the changes", () => setAsks("drop"))]),
              ...(one.before === null
                ? []
                : [
                    item("back", RotateCcwIcon, "Go back to the last version", () => {
                      goBack(id);
                      note("That's the last version again. It counts once you save.");
                    }),
                  ]),
              ...(one.isNew
                ? []
                : [item("copy", CopyIcon, "Make a copy", () => copy(draftId(id)))]),
              ...(one.isNew ||
              (one.isShared && users.some(({ sharedBy }) => (sharedBy ?? world.me) !== one.by))
                ? []
                : [
                    item(
                      "share",
                      UsersIcon,
                      !one.isShared
                        ? "Share it with everybody"
                        : one.by === world.me
                          ? "Only I can pick it"
                          : `Only ${one.by} can pick it`,
                      () => share(id, !one.isShared),
                    ),
                  ]),
              item("remove", Trash2Icon, one.isNew ? "Throw it away" : "Delete it", () =>
                setAsks("remove"),
              ),
            ]}
          />
          <Button
            data-name="save"
            disabled={draft === null || wants !== null}
            onClick={() => setAsks("save")}
          >
            {draft === null ? "Saved" : (wants ?? "Save…")}
          </Button>
        </span>
      </div>
      {may ? null : (
        <p data-name="not-yours" className="surface-quiet p-3 text-muted-foreground">
          {old
            ? `${one.by} made it before only Admins and the Owner made jobs, and ${one.by}'s bots keep it. To change it or give it to everybody, make a copy.`
            : `Only ${one.by} and the fleet's Owner can change it. You can read it, try it, and make a copy of your own.`}
        </p>
      )}
      {one.clash === null ? null : (
        <div data-name="maker-clash" role="status" className="flex flex-col gap-2 surface-alert">
          <p>
            {one.clash.by} saved this {what} while you were writing. Save yours as a copy, or go on
            from {one.clash.by}'s.
          </p>
          <div className="flex flex-wrap gap-2">
            <Button
              size="sm"
              onClick={() => {
                copy(draftId(id));
                dropDraft(id);
              }}
            >
              Save mine as a copy
            </Button>
            <Button size="sm" variant="outline" onClick={() => dropDraft(id)}>
              Go on from {one.clash.by}'s
            </Button>
          </div>
        </div>
      )}
      <div className="flex flex-wrap items-center justify-between gap-2">
        <Segmented
          label="What you're at"
          values={[
            { value: "friends", label: "What friends see" },
            {
              value: "does",
              label: mistakes.length === 0 ? "What it does" : `What it does (${mistakes.length})`,
            },
            { value: "try", label: "Try it" },
          ]}
          value={room}
          onChange={setRoom}
        />
        {/* In a small window the preview has no room beside the form, so it's a press away. */}
        {room === "friends" && may ? (
          <Button
            data-name="see-it"
            variant="outline"
            className="@min-[44rem]/maker:hidden"
            onClick={() => setSees(true)}
          >
            <EyeIcon aria-hidden />
            See it
          </Button>
        ) : null}
      </div>
      {sees ? (
        <Sheet
          name="preview-sheet"
          title={made.name === "" ? "No name yet" : made.name}
          onClose={() => setSees(false)}
        >
          <Preview key={made.id} made={made} bot={form.bot} />
        </Sheet>
      ) : null}
      {!may && room === "friends" ? (
        <ReadFriends made={made} bot={bot} />
      ) : !may && room === "does" ? (
        <ReadDoes made={made} />
      ) : room === "friends" ? (
        <Friends {...form} onNewTask={onNewTask} />
      ) : room === "does" ? (
        <Does
          {...form}
          ref={editor}
          mistakes={mistakes}
          ranOn={one.ranOn.bedrock}
          isNew={one.isNew}
        />
      ) : (
        <TryIt
          made={made}
          mistakes={mistakes}
          onShow={(line, column) => {
            setRoom("does");
            setGoTo({ line, column });
          }}
        />
      )}
      {asks === "save" ? (
        <SaveSheet
          one={one}
          onClose={() => setAsks(null)}
          onTry={() => {
            setAsks(null);
            setRoom("try");
          }}
          onCopy={() => {
            copy(draftId(id));
            dropDraft(id);
          }}
          onShow={(at) => {
            setAsks(null);
            setRoom("does");
            setGoTo({ line: at, column: 1 });
          }}
          onSaved={() => {
            setAsks(null);
            note(
              one.isNew
                ? `Saved. It's under “${isTask(made) ? "Background tasks" : "Change job"}” on a bot's page now.`
                : users.length === 0
                  ? "Saved."
                  : `Saved. ${together(users.map(({ name }) => name))} ${users.length === 1 ? "goes" : "go"} on with it.`,
            );
          }}
        />
      ) : asks === "remove" ? (
        <Sheet
          name="remove-made"
          title={one.isNew ? "Throw it away?" : `Delete “${now.name}”?`}
          onClose={() => setAsks(null)}
          footer={
            <>
              <Button variant="outline" onClick={() => setAsks(null)}>
                {users.length === 0 ? "Keep it" : "Close"}
              </Button>
              {users.length === 0 ? (
                <Button
                  variant="destructive"
                  className="flex-1"
                  onClick={() => {
                    setAsks(null);
                    openPlace("workshop");
                    remove(id);
                  }}
                >
                  {one.isNew ? "Throw it away" : "Delete it"}
                </Button>
              ) : null}
            </>
          }
        >
          <p>
            {users.length === 0
              ? "No bot has it. It can't be brought back."
              : `${together(users.map(({ name }) => name))} ${users.length === 1 ? "has" : "have"} it. Give ${users.length === 1 ? "it" : "them"} another job first.`}
          </p>
        </Sheet>
      ) : asks === "drop" ? (
        <Sheet
          name="drop-draft"
          title="Leave the changes?"
          onClose={() => setAsks(null)}
          footer={
            <>
              <Button variant="outline" onClick={() => setAsks(null)}>
                Go on writing
              </Button>
              <Button
                variant="destructive"
                className="flex-1"
                onClick={() => {
                  setAsks(null);
                  dropDraft(id);
                }}
              >
                Leave them
              </Button>
            </>
          }
        >
          <p>Everything since you last saved goes. The bots have never had it.</p>
        </Sheet>
      ) : null}
    </div>
  );
}
