// Taking a bot's account away again (D6). It's two halves: here the server forgets the sign-in, and at
// Microsoft the app loses its access. A person who does only one of them should know about the other.
import { Confirm } from "../d9/Confirm";
import { useWorld } from "../shared/world/world";

/** Under one of the person's own accounts, once "Remove" was pressed there. */
export function RemoveAccount({ account, onNo }: { account: string; onNo: () => void }) {
  const { act } = useWorld();
  return (
    <Confirm
      name="remove-account-confirm"
      yes="Remove it"
      onYes={() => act({ type: "setup", step: { do: "remove", bot: account } })}
      onNo={onNo}
    >
      {account} and its bot go from this fleet, and the server forgets the sign-in. At Microsoft you
      take it away yourself, as it says under the list.
    </Confirm>
  );
}

/** Under the list, where it stays once an account is gone. */
export function AtMicrosoft() {
  return (
    <section data-name="at-microsoft" className="flex flex-col gap-1 surface-quiet p-3">
      <h2 className="font-semibold">Taking an account away at Microsoft too</h2>
      <p>
        Sign in to that Microsoft account in your browser, open Privacy, then App access, and remove
        the app that Microsoft's page named when you signed in. It isn't called afkfleet.
      </p>
    </section>
  );
}
