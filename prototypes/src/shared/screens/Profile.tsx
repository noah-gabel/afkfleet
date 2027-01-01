// The person's own settings.
import { useState } from "react";
import { ChangePassword, Sessions, TwoFactorAgain } from "../../d6/SignInChanges";
import type { ThemeChoice } from "../../frame/choices";
import { useTheme } from "../../frame/theme";
import { CheckButton } from "../../today/CheckButton";
import { NEXT_VERSION, setNow, useNow } from "../../today/now";
import { WRONG_CODES } from "../../today/SafetyNews";
import { UpdateSheet } from "../../today/Update";
import { useActivity } from "../activity";
import { Button, Rows, ScreenHead, Segmented, Switch } from "../ui";
import { useWorld } from "../world/world";
import { Setting } from "./Setting";

const THEMES: readonly { value: ThemeChoice; label: string }[] = [
  { value: "system", label: "Like Windows" },
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
];
const ROLES = { new: "Member", user: "Member", admin: "Admin" } as const;

export function Profile() {
  const { world, act } = useWorld();
  const { theme, setTheme, blur, setBlur } = useTheme();
  const parts = useActivity().setup;
  const [open, setOpen] = useState<"codes" | "password" | "2fa" | "sessions" | "update" | null>(
    null,
  );
  const close = () => setOpen(null);
  const { setup } = world;
  const { version, update, wrongCodes, fewCodes } = useNow();
  const sessions = setup?.sessions ?? 2;
  return (
    <div data-name="profile" className="flex flex-col gap-3">
      <ScreenHead title="Profile" />
      <p className="text-muted-foreground">
        Signed in as <span className="font-semibold text-foreground">{world.me}</span>,{" "}
        {world.setup?.role ?? ROLES[world.persona]}.
      </p>
      <Rows>
        <Setting name="Theme" now="How the app looks on this PC">
          <Segmented label="Theme" values={THEMES} value={theme} onChange={setTheme} />
        </Setting>
        <Setting
          name="Blur behind windows"
          now={
            blur
              ? "On. Turn it off if your PC is slow while a game runs"
              : "Off. What's behind a window is darker instead"
          }
        >
          <Switch label="Blur behind windows" on={blur} onChange={setBlur} />
        </Setting>
        <Setting
          name="Password"
          now={
            wrongCodes
              ? `${WRONG_CODES}. If that wasn't you, change it`
              : setup?.isNew
                ? "Chosen today"
                : "Changed on 18 December"
          }
        >
          <Button
            data-name="change-password"
            variant={wrongCodes ? "default" : "outline"}
            size="sm"
            onClick={() => setOpen("password")}
          >
            Change password
          </Button>
        </Setting>
        <Setting
          name="2FA"
          now={
            setup === null
              ? "On, with 8 recovery codes left"
              : setup.codes === "unsaved"
                ? "On, but you have no recovery codes saved"
                : fewCodes
                  ? "On since 18 December, with 2 recovery codes left"
                  : "On since 18 December, with 10 recovery codes left"
          }
        >
          {setup?.codes === "unsaved" || fewCodes ? (
            <Button data-name="profile-new-codes" size="sm" onClick={() => setOpen("codes")}>
              Make new codes
            </Button>
          ) : null}
          <Button data-name="again-2fa" variant="outline" size="sm" onClick={() => setOpen("2fa")}>
            Set up again
          </Button>
        </Setting>
        <Setting
          name="Sessions"
          now={
            sessions === 1
              ? "This PC"
              : `This PC, and ${sessions === 2 ? "one" : sessions - 1} more`
          }
        >
          <Button
            data-name="show-sessions"
            variant="outline"
            size="sm"
            onClick={() => setOpen("sessions")}
          >
            Show sessions
          </Button>
        </Setting>
        <Setting
          name="Updates"
          now={
            update === "none"
              ? `You have afkfleet ${version}`
              : `You have afkfleet ${version}, and ${NEXT_VERSION} is here`
          }
        >
          {update === "none" ? (
            <CheckButton name="Check for updates" found="Up to date" />
          ) : (
            <Button data-name="open-update" size="sm" onClick={() => setOpen("update")}>
              {update === "loading" ? "Updating…" : "Look at it"}
            </Button>
          )}
        </Setting>
        <Setting name="Sign out" now="Your bots go on without you">
          <Button
            data-name="sign-out"
            variant="outline"
            size="sm"
            onClick={() => act({ type: "setup", step: { do: "sign-out" } })}
          >
            Sign out
          </Button>
        </Setting>
      </Rows>
      <parts.ThisPc />
      {open === "update" ? <UpdateSheet onClose={close} /> : null}
      {open === "codes" ? (
        <parts.NewCodes
          onClose={() => {
            setNow({ fewCodes: false });
            close();
          }}
        />
      ) : null}
      {open === "password" ? (
        <ChangePassword onClose={close} onChanged={() => setNow({ wrongCodes: false })} />
      ) : null}
      {open === "2fa" ? <TwoFactorAgain onClose={close} /> : null}
      {open === "sessions" ? <Sessions onClose={close} /> : null}
    </div>
  );
}
