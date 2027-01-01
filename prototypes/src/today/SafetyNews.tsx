// What the overview says about the person's own sign-in, before their bots: that somebody has their password, and that
// they're running out of recovery codes. Profile says the same at the setting itself.
import { KeyRoundIcon, ShieldAlertIcon } from "lucide-react";
import { type ReactNode, useState } from "react";
import { ChangePassword } from "../d6/SignInChanges";
import { useActivity } from "../shared/activity";
import { Button } from "../shared/ui";
import { setNow, useNow } from "./now";

/** How often, and when the last time was: made up, as everything here. */
export const WRONG_CODES =
  "3 wrong 2FA codes since your last sign-in, the last one yesterday at 21:45";

export function SafetyNews() {
  const { wrongCodes, fewCodes } = useNow();
  const [open, setOpen] = useState<"password" | "codes" | null>(null);
  const { NewCodes } = useActivity().setup;
  const close = () => setOpen(null);
  return (
    <>
      {wrongCodes ? (
        <News
          name="wrong-codes"
          icon={<ShieldAlertIcon aria-hidden className="mt-0.5 size-4 shrink-0 text-warning" />}
          title="Was that you?"
          words={`${WRONG_CODES}. Whoever it was has your password.`}
          isUrgent
        >
          <Button variant="outline" size="sm" onClick={() => setNow({ wrongCodes: false })}>
            It was me
          </Button>
          <Button size="sm" onClick={() => setOpen("password")}>
            Change password
          </Button>
        </News>
      ) : null}
      {fewCodes ? (
        <News
          name="few-codes"
          icon={
            <KeyRoundIcon aria-hidden className="mt-0.5 size-4 shrink-0 text-muted-foreground" />
          }
          title="You have 2 recovery codes left"
          words="They're the way in when your phone is gone."
        >
          <Button variant="outline" size="sm" onClick={() => setOpen("codes")}>
            Make new ones
          </Button>
        </News>
      ) : null}
      {open === "password" ? (
        <ChangePassword onClose={close} onChanged={() => setNow({ wrongCodes: false })} />
      ) : null}
      {open === "codes" ? (
        <NewCodes
          onClose={() => {
            setNow({ fewCodes: false });
            close();
          }}
        />
      ) : null}
    </>
  );
}

function News({
  name,
  icon,
  title,
  words,
  isUrgent = false,
  children,
}: {
  name: string;
  icon: ReactNode;
  title: string;
  words: string;
  isUrgent?: boolean;
  children: ReactNode;
}) {
  return (
    <section
      data-name={name}
      role="status"
      aria-label={title}
      className={`flex flex-wrap items-center gap-x-3 gap-y-2 ${isUrgent ? "surface-alert" : "surface-card pad-card"}`}
    >
      <div className="flex min-w-0 flex-1 basis-64 items-start gap-2">
        {icon}
        <div className="flex min-w-0 flex-col gap-0.5">
          <p className="font-semibold">{title}</p>
          <p>{words}</p>
        </div>
      </div>
      <div className="flex flex-wrap gap-2">{children}</div>
    </section>
  );
}
