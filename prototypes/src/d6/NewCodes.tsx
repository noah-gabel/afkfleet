// New recovery codes (D6-22), for whoever closed afkfleet on the page that showed the first ones: those can't
// be shown again. Closed here too before they're saved, the start card goes on saying that there are none. It
// shows a secret, so the sheet is gone at once when it's closed (D2-7).
import { Sheet } from "../shared/Sheet";
import { useWorld } from "../shared/world/world";
import { RecoveryCodes } from "./TwoFactor";

export function NewCodes({ onClose }: { onClose: () => void }) {
  const { act } = useWorld();
  return (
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
  );
}
