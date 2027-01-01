// What a person changes about their own sign-in, from their Profile: the password, 2FA on another phone, and the
// PCs they're signed in on. The first two end every other session, as the server does.
import { useState } from "react";
import { Confirm } from "../d9/Confirm";
import { useAppWindow } from "../frame/window";
import { Sheet } from "../shared/Sheet";
import { StepHead } from "../shared/StepHead";
import { Button, Rows, StatusLine } from "../shared/ui";
import { useWorld } from "../shared/world/world";
import { PasswordField } from "./PasswordField";
import { PasswordFirst } from "./PasswordFirst";
import { Digits, RecoveryCodes, ScanIt } from "./TwoFactor";

const SHORTEST = 12;
const OTHERS_END = "Your other PCs are signed out.";

export function ChangePassword({
  onClose,
  onChanged,
}: {
  onClose: () => void;
  onChanged?: () => void;
}) {
  const { act } = useWorld();
  const { note } = useAppWindow();
  const [typed, setTyped] = useState("");
  const [again, setAgain] = useState("");
  const [shown, setShown] = useState(false);
  const isLong = typed.length >= SHORTEST;
  const isSame = again === typed;
  const isReady = isLong && isSame;
  const save = () => {
    if (isReady) {
      act({ type: "setup", step: { do: "others-out", phrase: "changed their password" } });
      note(`Your password is changed. ${OTHERS_END}`);
      onChanged?.();
      onClose();
    }
  };
  return (
    <PasswordFirst
      name="change-password"
      title="Change password"
      why="Nobody else at this PC may change it."
      goesOn="Next"
      onClose={onClose}
    >
      <Sheet
        name="change-password"
        title="Change password"
        secret
        onClose={onClose}
        footer={
          <>
            <Button variant="outline" onClick={onClose}>
              Cancel
            </Button>
            <Button data-name="password-save" className="flex-1" disabled={!isReady} onClick={save}>
              Change password
            </Button>
          </>
        }
      >
        <StepHead title="Choose a new one" line="It signs you out on your other PCs." />
        <form
          className="flex flex-col gap-3"
          onSubmit={(event) => {
            event.preventDefault();
            save();
          }}
        >
          <PasswordField
            name="new-password"
            label="New password"
            hint={`At least ${SHORTEST} characters. A few words in a row are easy to remember.`}
            problem={null}
            shown={shown}
            onShow={() => setShown(!shown)}
            value={typed}
            onChange={setTyped}
            isFirst
          />
          <PasswordField
            name="new-password-again"
            label="The same password again"
            problem={again.length >= typed.length && !isSame ? "The two aren't the same." : null}
            shown={shown}
            value={again}
            onChange={setAgain}
          />
          <button type="submit" hidden aria-hidden tabIndex={-1} />
        </form>
      </Sheet>
    </PasswordFirst>
  );
}

/** 2FA on another phone: the old one's digits and codes count for nothing once the new ones were right. */
export function TwoFactorAgain({ onClose }: { onClose: () => void }) {
  const { act } = useWorld();
  const { note } = useAppWindow();
  const [code, setCode] = useState("");
  const [isOn, setOn] = useState(false);
  return (
    <PasswordFirst
      name="again-2fa"
      title="Set up 2FA again"
      why="The phone you set up signs in as you, so nobody else at this PC may do it."
      goesOn="Next"
      onClose={onClose}
    >
      <Sheet name="again-2fa" title="Set up 2FA again" secret onClose={onClose}>
        {isOn ? (
          <RecoveryCodes
            which="again"
            next="Done"
            onDone={() => {
              act({ type: "setup", step: { do: "others-out", phrase: "set up 2FA again" } });
              note(`2FA is on your new phone. ${OTHERS_END}`);
              onClose();
            }}
          />
        ) : (
          <>
            <ScanIt picture={7} canClose={false} />
            <Digits typed={code} onType={setCode} onRight={() => setOn(true)} />
          </>
        )}
      </Sheet>
    </PasswordFirst>
  );
}

/** Two of them, made up. */
const OTHERS = [
  "Signed in on 18 December, until 17 January. Used yesterday at 21:45",
  "Signed in on 3 December, until 2 January. Used on 9 December",
];
/** The PCs the person is signed in on. The server knows when each signed in, and nothing else of it. */
export function Sessions({ onClose }: { onClose: () => void }) {
  const { world, act } = useWorld();
  const others = (world.setup?.sessions ?? 1) - 1;
  const [asks, setAsks] = useState(false);
  return (
    <Sheet name="sessions" title="Where you're signed in" onClose={onClose}>
      <Rows>
        <li data-key="this" data-name="session-row" className="flex items-center gap-3 p-3">
          <span className="flex min-w-0 flex-1 flex-col">
            <span className="font-semibold">This PC</span>
            <span className="text-note text-muted-foreground">
              Signed in today, until 22 January
            </span>
          </span>
          <StatusLine tone="success" bare>
            Here now
          </StatusLine>
        </li>
        {OTHERS.slice(0, others).map((used) => (
          <li
            key={used}
            data-key={used}
            data-name="session-row"
            className="flex items-center gap-3 p-3"
          >
            <span className="flex min-w-0 flex-1 flex-col">
              <span className="font-semibold">Another PC</span>
              <span className="text-note text-muted-foreground">{used}</span>
            </span>
            <Button
              data-name="end-session"
              variant="outline"
              size="sm"
              onClick={() =>
                act({
                  type: "setup",
                  step: { do: "others-out", phrase: "signed out another PC of theirs" },
                })
              }
            >
              Sign it out
            </Button>
          </li>
        ))}
      </Rows>
      <p className="text-muted-foreground">
        If one of them isn't yours, sign it out and change your password.
      </p>
      {others > 1 ? (
        asks ? (
          <Confirm
            name="end-others"
            yes={`Sign out ${others}`}
            onNo={() => setAsks(false)}
            onYes={() => {
              act({
                type: "setup",
                step: { do: "others-out", phrase: "signed out every other PC of theirs" },
              });
              setAsks(false);
            }}
          >
            Every PC but this one has to sign in again.
          </Confirm>
        ) : (
          <Button
            data-name="end-others-button"
            variant="outline"
            size="sm"
            className="self-start"
            onClick={() => setAsks(true)}
          >
            Sign out every PC but this one
          </Button>
        )
      ) : null}
    </Sheet>
  );
}
