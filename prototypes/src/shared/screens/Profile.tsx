// The person's own settings, and the connection to the fleet's server.
import { useEffect, useState } from "react";
import { ChangePassword, Sessions, TwoFactorAgain } from "../../d6/SignInChanges";
import { Confirm } from "../../d9/Confirm";
import type { ThemeChoice } from "../../frame/choices";
import { useTheme } from "../../frame/theme";
import { useActivity } from "../activity";
import { Button, Rows, ScreenHead, Segmented, StatusLine, Switch } from "../ui";
import { useWorld } from "../world/world";
import { Setting } from "./Setting";

const THEMES: readonly { value: ThemeChoice; label: string }[] = [
  { value: "system", label: "Like Windows" },
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
];
const ROLES = { new: "Member", user: "Member", admin: "Admin" } as const;

/** A button whose check takes a moment, then says what it found. */
function CheckButton({ name, found }: { name: string; found: string }) {
  const [phase, setPhase] = useState<"idle" | "busy" | "done">("idle");
  useEffect(() => {
    if (phase === "idle") {
      return;
    }
    const timer = window.setTimeout(
      () => setPhase(phase === "busy" ? "done" : "idle"),
      phase === "busy" ? 1200 : 3000,
    );
    return () => window.clearTimeout(timer);
  }, [phase]);
  return (
    <Button
      variant="outline"
      size="sm"
      aria-disabled={phase !== "idle"}
      onClick={() => {
        if (phase === "idle") {
          setPhase("busy");
        }
      }}
    >
      <output>{phase === "idle" ? name : phase === "busy" ? "Checking…" : found}</output>
    </Button>
  );
}

export function Profile() {
  const { world, act } = useWorld();
  const { theme, setTheme, blur, setBlur } = useTheme();
  const parts = useActivity().setup;
  const [open, setOpen] = useState<"codes" | "password" | "2fa" | "sessions" | null>(null);
  const close = () => setOpen(null);
  const { setup } = world;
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
        <Setting name="Password" now={setup?.isNew ? "Chosen today" : "Changed on 18 December"}>
          <Button
            data-name="change-password"
            variant="outline"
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
                : "On, with 10 recovery codes left"
          }
        >
          {setup?.codes === "unsaved" ? (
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
        <Setting name="Updates" now="afkfleet 0.4.1">
          <CheckButton name="Check for updates" found="Up to date" />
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
      {open === "codes" ? <parts.NewCodes onClose={close} /> : null}
      {open === "password" ? <ChangePassword onClose={close} /> : null}
      {open === "2fa" ? <TwoFactorAgain onClose={close} /> : null}
      {open === "sessions" ? <Sessions onClose={close} /> : null}
    </div>
  );
}

export function Connection() {
  const { act } = useWorld();
  const [isSure, setSure] = useState(false);
  return (
    <div data-name="connection" className="flex flex-col gap-3">
      <ScreenHead title="Connection" />
      <p className="text-muted-foreground">
        The fleet's own server, which this app talks to. It isn't where your bots play.
      </p>
      <Rows>
        <Setting name="Address" now={<span className="font-mono">https://fleet.example.com</span>}>
          <Button
            variant="outline"
            size="sm"
            data-name="change-address"
            aria-expanded={isSure}
            onClick={() => setSure(!isSure)}
          >
            Change address
          </Button>
          {isSure ? (
            <Confirm
              name="change-address-confirm"
              yes="Sign out and change it"
              onNo={() => setSure(false)}
              onYes={() => act({ type: "setup", step: { do: "sign-out", forget: true } })}
            >
              This signs you out here. Your bots on this fleet go on.
            </Confirm>
          ) : null}
        </Setting>
        <Setting name="State" now="Answers in 18 ms, its certificate is valid">
          <StatusLine tone="success">Reachable</StatusLine>
          <CheckButton name="Check again" found="Reachable" />
        </Setting>
      </Rows>
    </div>
  );
}
