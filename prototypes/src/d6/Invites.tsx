// The invitation from the admin's side (D6): a text to send that says how to install the app and holds the
// address and the code, so nobody writes that by hand. A new one is made in a sheet that closes at once, and
// only there can it be copied: the server keeps no code it could show again.
import { UserPlusIcon } from "lucide-react";
import { useState } from "react";
import { Confirm } from "../d9/Confirm";
import { CopyOut } from "../d9/CopyOut";
import { Help } from "../shared/Help";
import { Sheet } from "../shared/Sheet";
import { StepHead } from "../shared/StepHead";
import { Button, Rows, Segmented } from "../shared/ui";
import { dateOf } from "../shared/world/events";
import { codeOf, endsWords, invitationText } from "../shared/world/invitation";
import type { Invite } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { EarlierInvites } from "../today/EarlierInvites";
import { readNow, setNow } from "../today/now";

/** More open ones than this the server doesn't keep. */
const MOST_OPEN = 20;

export function Invites() {
  const { world, act } = useWorld();
  const [making, setMaking] = useState(false);
  const [earlier, setEarlier] = useState(false);
  const [ends, setEnds] = useState<Invite | null>(null);
  const isOwner = world.setup?.role === "Owner";
  const isFull = world.invites.length >= MOST_OPEN;
  return (
    <section data-name="invites" aria-label="Open invites" className="flex flex-col gap-2">
      <div className="flex min-h-7 items-center justify-between gap-2">
        <span className="flex items-center gap-1">
          <h2 className="type-section">Open invites</h2>
          <Help about="Open invites">
            <p>An invite works once, for 3 days. Its code is shown only when it's made.</p>
            <p>At most {MOST_OPEN} can be open at a time.</p>
          </Help>
        </span>
        <span className="flex flex-wrap justify-end gap-1.5">
          <Button
            data-name="open-earlier"
            variant="ghost"
            size="sm"
            onClick={() => setEarlier(true)}
          >
            Earlier ones
          </Button>
          <Button
            data-name="invite-someone"
            variant="outline"
            size="sm"
            disabled={isFull}
            onClick={() => setMaking(true)}
          >
            <UserPlusIcon aria-hidden />
            Invite someone
          </Button>
        </span>
      </div>
      {world.invites.length === 0 ? (
        <p className="text-muted-foreground">No open invite.</p>
      ) : (
        <Rows>
          {world.invites.map((invite) => (
            <li
              data-name="invite-row"
              key={invite.id}
              data-key={invite.id}
              className="flex min-h-12 flex-wrap items-center gap-x-3 gap-y-1 px-3 py-2"
            >
              <span className="min-w-0 flex-1 basis-40">
                For a new {invite.role}, by {invite.by}
              </span>
              <span className="text-note text-muted-foreground">
                Until {endsWords(invite.expiresAt)}
              </span>
              {/* Only the owner decides about an invite for an admin. */}
              {invite.role === "Member" || isOwner ? (
                <Button
                  data-name="take-back"
                  variant="outline"
                  size="sm"
                  onClick={() => setEnds(ends === invite ? null : invite)}
                >
                  Take back
                </Button>
              ) : null}
              {ends === invite ? (
                <Confirm
                  name="take-back-confirm"
                  yes="Take it back"
                  onNo={() => setEnds(null)}
                  onYes={() => {
                    act({ type: "take-back", invite: invite.id });
                    setNow({
                      takenBack: [
                        {
                          role: invite.role,
                          by: invite.by,
                          how: `Taken back by ${world.me} on ${dateOf(world.clock)}`,
                        },
                        ...readNow().takenBack,
                      ],
                    });
                    setEnds(null);
                  }}
                >
                  Its code stops working at once, also for whoever has it.
                </Confirm>
              ) : null}
            </li>
          ))}
        </Rows>
      )}
      {making ? <InviteSomeone onClose={() => setMaking(false)} /> : null}
      {earlier ? <EarlierInvites onClose={() => setEarlier(false)} /> : null}
    </section>
  );
}

const ROLES = [
  { value: "Member", label: "Member" },
  { value: "Admin", label: "Admin" },
] as const;

/** Whom it's for, then the text to send. How long it counts is the server's setting. */
function InviteSomeone({ onClose }: { onClose: () => void }) {
  const { world, act } = useWorld();
  const [role, setRole] = useState<"Member" | "Admin">("Member");
  /** The ID the new one gets; null while it isn't made. */
  const [made, setMade] = useState<string | null>(null);
  const invite = world.invites.find((one) => one.id === made);
  const isOwner = world.setup?.role === "Owner";
  if (invite === undefined) {
    return (
      <Sheet
        key="new"
        name="invite-sheet"
        title="Invite someone"
        secret
        onClose={onClose}
        footer={
          <Button
            data-name="make-invitation"
            className="flex-1"
            onClick={() => {
              setMade(`invite-${world.nextId}`);
              act({ type: "setup", step: { do: "invite", role } });
            }}
          >
            Make the invitation
          </Button>
        }
      >
        <StepHead title="Who is it for?" />
        <div className="flex flex-col items-start gap-1.5">
          {isOwner ? (
            <Segmented label="Role" values={ROLES} value={role} onChange={setRole} />
          ) : (
            <p className="font-semibold">A new Member</p>
          )}
          <p className="text-muted-foreground">
            {role === "Member"
              ? "Runs bots of their own. An admin approves each account they add."
              : "Also manages Members' bots, approves their accounts and invites people."}
            {isOwner ? "" : " Only the fleet's owner invites admins."}
          </p>
        </div>
      </Sheet>
    );
  }
  const text = invitationText({
    code: codeOf(invite.id),
    expiresAt: invite.expiresAt,
    ownCa: world.setup?.ownCa === true,
  });
  return (
    <Sheet
      key="made"
      name="invite-sheet"
      title="Invite someone"
      secret
      onClose={onClose}
      footer={
        <Button data-name="done" variant="outline" className="flex-1" onClick={onClose}>
          Done
        </Button>
      }
    >
      <StepHead
        title="Send this to them"
        line="The whole message, only to the person it's for. They paste it into afkfleet. Its code is shown only now."
      />
      {/* Before the text: a fleet with its own certificate makes it long, and the button must stay in sight. */}
      <div className="flex flex-wrap items-center gap-2">
        <CopyOut name="copy-invitation" label="Copy the invitation" text={text} shown />
        <CopyOut name="copy-code" label="Only the code" text={codeOf(invite.id)} shown />
      </div>
      <p
        data-name="invitation-text"
        className="surface-quiet p-3 text-note wrap-anywhere whitespace-pre-line select-text"
      >
        {text}
      </p>
      <p className="text-muted-foreground">
        Whoever has it can join as {role === "Admin" ? "an Admin" : "a Member"}, once, until then.
        “Take back” in the list ends it earlier. If you lose the message, take it back and make a
        new one.
      </p>
    </Sheet>
  );
}
