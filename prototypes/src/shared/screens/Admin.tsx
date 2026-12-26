// Admin, one area with a navigation of its own: People, Agents and the Audit log.
import { UserPlusIcon } from "lucide-react";
import type { ReactNode } from "react";
import { NOT_HERE, useAppWindow } from "../../frame/window";
import { useActivity } from "../activity";
import { Dense } from "../Dense";
import { plural, span } from "../format";
import { type AdminPart, useShell } from "../shell";
import { Badge, Button, CountBadge, EditionMark, Rows, ScreenTitle, StatusLine } from "../ui";
import { isAudited } from "../world/events";
import type { Invite, Person } from "../world/types";
import { useWorld } from "../world/world";
import { FilteredEvents } from "./EventTimeline";

const PARTS: readonly { part: AdminPart; name: string }[] = [
  { part: "people", name: "People" },
  { part: "agents", name: "Agents" },
  { part: "audit", name: "Audit log" },
];

export function Admin({ part }: { part: AdminPart }) {
  const { world } = useWorld();
  const { openPlace } = useShell();
  return (
    <div data-name="admin" className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center gap-x-4 gap-y-2 border-b">
        <ScreenTitle className="pb-2">Admin</ScreenTitle>
        <nav aria-label="Admin" className="flex gap-1">
          {PARTS.map((one) => (
            <button
              key={one.part}
              type="button"
              data-name={`admin-${one.part}`}
              aria-current={one.part === part ? "page" : undefined}
              onClick={() => openPlace("admin", one.part)}
              className="-mb-px inline-flex h-9 items-center gap-1.5 border-b-2 border-transparent px-2.5 text-muted-foreground -outline-offset-2 hover:text-foreground aria-[current=page]:border-primary aria-[current=page]:font-semibold aria-[current=page]:text-foreground"
            >
              {one.name}
              {one.part === "people" ? (
                <CountBadge count={world.approvals.length} what="waiting for approval" />
              ) : null}
            </button>
          ))}
        </nav>
      </div>
      {/* Read as tables: compact in any window. */}
      <Dense key={part} className="flex flex-col gap-cards">
        {part === "people" ? <People /> : part === "agents" ? <Agents /> : <AuditLog />}
      </Dense>
    </div>
  );
}

function Block({
  name,
  title,
  aside,
  children,
}: {
  name: string;
  title: string;
  aside?: ReactNode;
  children: ReactNode;
}) {
  return (
    <section data-name={name} aria-label={title} className="flex flex-col gap-2">
      <div className="flex min-h-7 items-center justify-between gap-2">
        <h2 className="type-section">{title}</h2>
        {aside}
      </div>
      {children}
    </section>
  );
}

/** When `person` was here last, in a few words. */
function seen({ seenAt }: Person, clock: number): string {
  if (seenAt === null) {
    return "That's you";
  }
  const ago = clock - seenAt;
  return ago < 60 ? "Here now" : `Seen ${span(ago)} ago`;
}

function expires({ expiresAt }: Invite, clock: number): string {
  const days = Math.ceil((expiresAt - clock) / (24 * 3_600));
  return days > 0 ? `Expires in ${plural(days, "day")}` : "Expired";
}

function People() {
  const { world, act } = useWorld();
  const { note } = useAppWindow();
  const activity = useActivity();
  const Invites = activity?.setup?.Invites;
  const PersonLimit = activity?.setup?.PersonLimit;
  return (
    <>
      <Block name="approvals" title="Waiting for approval">
        {world.approvals.length === 0 ? (
          <p className="text-muted-foreground">Nothing waits.</p>
        ) : (
          <Rows>
            {world.approvals.map((approval) => (
              <li
                data-name="approval-row"
                key={approval.name}
                data-key={approval.name}
                className="flex flex-wrap items-center gap-x-3 gap-y-2 p-3"
              >
                <span className="flex min-w-0 flex-1 basis-56 flex-wrap items-center gap-2">
                  <span>
                    <span className="font-semibold">{approval.by}</span> linked{" "}
                    <span className="font-mono font-semibold">{approval.name}</span>
                  </span>
                  <EditionMark edition={approval.edition} />
                  <span className="text-note text-muted-foreground">
                    {span(world.clock - approval.at)} ago
                  </span>
                </span>
                <span className="flex gap-1.5">
                  <Button
                    size="sm"
                    aria-label={`Approve ${approval.name}`}
                    onClick={() => {
                      act({ type: "approve", account: approval.name });
                      note(
                        activity?.setup === undefined
                          ? `Approved. ${approval.by} can start ${approval.name} now.`
                          : `Approved. ${approval.name} starts by itself if ${approval.by} has set it up.`,
                      );
                    }}
                  >
                    Approve
                  </Button>
                  <Button
                    variant="outline"
                    size="sm"
                    aria-label={`Decline ${approval.name}`}
                    onClick={() => {
                      act({ type: "decline", account: approval.name });
                      note(`Declined. ${approval.name} isn't linked any more.`);
                    }}
                  >
                    Decline
                  </Button>
                </span>
              </li>
            ))}
          </Rows>
        )}
      </Block>
      <Block name="users" title="Users">
        <Rows>
          {world.people.map((person) => (
            <li
              data-name="user-row"
              key={person.name}
              className="flex flex-wrap items-center gap-x-3 gap-y-1 p-3"
            >
              <span className="flex min-w-0 flex-1 basis-56 flex-col gap-0.5">
                <span className="flex items-center gap-2">
                  <span className="font-semibold">{person.name}</span>
                  <Badge strong={person.role !== "Member"}>{person.role}</Badge>
                </span>
                <span className="text-note text-muted-foreground">{person.bots}</span>
              </span>
              <span className="text-note text-muted-foreground">{seen(person, world.clock)}</span>
              <Button
                variant="outline"
                size="sm"
                aria-label={`Change ${person.name}'s role and rights`}
                onClick={() => note(`Roles and rights: ${NOT_HERE.toLowerCase()}`)}
              >
                Change
              </Button>
              {PersonLimit === undefined ? null : <PersonLimit person={person} />}
            </li>
          ))}
        </Rows>
      </Block>
      {Invites === undefined ? <OpenInvites /> : <Invites />}
    </>
  );
}

function OpenInvites() {
  const { world, act } = useWorld();
  const { note } = useAppWindow();
  return (
    <Block
      name="invites"
      title="Open invites"
      aside={
        <Button
          variant="outline"
          size="sm"
          onClick={() => note(`A new invite: ${NOT_HERE.toLowerCase()}`)}
        >
          <UserPlusIcon aria-hidden />
          Invite someone
        </Button>
      }
    >
      {world.invites.length === 0 ? (
        <p className="text-muted-foreground">No open invite.</p>
      ) : (
        <Rows>
          {world.invites.map((invite) => (
            <li
              data-name="invite-row"
              key={invite.id}
              data-key={invite.id}
              className="flex flex-wrap items-center gap-x-3 gap-y-1 p-3"
            >
              <span className="flex min-w-0 flex-1 basis-56 flex-col gap-0.5">
                <span>
                  For a new {invite.role}, by {invite.by}
                </span>
                <span className="text-note text-muted-foreground">
                  {expires(invite, world.clock)}
                </span>
              </span>
              <Button
                variant="outline"
                size="sm"
                onClick={() => act({ type: "take-back", invite: invite.id })}
              >
                Take back
              </Button>
            </li>
          ))}
        </Rows>
      )}
    </Block>
  );
}

/** When agent-1 came back, yesterday at 06:12, and when agent-2 went, today at 09:41. */
const CAME_BACK = 6.2 * 3_600 - 24 * 3_600;
const WENT = 9 * 3_600 + 41 * 60;

function Agents() {
  const { world } = useWorld();
  const { openBot } = useShell();
  const agents = [
    {
      name: "agent-1",
      online: true,
      state: `Online for ${span(world.clock - CAME_BACK)}, version 0.4.1`,
      means: "Runs these bots:",
      bots: world.bots.filter((bot) => bot.agent === "agent-1").map((bot) => bot.name),
    },
    {
      name: "agent-2",
      online: false,
      state: `Last seen ${span(world.clock - WENT)} ago, version 0.4.1`,
      means:
        "Its bots wait until it's back, then go on by themselves. Nothing is lost. Look whether its computer is on. It runs:",
      bots: world.bots.filter((bot) => bot.agent === "agent-2").map((bot) => bot.name),
    },
  ];
  return (
    <>
      <p className="text-muted-foreground">The computers the bots run on.</p>
      <Rows>
        {agents.map((agent) => (
          <li data-name="agent-row" key={agent.name} className="flex flex-col gap-1.5 p-3">
            <span className="flex flex-wrap items-center gap-x-3 gap-y-1">
              <span className="font-mono font-semibold">{agent.name}</span>
              <StatusLine tone={agent.online ? "success" : "destructive"}>
                {agent.online ? "Online" : "Offline"}
              </StatusLine>
              <span className="text-note text-muted-foreground">{agent.state}</span>
            </span>
            <span className="flex flex-wrap items-center gap-x-2 gap-y-1">
              <span>{agent.means}</span>
              {agent.bots.map((bot) => (
                <Button
                  key={bot}
                  variant="link"
                  size="sm"
                  className="px-0!"
                  onClick={() => openBot(bot)}
                >
                  {bot}
                </Button>
              ))}
            </span>
          </li>
        ))}
      </Rows>
    </>
  );
}

function AuditLog() {
  return <FilteredEvents isShown={isAudited} />;
}
