// New recovery codes (D6-22), for whoever closed afkfleet on the page that showed the first ones: those can't
// be shown again. Closed before they're saved, the start card goes on saying that there are none.
import { Sheet } from "../shared/Sheet";
import { useWorld } from "../shared/world/world";
import { PasswordFirst } from "./PasswordFirst";
import { RecoveryCodes } from "./TwoFactor";

export function NewCodes({ onClose }: { onClose: () => void }) {
  const { act } = useWorld();
  return (
    <PasswordFirst
      name="new-codes"
      title="Recovery codes"
      why="Each code signs you in without your phone, so nobody else at this PC may make them."
      goesOn="Make new codes"
      onClose={onClose}
    >
      <Sheet name="new-codes" title="Recovery codes" secret onClose={onClose}>
        <RecoveryCodes
          which="again"
          next="Done"
          onDone={() => {
            act({ type: "setup", step: { do: "codes-saved" } });
            onClose();
          }}
        />
      </Sheet>
    </PasswordFirst>
  );
}
