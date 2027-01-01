// The invitation from the admin's side (D6): a text to send that says how to install the app and holds the
// address and the code, so nobody writes that by hand. A new one is made in a sheet that closes at once, and
// only there can it be copied: the server keeps no code it could show again.
import { UserPlusIcon } from "lucide-react";
import { useState } from "react";
import { CopyOut } from "../d9/CopyOut";
import { Sheet } from "../shared/Sheet";
import { StepHead } from "../shared/StepHead";
import { Button, Rows, Segmented } from "../shared/ui";
import { codeOf, endsWords, invitationText } from "../shared/world/invitation";
import { useWorld } from "../shared/world/world";

export function Invites() {
  const { world, act } = useWorld();
  const [making, setMaking] = useState(false);
  return (
    <section data-name="invites" aria-label="Open invites" className="flex flex-col gap-2">
      <div className="flex min-h-7 items-center justify-between gap-2">
        <h2 className="type-section">Open invites</h2>
        <Button
          data-name="invite-someone"
          variant="outline"
          size="sm"
          onClick={() => setMaking(true)}
        >
          <UserPlusIcon aria-hidden />
          Invite someone
        </Button>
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
              className="flex flex-wrap items-center gap-x-2 gap-y-1 p-3"
            >
              <span className="flex min-w-0 flex-1 basis-48 flex-col gap-0.5">
                <span>
                  For a new {invite.role}, by {invite.by}
                </span>
                <span className="text-note text-muted-foreground">
                  Works once, until {endsWords(invite.expiresAt)}. Its code was shown once, when it
                  was made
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
      {making ? <InviteSomeone onClose={() => setMaking(false)} /> : null}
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
          <Segmented label="Role" values={ROLES} value={role} onChange={setRole} />
          <p className="text-muted-foreground">
            {role === "Member"
              ? "Runs bots of their own. An admin approves each account they add."
              : "Also manages Members' bots, approves their accounts and invites people."}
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
