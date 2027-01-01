// The fleet's own server, which the app talks to: another address is tried before anybody is signed out, and a
// certificate of the fleet's own can be looked at, replaced and dropped.
import { useEffect, useState } from "react";
import { Certificate } from "../d6/Certificate";
import { ANSWERS } from "../d6/connecting";
import { Confirm } from "../d9/Confirm";
import { TextField } from "../d10/fields";
import { Help } from "../shared/Help";
import { Sheet } from "../shared/Sheet";
import { Setting } from "../shared/screens/Setting";
import { Button, Rows, ScreenHead, StatusLine } from "../shared/ui";
import { isLost } from "../shared/world/facts";
import { type CertificateFile, FLEET, fingerprintsOf } from "../shared/world/invitation";
import { useWorld } from "../shared/world/world";
import { CheckButton } from "./CheckButton";
import { setNow, useNow } from "./now";

export function Connection() {
  const { world } = useWorld();
  const { link } = useNow();
  const [open, setOpen] = useState<"address" | "certificate" | null>(null);
  const close = () => setOpen(null);
  const isOther = link === "certificate";
  const isOwn = world.setup?.ownCa === true || isOther;
  return (
    <div data-name="connection" className="flex flex-col gap-3">
      <ScreenHead title="Connection" />
      <p className="text-muted-foreground">
        The fleet's own server, which this app talks to. It isn't where your bots play.
      </p>
      <Rows>
        <Setting name="Address" now={<span className="font-mono">{FLEET}</span>}>
          <Button
            variant="outline"
            size="sm"
            data-name="change-address"
            onClick={() => setOpen("address")}
          >
            Change address
          </Button>
        </Setting>
        <Setting
          name="State"
          now={
            isOther
              ? "Nothing is sent to it"
              : isLost(world)
                ? "It doesn't answer"
                : "Answers in 18 ms"
          }
        >
          {isOther || isLost(world) ? (
            <StatusLine tone="warning">{isOther ? "Not trusted" : "Not reachable"}</StatusLine>
          ) : (
            <>
              <StatusLine tone="success">Reachable</StatusLine>
              <CheckButton name="Check again" found="Reachable" />
            </>
          )}
        </Setting>
        <Setting
          name="Certificate"
          now={
            isOther
              ? "The server showed another one than this PC trusts"
              : isOwn
                ? "The fleet's own. You compared it on 18 December"
                : "Valid, from an authority Windows knows"
          }
        >
          {isOwn ? (
            <Button
              data-name="show-certificate"
              variant={isOther ? "default" : "outline"}
              size="sm"
              onClick={() => setOpen("certificate")}
            >
              Look at it
            </Button>
          ) : null}
        </Setting>
      </Rows>
      {open === "address" ? <ChangeAddress onClose={close} /> : null}
      {open === "certificate" ? <OwnCertificate isOther={isOther} onClose={close} /> : null}
    </div>
  );
}

const ADDRESS = /^(https:\/\/)?[a-z0-9](?:[a-z0-9.-]*[a-z0-9])(?::\d{1,5})?\/?$/i;

/** The new address answers before the person is signed out at the old one: a typo costs nothing. */
function ChangeAddress({ onClose }: { onClose: () => void }) {
  const { act } = useWorld();
  const [typed, setTyped] = useState("");
  const [phase, setPhase] = useState<"idle" | "busy" | "there" | "silent">("idle");
  const address = typed
    .trim()
    .replace(/^https:\/\//i, "")
    .replace(/\/$/, "");
  const isWrong = typed.trim() !== "" && !ADDRESS.test(typed.trim());
  useEffect(() => {
    if (phase !== "busy") {
      return;
    }
    const timer = window.setTimeout(
      () => setPhase(address.startsWith("old-") ? "silent" : "there"),
      ANSWERS,
    );
    return () => window.clearTimeout(timer);
  }, [phase, address]);
  const isSame = `https://${address}` === FLEET;
  return (
    <Sheet
      name="change-address-sheet"
      local
      title="Change address"
      onClose={onClose}
      footer={
        <>
          <Button variant="outline" onClick={onClose}>
            Cancel
          </Button>
          {phase === "there" ? (
            <Button
              data-name="go-there"
              className="flex-1"
              onClick={() => act({ type: "setup", step: { do: "sign-out", forget: true } })}
            >
              Sign out and go there
            </Button>
          ) : (
            <Button
              data-name="look-there"
              className="flex-1"
              disabled={address === "" || isWrong || isSame}
              aria-disabled={phase === "busy"}
              onClick={() => setPhase("busy")}
            >
              {phase === "busy" ? "Asking the server…" : "Look whether it answers"}
            </Button>
          )}
        </>
      }
    >
      <TextField
        name="new-address"
        isFirst
        label="The fleet's new address"
        mono
        most={253}
        placeholder="fleet.example.com"
        value={typed}
        problem={
          isWrong
            ? "Like fleet.example.com, with :8443 behind it if it has a port."
            : isSame
              ? "That's where you are now."
              : null
        }
        onChange={(next) => {
          setTyped(next);
          setPhase("idle");
        }}
      />
      {phase === "silent" ? (
        <p role="alert" className="surface-alert">
          Nobody answers at {address}. Nothing has changed: you're still connected to{" "}
          {FLEET.replace("https://", "")}.
        </p>
      ) : phase === "there" ? (
        <p role="status">
          <span className="font-semibold">{address} answers.</span> Going there signs you out here.
          Your bots on this fleet go on.
        </p>
      ) : (
        <p className="text-muted-foreground">
          Whoever runs the fleet tells you when it moves. You stay connected to the old address
          until the new one answers.
        </p>
      )}
    </Sheet>
  );
}

/** The certificate of a fleet that has its own: what this PC trusts, and another one in its place. */
function OwnCertificate({ isOther, onClose }: { isOther: boolean; onClose: () => void }) {
  const { act } = useWorld();
  const [file, setFile] = useState<CertificateFile | null>(null);
  const [isPasted, setPasted] = useState(false);
  const [isCompared, setCompared] = useState(false);
  const [asks, setAsks] = useState(false);
  const [trusted] = fingerprintsOf("same");
  const choose = (pasted: boolean) => {
    setFile("other");
    setPasted(pasted);
    setCompared(false);
  };
  return (
    <Sheet
      name="own-certificate"
      local
      title="The fleet's certificate"
      onClose={onClose}
      footer={
        <>
          <Button variant="outline" onClick={onClose}>
            Cancel
          </Button>
          <Button
            data-name="trust-it"
            className="flex-1"
            disabled={!isCompared}
            onClick={() => {
              setNow({ link: "ok" });
              onClose();
            }}
          >
            Trust the new one
          </Button>
        </>
      }
    >
      {isOther ? (
        <p role="alert" className="surface-alert">
          The server showed a certificate this PC doesn't know. Either the fleet has a new one, or
          somebody is between you and the server. Ask whoever runs the fleet, another way than in
          afkfleet.
        </p>
      ) : null}
      <div className="flex flex-col gap-1">
        <span className="flex items-center gap-1 font-semibold">
          This PC trusts
          <Help about="Fingerprints">
            <p>
              A fingerprint is a short form of a certificate. Two are the same certificate only if
              every digit is the same.
            </p>
          </Help>
        </span>
        <span className="font-mono text-note break-all select-text">{trusted}</span>
        <span className="text-note text-muted-foreground">Since 18 December</span>
      </div>
      <div className="flex flex-col gap-2 rule-t pt-3">
        <p className="font-semibold">A new one in its place</p>
        <Certificate
          is={file === null ? "wanted" : isCompared ? "same" : "uncompared"}
          of={file === null ? null : fingerprintsOf(file)}
          inInvitation={[]}
          whose="either"
          isPasted={isPasted}
          onAccept={() => setCompared(true)}
          onChoose={() => choose(false)}
          onPaste={() => choose(true)}
        />
      </div>
      <div className="flex flex-col items-start gap-2 rule-t pt-3">
        {asks ? (
          <Confirm
            name="drop-certificate"
            yes="Forget it and sign out"
            onNo={() => setAsks(false)}
            onYes={() => act({ type: "setup", step: { do: "sign-out", forget: true } })}
          >
            This PC then knows the fleet no more: you sign in again with the certificate at hand.
          </Confirm>
        ) : (
          <Button
            data-name="forget-certificate"
            variant="link"
            size="sm"
            className="px-0!"
            onClick={() => setAsks(true)}
          >
            Forget the one this PC trusts
          </Button>
        )}
      </div>
    </Sheet>
  );
}
